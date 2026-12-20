//! HTML `<table>` 解析为行列（迁自 app `preview/html/build.rs`；不处理 colspan/rowspan）。

use super::attrs::{element_align, width_from_pairs};
use super::parse::{Element, Node};
use super::tree::{Block, ImageSpec, InlineStyle, Piece, collect, flush_runs};
use crate::semantic::Align;
use crate::semantic::image::ImageSizing;

#[derive(Clone)]
pub(crate) struct HtmlTable {
    pub(crate) rows: Vec<HtmlTableRow>,
}

#[derive(Clone)]
pub(crate) struct HtmlTableRow {
    pub(crate) header: bool,
    pub(crate) cells: Vec<HtmlTableCell>,
}

#[derive(Clone)]
pub(crate) struct HtmlTableCell {
    pub(crate) pieces: Vec<Piece>,
    /// 单元格内图片（`<img>` / `<picture>` / 链接包裹图片）。
    pub(crate) images: Vec<ImageSpec>,
    pub(crate) width: Option<ImageSizing>,
    pub(crate) align: Option<Align>,
}

/// 解析 `<table>` 为行列（表头：`<thead>` 内整行或整行都是 `<th>`）。
pub(super) fn parse_html_table(
    table: &Element,
    style: &InlineStyle,
    dark: bool,
) -> Option<HtmlTable> {
    let mut rows = Vec::new();
    collect_table_rows(&table.children, false, style, dark, &mut rows);
    (!rows.is_empty()).then_some(HtmlTable { rows })
}

fn collect_table_rows(
    nodes: &[Node],
    in_thead: bool,
    style: &InlineStyle,
    dark: bool,
    rows: &mut Vec<HtmlTableRow>,
) {
    for node in nodes {
        let Node::Element(element) = node else {
            continue;
        };
        match element.name.as_str() {
            "thead" => collect_table_rows(&element.children, true, style, dark, rows),
            "tbody" | "tfoot" => collect_table_rows(&element.children, false, style, dark, rows),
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
                    let (pieces, images) = cell_pieces(cell, style, dark);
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

fn cell_pieces(cell: &Element, style: &InlineStyle, dark: bool) -> (Vec<Piece>, Vec<ImageSpec>) {
    let mut blocks = Vec::new();
    let mut runs = Vec::new();
    let mut next = style.clone();
    if let Some(align) = element_align(cell) {
        next.align = Some(align);
    }
    collect(&cell.children, &mut blocks, &mut runs, &next, dark);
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
