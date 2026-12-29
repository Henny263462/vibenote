use super::found::ask_of;
use super::palette::{Mode, Palette, Pick, Row};
use crate::book::book;
use crate::commands::{COMMANDS, keys_of, spell};
use gpui::Context;
use vibenote_core::search::search;
use vibenote_lang::t;

const TEXTS: usize = 10;

impl Palette {
    pub(super) fn all(&self, cx: &Context<Self>) -> Vec<(Row, Vec<String>)> {
        let shelf = book(cx).read(cx);
        let page = |path: &str, icon: &'static str, pick: Pick| {
            let (folder, _) = vibenote_core::vault::split(path);
            Row { icon, title: vibenote_core::vault::title(path).into(), note: folder.replace('/', " / "), pick, glow: Vec::new() }
        };
        match self.mode {
            Mode::Pages => {
                let recent = shelf.saved.desk_now().recent;
                let mut paths: Vec<String> = recent.into_iter().filter(|path| shelf.tree.find(path).is_some()).collect();
                let others: Vec<String> = shelf.tree.pages().into_iter().map(|node| node.path.clone()).filter(|path| !paths.contains(path)).collect();
                paths.extend(others);
                paths
                    .into_iter()
                    .skip(self.skip)
                    .map(|path| {
                        let names = shelf.index.notes.get(&path).map(|note| note.aliases.clone()).unwrap_or_default();
                        (page(&path, "page", Pick::Page(path.clone())), names)
                    })
                    .collect()
            }
            Mode::Commands => COMMANDS
                .iter()
                .filter(|command| command.id != "app.commands")
                .map(|command| {
                    let keys = spell(&keys_of(command, &shelf.saved.keys));
                    (Row { icon: command.icon, title: command.name().into(), note: keys, pick: Pick::Run(command.id), glow: Vec::new() }, Vec::new())
                })
                .collect(),
            Mode::Templates => vibenote_core::templates::list(&shelf.tree)
                .iter()
                .map(|path| (page(path, "template", Pick::Template(path.clone())), Vec::new()))
                .collect(),
            Mode::Books => {
                let mut rows: Vec<_> = shelf
                    .saved
                    .books
                    .iter()
                    .map(|path| {
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        (
                            Row {
                                icon: "book",
                                title: name,
                                note: path.parent().unwrap_or(path).display().to_string(),
                                pick: Pick::Book(path.clone()),
                                glow: Vec::new(),
                            },
                            Vec::new(),
                        )
                    })
                    .collect();
                rows.push((
                    Row { icon: "plus", title: t("Open or create another notebook").into(), note: String::new(), pick: Pick::Shut, glow: Vec::new() },
                    Vec::new(),
                ));
                rows
            }
        }
    }

    pub(super) fn look(&mut self, query: String, cx: &mut Context<Self>) {
        let (index, papers) = (book(cx).read(cx).index.clone(), book(cx).read(cx).papers.clone());
        let work = cx.background_executor().spawn(async move { search(&index, &papers, &query, TEXTS) });
        self.texts = Some(cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |palette, cx| {
                let rows = found.hits.iter().filter_map(|hit| {
                    let line = hit.lines.iter().find(|line| !line.marks.is_empty())?;
                    let glow = line.marks.iter().flat_map(|mark| line.text[mark.clone()].char_indices().map(|(at, _)| mark.start + at)).collect();
                    let icon = if hit.file { "clip" } else { "text" };
                    Some(Row { icon, title: line.text.clone(), note: hit.title.clone(), pick: Pick::Go(ask_of(hit, Some(line), false)), glow })
                });
                let end = palette.rows.iter().position(|row| matches!(row.pick, Pick::Create(_))).unwrap_or(palette.rows.len());
                palette.rows.splice(end..end, rows.collect::<Vec<_>>());
                cx.notify();
            });
        }));
    }
}
