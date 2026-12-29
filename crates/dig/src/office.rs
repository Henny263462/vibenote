use super::{Sort, ending, sort_of};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const HIDDEN: u32 = 0x0800_0000;
const PATIENCE: Duration = Duration::from_secs(90);

const WORDS: &str = "$a=New-Object -ComObject Word.Application;try{$a.Visible=$false;$a.DisplayAlerts=0;$a.AutomationSecurity=3;\
$b=$a.Documents;$d=$b.Open($env:DIG_FROM,$false,$true,$false,'-');$d.ExportAsFixedFormat($env:DIG_TO,17);$d.Close([ref]0)}finally{$a.Quit([ref]0)}";

const SLIDES: &str = "$a=New-Object -ComObject PowerPoint.Application;$n=$a.Presentations.Count;try{if($n -eq 0){$a.AutomationSecurity=3};\
$b=$a.Presentations;$d=$b.Open($env:DIG_FROM,-1,0,0);$d.SaveAs($env:DIG_TO,32);$d.Close()}finally{if($n -eq 0 -and $a.Presentations.Count -eq 0){$a.Quit()}}";

const CELLS: &str = "$a=New-Object -ComObject Excel.Application;try{$a.Visible=$false;$a.DisplayAlerts=$false;$a.AutomationSecurity=3;\
$b=$a.Workbooks;$d=$b.Open($env:DIG_FROM,0,$true,5,'-');$d.ExportAsFixedFormat(0,$env:DIG_TO);$d.Close($false)}finally{$a.Quit()}";

const REST: &str = "$d=$null;$b=$null;$a=$null;[GC]::Collect();[GC]::WaitForPendingFinalizers()";

fn powershell(script: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &format!("$ErrorActionPreference='Stop';{script};{REST}"),
    ]);
    command.creation_flags(HIDDEN).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

fn installed(program: &str) -> bool {
    let key = format!("Registry::HKEY_CLASSES_ROOT\\{program}\\CLSID");
    powershell(&format!("if(-not(Test-Path '{key}')){{exit 1}}")).status().is_ok_and(|status| status.success())
}

fn writer() -> Option<&'static PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    let folders = ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os);
    FOUND.get_or_init(|| folders.map(|folder| Path::new(&folder).join("LibreOffice/program/soffice.exe")).find(|file| file.is_file())).as_ref()
}

fn office(sort: Sort) -> Option<&'static str> {
    static FOUND: OnceLock<[bool; 3]> = OnceLock::new();
    let found = FOUND.get_or_init(|| ["Word.Application", "PowerPoint.Application", "Excel.Application"].map(installed));
    match sort {
        Sort::Words => found[0].then_some(WORDS),
        Sort::Slides => found[1].then_some(SLIDES),
        Sort::Cells => found[2].then_some(CELLS),
        _ => None,
    }
}

pub fn can_show(name: &str) -> bool {
    let sort = sort_of(name);
    sort == Sort::Pdf || office(sort).is_some() || super::is_paged(name) && writer().is_some()
}

pub fn shown(path: &Path, store: &Path) -> Option<PathBuf> {
    static TURN: Mutex<()> = Mutex::new(());
    let name = path.to_string_lossy();
    if sort_of(&name) == Sort::Pdf {
        return Some(path.into());
    }
    let info = std::fs::metadata(path).ok().filter(|_| super::is_paged(&name))?;
    let (front, stamp) = (hash(&path), hash(&(info.len(), info.modified().ok()?)));
    let to = store.join(format!("{front:016x}-{stamp:016x}.pdf"));
    let _turn = TURN.lock().unwrap_or_else(|error| error.into_inner());
    if to.is_file() {
        return Some(to);
    }
    if !can_show(&name) {
        return None;
    }
    std::fs::create_dir_all(store).ok()?;
    let from = store.join(format!("{front:016x}.{}", ending(&name)));
    std::fs::copy(path, &from).ok()?;
    let work = from.with_extension("pdf");
    let done = convert(&from, &work, sort_of(&name)) && std::fs::rename(&work, &to).is_ok();
    let old = std::fs::read_dir(store).into_iter().flatten().flatten().map(|entry| entry.path());
    old.filter(|file| *file != to && file.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&format!("{front:016x}"))))
        .for_each(|file| drop(std::fs::remove_file(file)));
    done.then_some(to)
}

fn convert(from: &Path, to: &Path, sort: Sort) -> bool {
    let mut command = match (office(sort), writer()) {
        (Some(script), _) => powershell(script),
        (None, Some(writer)) => {
            let mut command = Command::new(writer);
            command.args(["--headless", "--convert-to", "pdf", "--outdir"]).args(to.parent()).arg(from).creation_flags(HIDDEN);
            command
        }
        _ => return false,
    };
    let Ok(mut child) = command.env("DIG_FROM", from).env("DIG_TO", to).spawn() else { return false };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return to.is_file(),
            Ok(None) if start.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(60)),
            _ => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
