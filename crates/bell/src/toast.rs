use super::{Bell, group};
use anyhow::Result;
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use vibenote_lang::t;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::DateTime;
use windows::UI::Notifications::{ScheduledToastNotification, ToastNotification, ToastNotificationManager, ToastNotifier};
use windows::core::HSTRING;
use windows_registry::CURRENT_USER;

const ICON: &[u8] = include_bytes!("../assets/icon.png");
const EPOCH: i64 = 11_644_473_600;
const MOST: usize = 500;

pub struct Home<'a> {
    pub id: &'a str,
    pub folder: &'a Path,
    pub exe: Option<&'a Path>,
}

fn safe(text: &str) -> String {
    let mut out = String::new();
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            letter if letter.is_control() => out.push(' '),
            letter => out.push(letter),
        }
    }
    out
}

fn face(bell: &Bell) -> String {
    let spans = [("5", t("5 minutes")), ("15", t("15 minutes")), ("60", t("1 hour")), ("240", t("4 hours")), ("1440", t("1 day"))];
    let spans: String = spans.iter().map(|(id, name)| format!(r#"<selection id="{id}" content="{}"/>"#, safe(name))).collect();
    let snooze = format!(
        r#"<input id="span" type="selection" defaultInput="15">{spans}</input><action activationType="system" arguments="snooze" hint-inputId="span" content=""/>"#
    );
    format!(
        r#"<toast launch="{}" activationType="protocol"{}><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual><actions>{}<action activationType="system" arguments="dismiss" content=""/></actions></toast>"#,
        safe(&bell.link.to_string()),
        if bell.snooze { r#" scenario="reminder""# } else { "" },
        safe(&bell.title),
        safe(&bell.note),
        if bell.snooze { &snooze } else { "" },
    )
}

fn toast(bell: &Bell, book: &str) -> Result<ScheduledToastNotification> {
    let page = XmlDocument::new()?;
    page.LoadXml(&HSTRING::from(face(bell)))?;
    let when = DateTime { UniversalTime: (bell.at + EPOCH) * 10_000_000 };
    let toast = ScheduledToastNotification::CreateScheduledToastNotification(&page, when)?;
    toast.SetTag(&HSTRING::from(bell.tag()))?;
    toast.SetGroup(&HSTRING::from(group(book)))?;
    Ok(toast)
}

fn register(home: &Home) -> Result<()> {
    let icon = home.folder.join("icon.png");
    if !icon.is_file() {
        std::fs::create_dir_all(home.folder)?;
        std::fs::write(&icon, ICON)?;
    }
    let key = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{}", home.id))?;
    key.set_string("DisplayName", "VibeNote")?;
    key.set_string("IconUri", icon.to_string_lossy().as_ref())?;
    if let Some(exe) = home.exe {
        let key = CURRENT_USER.create(r"Software\Classes\vibenote")?;
        key.set_string("", "URL:VibeNote")?;
        key.set_string("URL Protocol", "")?;
        key.create(r"shell\open\command")?.set_string("", format!("\"{}\" \"%1\"", exe.display()))?;
    }
    Ok(())
}

pub fn forget(id: &str) -> Result<()> {
    CURRENT_USER.remove_tree(format!(r"Software\Classes\AppUserModelId\{id}"))?;
    Ok(())
}

fn is_known(id: &str) -> bool {
    CURRENT_USER.open(format!(r"Software\Classes\AppUserModelId\{id}")).is_ok()
}

fn planned(notifier: &ToastNotifier, book: &str) -> Result<Vec<(String, ScheduledToastNotification)>> {
    let own = group(book);
    let all = notifier.GetScheduledToastNotifications()?;
    let own = all.into_iter().filter(|toast| toast.Group().is_ok_and(|name| name.to_string_lossy() == own));
    Ok(own.filter_map(|toast| Some((toast.Tag().ok()?.to_string_lossy(), toast))).collect())
}

fn greet(id: &str, notifier: &ToastNotifier) -> Result<()> {
    if notifier.Setting().is_ok() {
        return Ok(());
    }
    let page = XmlDocument::new()?;
    page.LoadXml(&HSTRING::from(
        r#"<toast><visual><binding template="ToastGeneric"><text>VibeNote</text></binding></visual><audio silent="true"/></toast>"#,
    ))?;
    let toast = ToastNotification::CreateToastNotification(&page)?;
    toast.SetSuppressPopup(true)?;
    toast.SetTag(&HSTRING::from("hello"))?;
    notifier.Show(&toast)?;
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if notifier.Setting().is_ok() {
            break;
        }
    }
    ToastNotificationManager::History()?.ClearWithId(&HSTRING::from(id))?;
    Ok(())
}

pub fn sync(home: &Home, book: &str, bells: &[Bell]) -> Result<usize> {
    if bells.is_empty() && !is_known(home.id) {
        return Ok(0);
    }
    register(home)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(home.id))?;
    greet(home.id, &notifier)?;
    let wanted: HashSet<String> = bells.iter().map(Bell::tag).collect();
    let mut there = HashSet::new();
    for (tag, toast) in planned(&notifier, book)? {
        if wanted.contains(&tag) {
            there.insert(tag);
        } else {
            notifier.RemoveFromSchedule(&toast)?;
        }
    }
    let mut next: Vec<&Bell> = bells.iter().filter(|bell| bell.at > now + 1).collect();
    next.sort_by_key(|bell| bell.at);
    for bell in next.into_iter().take(MOST) {
        if there.insert(bell.tag()) {
            notifier.AddToSchedule(&toast(bell, book)?)?;
        }
    }
    Ok(there.len())
}

#[cfg(test)]
mod tests;
