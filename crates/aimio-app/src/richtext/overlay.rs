//! 编辑页覆盖层绘制：选区高亮（文本之下）与光标/IME 预编辑（文本之上）。
//! 几何全部来自核心 `query`（`selection_rects`/`caret_rect`），不自行排版。

use std::ops::Range;

use aimio_markdown::document::{BlockId, DocSelection};
use aimio_markdown::query;
use aimio_markdown::scene::Rect as CoreRect;
use cpui::{Color, Painter, Path, Rect, StrokeStyle, Ui};

use crate::app::App;
use crate::md_base::CpuiText;
use crate::preview::document_theme::ReadingStyle;

pub(crate) fn paint_selection(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    color: Color,
) {
    if selection.is_empty() {
        return;
    }
    for rect in query::selection_rects(laid, engine, selection) {
        p.rect(Rect::new(rect.x, rect.y, rect.width, rect.height), color);
    }
}

/// 光标逻辑锚点（位置与高度）：视图层先用它推进平滑光标，再把平滑后的位置交给绘制。
/// 光标竖条取落点文字的字高（按标题/正文/代码等实际字号，不超过行高）并在行盒内垂直居中。
pub(crate) fn caret_anchor(
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    line_h: f32,
    fallback_size: f32,
) -> Option<CoreRect> {
    let fallback_h = (fallback_size * 1.25).clamp(1.0, line_h.max(1.0));
    if laid.blocks.is_empty() {
        return Some(CoreRect::new(
            0.0,
            (line_h - fallback_h) / 2.0,
            2.0,
            fallback_h,
        ));
    }
    let mut rect = query::caret_rect(laid, engine, &selection.caret)?;
    let font_size = query::caret_font_size(laid, &selection.caret).unwrap_or(fallback_size);
    let height = (font_size * 1.25).clamp(1.0, rect.height.max(1.0));
    rect.y += (rect.height - height) / 2.0;
    rect.height = height;
    Some(rect)
}

/// 在基座场景绘制之后叠加 IME 预编辑下划线（预编辑文本已由基座排版占位）与光标矩形。
/// `anchor` 是逻辑光标矩形（IME 定位保持即时），`shown` 是平滑后的绘制位置与高度。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_caret(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    preedit: Option<&DocSelection>,
    style: &ReadingStyle,
    caret_visible: bool,
    ink: Color,
    anchor: CoreRect,
    shown: (f32, f32, f32),
) {
    if let Some(preedit) = preedit {
        let muted = style.colors.caption;
        for rect in query::selection_rects(laid, engine, preedit) {
            let y = rect.y + rect.height - 1.5;
            p.line((rect.x, y), (rect.x + rect.width, y), 1.0, muted);
        }
    }
    let height = anchor.height.max(1.0);
    p.ime_caret(Rect::new(anchor.x, anchor.y, 2.0, height));
    if caret_visible {
        p.rect(Rect::new(shown.0, shown.1, 2.0, shown.2.max(1.0)), ink);
    }
}

/// 不可编辑块/对象选中态：整列 1px accent 像素对齐圆角发丝焦点环（与媒体/代码悬停环同口径）。
pub(crate) fn paint_selected_ring(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    selected: BlockId,
) {
    let Some(index) = laid.blocks.iter().position(|block| block.id == selected) else {
        return;
    };
    let Some(&top) = laid.tops.get(index) else {
        return;
    };
    let block = &laid.blocks[index];
    let x0 = 0.0f32;
    let y0 = top.round();
    let x1 = laid.key.width.round();
    let y1 = (top + block.height).round();
    let w = (x1 - x0 - 1.0).max(0.0);
    let h = (y1 - y0 - 1.0).max(0.0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let radius = (aimio_markdown::render::typography::TYPOGRAPHY.code.radius - 0.5).max(0.0);
    let accent = p.theme().accent;
    let mut path = Path::new();
    path.rounded_rect(Rect::new(x0 + 0.5, y0 + 0.5, w, h), radius);
    p.stroke_path(&path, StrokeStyle::new(1.0), accent);
}

/// IME 预编辑临时布局输入：正文临时 `RichEditor` 与源码卡临时源区间。
pub(crate) struct PreeditState {
    pub(crate) composed: Option<aimio_markdown::document::RichEditor>,
    pub(crate) underline: Option<DocSelection>,
    pub(crate) display_selection: DocSelection,
    /// 源码卡预编辑在整篇源文本中的字节区间（临时文档坐标）。
    pub(crate) source_underline: Option<Range<usize>>,
    /// 源码卡预编辑光标（预编辑文本末尾，临时文档坐标）。
    pub(crate) source_caret_pos: Option<usize>,
}

pub(crate) fn preedit_state(app: &App, ui: &Ui<'_>) -> PreeditState {
    let mut composed: Option<aimio_markdown::document::RichEditor> = None;
    let mut preedit_underline: Option<DocSelection> = None;
    let mut source_underline: Option<Range<usize>> = None;
    let mut source_caret_pos: Option<usize> = None;
    if app.rich_editor.focused && !ui.input().preedit.is_empty() {
        let preedit = ui.input().preedit.replace("\r\n", "\n").replace('\r', "\n");
        if !preedit.is_empty() {
            let editor = app.rich_editor.editor.as_ref().expect("rich session");
            if app.rich_editor.source_focus.is_some() {
                // 源码卡：组合文本插入临时源文本并重解析派生文档（块 id 保持，展开态不变）。
                let range = app.text.selection().range();
                let mut temp_text = app.text.text().to_owned();
                temp_text.replace_range(range.clone(), &preedit);
                let (start, old_end, new_end) =
                    aimio_editor::diff_bounds(&editor.doc.source, &temp_text);
                let plan = aimio_markdown::document::plan_reparse(
                    &editor.doc,
                    start..old_end,
                    &temp_text[start..new_end],
                );
                if let Ok(doc) =
                    aimio_markdown::document::reparse_blocks(&editor.doc, &temp_text, &plan)
                {
                    source_underline = Some(range.start..range.start + preedit.len());
                    source_caret_pos = Some(range.start + preedit.len());
                    composed = Some(aimio_markdown::document::RichEditor::planner(doc));
                }
            } else {
                let mut temp = aimio_markdown::document::RichEditor::planner(editor.doc.clone());
                temp.set_selection(editor.doc_selection().clone());
                temp.pending_marks = editor.pending_marks.clone();
                if temp
                    .insert_text(&preedit, aimio_markdown::document::EditKind::Ime)
                    .is_ok()
                {
                    let start = editor.doc.ordered_selection(&editor.doc_selection()).0;
                    preedit_underline = Some(DocSelection::new(start, temp.doc_selection().caret));
                    composed = Some(temp);
                }
            }
        }
    }
    let display_selection = match composed.as_ref() {
        Some(temp) => temp.doc_selection(),
        None => app
            .rich_editor
            .editor
            .as_ref()
            .expect("rich session")
            .doc_selection(),
    };
    PreeditState {
        composed,
        underline: preedit_underline,
        display_selection,
        source_underline,
        source_caret_pos,
    }
}
