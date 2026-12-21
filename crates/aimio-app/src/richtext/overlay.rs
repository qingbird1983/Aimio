//! 编辑页交互覆盖层绘制：光标/IME 预编辑（选区与查找高亮已由核心场景在文本之下生成）。

use aimio_richtext::PlacePath;
use cpui::{Color, FontSystem, Painter, Rect};

use crate::preview::document_theme::ReadingStyle;

use super::geometry;
use super::{RichEditorState, layout};

/// 在核心场景绘制之后叠加光标、IME 组合文字与光标矩形（仅聚焦且布局就绪的块）。
pub(crate) fn paint_caret(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    style: &ReadingStyle,
    fonts: &FontSystem,
    ink: Color,
    caret_visible: bool,
) {
    let Some(editor) = state.editor.as_ref() else {
        return;
    };
    if !state.focused {
        return;
    }
    let caret = &editor.selection.caret;
    let empty_doc = editor.doc.blocks.is_empty();
    for (index, block) in state.blocks.iter().enumerate() {
        if !block.editable {
            continue;
        }
        let owns = (caret.block == block.id && caret.path == block.path)
            || (empty_doc && caret.block == 0 && block.path == PlacePath::Text);
        if !owns {
            continue;
        }
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        let layout = &cached.layout;
        let table_off = if block.table.is_some() {
            state
                .tables
                .get(&block.own_id)
                .map_or(0.0, |table| table.offset_x)
        } else {
            0.0
        };
        let clip = if block.table.is_some() {
            state.tables.get(&block.own_id).map(|table| {
                let left = state.col_x + table.x;
                (left, left + table.viewport_w)
            })
        } else {
            None
        };
        let fallback = aimio_markdown::scene::FontSpec::ui(layout.font_size);
        let core_font = layout::font_at(&layout.spans, caret.offset, fallback);
        let font = crate::md_base::cpui_font(&core_font);
        let measure = |font: cpui::Font, text: &str| fonts.measure(font, text);
        let (cx, cy, line_h) = geometry::caret_geom_in_block(
            state.col_x - table_off,
            origin_y,
            layout,
            &block.text,
            caret.offset,
            &measure,
        );
        if clip.is_some_and(|(left, right)| cx < left - 1.0 || cx > right + 1.0) {
            continue;
        }
        let mut caret_x = cx;
        let preedit = p
            .ime()
            .map(|ime| ime.preedit().to_owned())
            .unwrap_or_default();
        if !preedit.is_empty() {
            let muted = style.colors.caption;
            let own = geometry::cpui_font_box(fonts, font).0;
            let ty = cy + layout.baseline - own;
            p.text(font, (cx, ty), &preedit, muted);
            let width = p.measure(font, &preedit);
            let underline = ty + font.size + 2.0;
            p.line((cx, underline), (cx + width, underline), 1.0, muted);
            caret_x = cx + width;
        }
        p.ime_caret(Rect::new(caret_x, cy, 2.0, line_h));
        if caret_visible {
            p.rect(Rect::new(caret_x, cy, 2.0, line_h), ink);
        }
        break;
    }
}
