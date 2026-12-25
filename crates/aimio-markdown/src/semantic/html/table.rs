//! HTML `<table>` 解析为行列（迁自 app `preview/html/build.rs`；不处理 colspan/rowspan）。

use super::attrs::{element_align, width_from_pairs};
use super::parse::{Element, Node};
use super::tree::{Block, ImageSpec, InlineStyle, Piece, collect, flush_runs};
use crate::semantic::Align;
use crate::semantic::image::ImageSizing;
use crate::semantic::source::SourcePiece;

#[derive(Clone)]
pub struct HtmlTable {
    pub rows: Vec<HtmlTableRow>,
}

#[derive(Clone)]
pub struct HtmlTableRow {
    pub header: bool,
    pub cells: Vec<HtmlTableCell>,
}

#[derive(Clone)]
pub struct HtmlTableCell {
    pub pieces: Vec<Piece>,
    /// 单元格内图片（`<img>` / `<picture>` / 链接包裹图片）。
    pub images: Vec<ImageSpec>,
    pub width: Option<ImageSizing>,
    pub align: Option<Align>,
}

/// 解析 `<table>` 为行列（表头：`<thead>` 内整行或整行都是 `<th>`）。
pub(super) fn parse_html_table(
    table: &Element,
    style: &InlineStyle,
    dark: bool,
    anchors: &mut u32,
) -> Option<HtmlTable> {
    let mut rows = Vec::new();
    collect_table_rows(&table.children, false, style, dark, &mut rows, anchors);
    (!rows.is_empty()).then_some(HtmlTable { rows })
}

fn collect_table_rows(
    nodes: &[Node],
    in_thead: bool,
    style: &InlineStyle,
    dark: bool,
    rows: &mut Vec<HtmlTableRow>,
    anchors: &mut u32,
) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        match element.name.as_str() {
            "thead" => collect_table_rows(&element.children, true, style, dark, rows, anchors),
            "tbody" | "tfoot" => {
                collect_table_rows(&element.children, false, style, dark, rows, anchors)
            }
            "tr" => {
                let mut cells = Vec::new();
                let mut all_th = true;
                for child in &element.children {
                    let Node::Element(cell) = child else {
                        continue;
                    };
                    if !matches!(cell.name.as_str(), "td" | "th") {
                        continue;
                    }
                    if cell.name != "th" {
                        all_th = false;
                    }
                    let (pieces, images) = cell_pieces(cell, style, dark, anchors);
                    cells.push(HtmlTableCell {
                        pieces,
                        images,
                        width: width_from_pairs(&cell.attrs),
                        align: element_align(cell),
                    });
                }
                if !cells.is_empty() {
                    rows.push(HtmlTableRow {
                        header: in_thead || all_th,
                        cells,
                    });
                }
            }
            _ => {}
        }
    }
}

fn cell_pieces(
    cell: &Element,
    style: &InlineStyle,
    dark: bool,
    anchors: &mut u32,
) -> (Vec<Piece>, Vec<ImageSpec>) {
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut next = style.clone();
    if let Some(align) = element_align(cell) {
        next.align = Some(align);
    }
    collect(&cell.children, &mut blocks, &mut runs, &next, dark, anchors);
    flush_runs(&mut blocks, &mut runs, &next);
    let mut pieces = Vec::new();
    let mut images = Vec::new();
    let push_space = |pieces: &mut Vec<Piece>| {
        if !pieces.is_empty() {
            pieces.push(Piece {
                text: " ".to_owned(),
                bold: false,
                italic: false,
                code: false,
                kbd: false,
                sub: false,
                sup: false,
                link: None,
                link_title: None,
                link_anchor: None,
                // 合成空格无 raw 对应，占位保持 source 与 text 等长（后续文字映射不退化）。
                source: vec![SourcePiece {
                    len: 1,
                    offset: None,
                }],
            });
        }
    };
    for block in blocks {
        match block {
            Block::Rich { pieces: mut p, .. } | Block::Heading { pieces: mut p, .. } => {
                if p.is_empty() {
                    continue;
                }
                push_space(&mut pieces);
                pieces.append(&mut p);
            }
            Block::Image(image) => images.push(image),
            Block::Break => {
                // 图片后的首部换行不产生前导空格（图文按块上下排）。
                if !pieces.is_empty() || images.is_empty() {
                    push_space(&mut pieces);
                }
            }
            Block::Divider | Block::Table(_) => {}
        }
    }
    (pieces, images)
}
