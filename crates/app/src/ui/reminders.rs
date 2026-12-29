use super::settings::Settings;
use super::widgets::{choice, choices};
use crate::book::book;
use crate::theme::Colors;
use gpui::{Context, Div, div, prelude::*};
use vibenote_lang::t;

const HOURS: [i8; 5] = [0, 6, 7, 8, 9];

impl Settings {
    pub(super) fn reminders(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let (on, hour) = (book(cx).read(cx).saved.bells, book(cx).read(cx).saved.morning);
        let bells = self.switch("bells", on, c, cx, |value, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.bells = value)));
        let hours = HOURS.map(|at| {
            let label = if at == 0 { t("Off").to_string() } else { format!("{at}:00") };
            choice(label, hour == at, c)
                .on_click(cx.listener(move |_, _, _, cx| book(cx).update(cx, |book, cx| book.set(cx, |saved| saved.morning = at))))
        });
        let note = t("Windows shows them at the right time, even if VibeNote is closed. The computer has to be on.");
        div().child(self.line(t("Reminders for tasks"), note, c, bells)).when(on, |part| {
            part.child(self.line(
                t("Tasks of the day"),
                t("One message in the morning with everything that is due today."),
                c,
                choices(c).id("morning").children(hours),
            ))
        })
    }
}
