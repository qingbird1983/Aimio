//! HTML 片段纯文本预览（编辑页画布内轻量预览；与 `HtmlCache` 同口径解析块）。

use aimio_markdown::semantic::html::{Block, Piece, blocks_of};

pub(crate) fn preview_text(value: &str, dark: bool) -> String {
    let mut out = String::new();
    let push_pieces = |pieces: &[Piece], out: &mut String| {
        for piece in pieces {
            out.push_str(&piece.text);
        }
    };
    for block in blocks_of(value, dark) {
        match block {
            Block::Rich { pieces, .. } | Block::Heading { pieces, .. } => {
                push_pieces(&pieces, &mut out);
                out.push('\n');
            }
            Block::Image(image) => {
                if image.alt.is_empty() {
                    out.push_str(&image.src);
                } else {
                    out.push_str(&image.alt);
                }
                out.push('\n');
            }
            Block::Divider => out.push_str("---\n"),
            Block::Break => out.push('\n'),
            Block::Table(table) => {
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .cells
                        .iter()
                        .map(|cell| {
                            let mut text = cell
                                .pieces
                                .iter()
                                .map(|piece| piece.text.as_str())
                                .collect::<Vec<_>>()
                                .join("");
                            for image in &cell.images {
                                if !text.is_empty() {
                                    text.push(' ');
                                }
                                text.push_str(if image.alt.is_empty() {
                                    &image.src
                                } else {
                                    &image.alt
                                });
                            }
                            text
                        })
                        .collect();
                    out.push_str(&cells.join(" | "));
                    out.push('\n');
                }
            }
        }
    }
    out.trim_end().to_owned()
}
