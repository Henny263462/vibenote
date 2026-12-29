use super::{Board, Place};
use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;

fn wide(text: &str, at: usize) -> usize {
    text[..at].chars().map(char::len_utf16).sum()
}

fn narrow(text: &str, at: usize) -> usize {
    let mut seen = 0;
    for (index, letter) in text.char_indices() {
        if seen >= at {
            return index;
        }
        seen += letter.len_utf16();
    }
    text.len()
}

fn unhat(letter: char) -> String {
    let mut parts = std::iter::once(letter).nfd();
    match (parts.next(), parts.next()) {
        (Some(base), Some('\u{302}')) => format!("^{base}"),
        _ => letter.into(),
    }
}

impl Board {
    fn range(&self, range: Range<usize>) -> Option<Range<usize>> {
        let text = &self.edit.as_ref()?.buffer.text;
        Some(narrow(text, range.start)..narrow(text, range.end))
    }

    fn put(&mut self, range: Option<Range<usize>>, text: &str, mark: bool, cx: &mut Context<Self>) {
        if self.edit.is_none() {
            return;
        }
        if self.maker.is_some() {
            let plain: String = text.chars().map(unhat).collect();
            return self.with_maker(cx, |editor| {
                if !mark {
                    editor.write(&plain)
                }
            });
        }
        let place = range.and_then(|range| self.range(range)).or_else(|| self.edit.as_ref()?.marked.clone());
        let mut start = 0;
        self.alter(true, cx, |buffer| {
            if let Some(place) = place {
                buffer.select(place);
            }
            start = buffer.range().start;
            buffer.insert(text);
        });
        if let Some(edit) = &mut self.edit {
            edit.marked = mark.then_some(start..edit.buffer.head).filter(|range| !range.is_empty());
        }
        if text == " " && !mark {
            self.work_out(start, cx);
        } else if matches!(text, "\"" | "'") && !mark {
            self.curl(start, cx);
        }
    }

    pub(super) fn work_out(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(edit) = self.edit.as_ref().filter(|edit| edit.place != Place::Title) else { return };
        if let Some(answer) = vibenote_core::calc::answer(&edit.buffer.text, at) {
            self.alter(false, cx, |buffer| {
                let head = buffer.head;
                buffer.replace(at..at, &answer);
                buffer.go(head + answer.len(), false);
            });
        }
    }
}

impl EntityInputHandler for Board {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let found = self.range(range)?;
        let text = &self.edit.as_ref()?.buffer.text;
        *actual = Some(wide(text, found.start)..wide(text, found.end));
        Some(text[found].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let buffer = &self.edit.as_ref()?.buffer;
        let range = buffer.range();
        Some(UTF16Selection { range: wide(&buffer.text, range.start)..wide(&buffer.text, range.end), reversed: buffer.head < buffer.anchor })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.range(range)
            && let Some(edit) = &mut self.edit
        {
            edit.buffer.select(range);
            cx.notify();
        }
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let text = &self.edit.as_ref()?.buffer.text;
        Some(wide(text, text.len()))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let edit = self.edit.as_ref()?;
        edit.marked.clone().map(|range| wide(&edit.buffer.text, range.start)..wide(&edit.buffer.text, range.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(edit) = &mut self.edit {
            edit.marked = None;
        }
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.put(range, text, false, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.put(range, text, true, cx);
    }

    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        self.caret()
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}
