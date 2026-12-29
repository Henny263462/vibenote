mod block;
mod html;
mod inline;
mod table;
mod tint;
mod wrap;

pub use block::{Block, Line, TABLE_LOOK, lines};
pub use html::What;
pub use inline::{Lift, Pair, Piece, Style, Target, pairs, pieces};
pub use table::{Align, aligns, cells, tidy};
pub use tint::Tint;
pub use wrap::{CLOSE, Span, Wrap, spans};

pub fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in lines(text) {
        let quiet = matches!(line.block, Block::Fence { .. } | Block::MathFence | Block::Rule | Block::TableRule | Block::TableLook | Block::Front);
        if quiet || line.hidden() || matches!(line.block, Block::Note | Block::Contents) {
            continue;
        }
        let content = &text[line.content..line.range.end];
        if line.block == Block::Code {
            out.push_str(content);
        } else {
            pieces(content).iter().filter(|piece| !piece.mark && !piece.style.note).for_each(|piece| out.push_str(&content[piece.range.clone()]));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
