mod block;
mod inline;
mod table;

pub use block::{Block, Line, TABLE_LOOK, lines};
pub use inline::{Piece, Style, Target, pieces};
pub use table::{Align, aligns, cells, tidy};

pub fn plain(text: &str) -> String {
    let mut out = String::new();
    for line in lines(text) {
        if matches!(line.block, Block::Fence { .. } | Block::MathFence | Block::Rule | Block::TableRule | Block::TableLook | Block::Front) {
            continue;
        }
        let content = &text[line.content..line.range.end];
        if line.block == Block::Code {
            out.push_str(content);
        } else {
            pieces(content).iter().filter(|piece| !piece.mark).for_each(|piece| out.push_str(&content[piece.range.clone()]));
        }
        out.push('\n');
    }
    out
}
