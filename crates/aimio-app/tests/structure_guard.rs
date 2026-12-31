//! Phase-12 M2c/M4c-2 结构守卫：覆盖层只消费核心 `Scene`/`query`/`edit`，不自绘块外观、
//! 不保存第二套查询/排版几何/高度表；图片绘制只在 `md_base` 的 `PaintBackend` 适配器；
//! 旧预览回退路径与第二套排版已删除，不得回潮。

use std::fs;
use std::path::{Path, PathBuf};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    let path = crate_root().join("src").join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn assert_absent(rel: &str, text: &str, forbidden: &[&str]) {
    for needle in forbidden {
        assert!(
            !text.contains(needle),
            "{rel} contains forbidden `{needle}` (Phase-12 M2c structure guard)"
        );
    }
}

#[test]
fn md_base_has_no_second_layout_or_query_implementation() {
    let root = crate_root().join("src/md_base");
    assert!(
        !root.join("query.rs").exists(),
        "app query module must stay deleted (core `aimio_markdown::query` owns queries)"
    );
    for name in ["mod.rs", "cache.rs", "paint.rs", "types.rs"] {
        let rel = format!("md_base/{name}");
        let text = read(&rel);
        assert_absent(
            &rel,
            &text,
            &[
                "mod query;",
                "fn hit_test(",
                "fn caret_rect(",
                "fn selection_rects(",
                "fn text_selection_rects(",
                "fn lines_between(",
                "fn word_range(",
                "fn word_range_hit(",
                "fn leaf_range_hit(",
                "fn interactive_block_at(",
                "fn outline_tops(",
                "fn jump_geometry(",
                "fn hover_block(",
                "fn hit_line(",
                "fn measure_range(",
            ],
        );
    }
}

#[test]
fn moved_pure_logic_modules_stay_deleted_from_app() {
    // Phase-18 M1：脚注索引 / 正文列宽真源已迁入 aimio-markdown，app 不得保留第二份实现。
    // Phase-18 M2/M3/M4：公式/Mermaid/图片引擎迁入 `aimio_markdown::media`，app 整目录删除。
    for gone in [
        "preview/footnote.rs",
        "preview/body_width.rs",
        "preview/math",
        "preview/mermaid",
        "preview/md_image",
        "preview/math.rs",
        "preview/mermaid.rs",
        "preview/md_image.rs",
    ] {
        assert!(
            !crate_root().join("src").join(gone).exists(),
            "moved pure-logic module returned to app: {gone}"
        );
    }
}

#[test]
fn media_engines_stay_in_core_without_engine_code_in_app() {
    // Phase-18：端口收窄为四端口、场景资产类型化；app 只保留 cpui 适配/绘制。
    let core_src = crate_root().join("../aimio-markdown/src");
    for kept in [
        "media/math",
        "media/diagram",
        "media/image",
        "media/image/svg",
        "ports.rs",
    ] {
        assert!(
            core_src.join(kept).exists(),
            "core media engine/port missing: {kept}"
        );
    }
    let mut files = Vec::new();
    collect_rs(&crate_root().join("src"), &mut files);
    for file in files {
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "MediaProvider",
            "MediaHandle",
            "downcast::<",
            "crate::preview::math",
            "crate::preview::mermaid",
            "crate::preview::md_image",
            "fn decode_base64(",
            "fn decode_gif(",
            "fn decode_bytes_scaled_raw(",
            "roxmltree::",
            "gif::DecodeOptions",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains moved media-engine symbol `{needle}` (Phase-18 guard)"
            );
        }
    }
}

#[test]
fn old_image_layout_and_duplicate_html_parsing_stay_deleted() {
    let core_src = crate_root().join("../aimio-markdown/src");
    for gone in [
        "typeset/html",
        "typeset/html_layout.rs",
        "typeset/html_table.rs",
    ] {
        assert!(
            !core_src.join(gone).exists(),
            "duplicate HTML/image layout module returned: {gone}"
        );
    }
    let mut files = Vec::new();
    collect_rs(&core_src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&core_src)
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        for needle in [
            "fn layout_paragraph_with_images",
            "fn layout_mixed_paragraph",
            "fn layout_html(",
            "fn layout_image_flow",
            "fn layout_block_top",
            "typeset::html",
            "crate::typeset::html",
        ] {
            assert!(
                !text.contains(needle),
                "core src/{rel} contains retired M3 layout/HTML symbol `{needle}`"
            );
        }
    }
    let mut app_files = Vec::new();
    collect_rs(&crate_root().join("src"), &mut app_files);
    for file in app_files {
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        assert!(
            !text.contains("typeset::html"),
            "app src/{rel} still depends on deleted `typeset::html` (use semantic::html)"
        );
    }
    let semantic_html =
        fs::read_to_string(crate_root().join("../aimio-markdown/src/semantic/html/mod.rs"))
            .expect("read semantic/html/mod.rs");
    // HtmlCache 已随审计 39 Nice 20 删除（零接线、注释失实）；单一实现守卫改锁
    // `blocks_of` 本体。
    assert!(
        semantic_html.contains("blocks_of"),
        "semantic::html owns the single HTML parse implementation"
    );
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn reading_and_thumb_overlays_only_consume_core_scene_and_query() {
    let overlays = [
        "workspace/reading_base/mod.rs",
        "workspace/reading_base/overlay.rs",
        "gallery/thumb/base_render.rs",
    ];
    for rel in overlays {
        let text = read(rel);
        assert_absent(
            rel,
            &text,
            &[
                "Item::",
                "MediaHandle",
                "downcast::<",
                "ImageContent",
                "draw_image",
                "draw_static",
                "item_static",
                "svg::paint",
                "paint_doc",
            ],
        );
    }
    // 阅读/缩略图入口经核心 Scene 与 PaintBackend；覆盖层经 scene.hits/a11y 与 core query。
    let reading = read("workspace/reading_base/mod.rs");
    assert!(reading.contains("md_base::scene("));
    assert!(reading.contains("PaintBackend::paint("));
    assert!(reading.contains("OutlineMap"));
    let overlay = read("workspace/reading_base/overlay.rs");
    assert!(overlay.contains("scene.hits"));
    assert!(overlay.contains("scene.a11y"));
    assert!(overlay.contains("aimio_markdown::query") || overlay.contains("query::"));
    assert_absent(
        "workspace/reading_base/overlay.rs",
        &overlay,
        &[
            "fn word_range",
            "fn leaf_range_hit",
            "fn word_range_hit",
            "fn on_control",
            "block.scrolls",
            "block.leaves",
            ".items",
        ],
    );
    let overlay_mod = read("workspace/reading_base/mod.rs");
    assert_absent(
        "workspace/reading_base/mod.rs",
        &overlay_mod,
        &[
            "fn interactive_kind",
            "fn word_range(",
            "fn hover_block(",
            "fn word_range_hit(",
            "fn leaf_range_hit(",
        ],
    );
    let thumb = read("gallery/thumb/base_render.rs");
    assert!(thumb.contains("md_base::scene("));
    assert!(thumb.contains("md_base::CpuiPaint"));
    assert!(thumb.contains("scene.a11y"));
    let translate = read("translate/translate_base.rs");
    assert_absent(
        "translate/translate_base.rs",
        &translate,
        &["Item::", "paint_doc", "md_base::query"],
    );
    assert!(!Path::new(&crate_root().join("src/md_base/query.rs")).exists());
}

#[test]
fn richtext_uses_base_scene_and_has_no_self_layout() {
    // Phase-12 M4d：编辑页显示层统一走基座 typeset/scene/query + md_base::paint（与阅读一比一）；
    // 编辑器自造排版/绘制/场景/几何层（app 旧模块与核心 edit/）全部删除，不得回潮。
    for gone in [
        "boxes.rs",
        "callout_panel.rs",
        "chrome.rs",
        "chrome_ui.rs",
        "display.rs",
        "display_meta.rs",
        "display_stamp.rs",
        "geometry.rs",
        "image.rs",
        "inline_panels.rs",
        "layout.rs",
        "layout_inline.rs",
        "layout_code.rs",
        "layout_estimate.rs",
        "link_panel.rs",
        "media.rs",
        "menu.rs",
        "menu_groups.rs",
        "navigate.rs",
        "paint.rs",
        "paint_inline.rs",
        "paint_code.rs",
        "paint_table.rs",
        "popup.rs",
        "preview.rs",
        "slash.rs",
        "table_layout.rs",
        "table_scroll.rs",
        "toolbar.rs",
    ] {
        assert!(
            !crate_root().join("src/richtext").join(gone).exists(),
            "richtext self-computed layout/paint module returned: {gone}"
        );
    }
    let core_src = crate_root().join("../aimio-markdown/src");
    assert!(
        !core_src.join("edit").exists(),
        "core editor-specific layout/scene layer (src/edit) must stay deleted"
    );
    let core_lib = fs::read_to_string(core_src.join("lib.rs")).expect("core lib.rs");
    assert!(!core_lib.contains("pub mod edit;"));
    let source_box =
        fs::read_to_string(core_src.join("typeset/source_box.rs")).expect("source_box");
    for needle in [
        "layout_image_source",
        "layout_html_source",
        "layout_frontmatter_source",
        "layout_frontmatter_summary_edit",
    ] {
        assert!(
            !source_box.contains(needle),
            "typeset/source_box must keep only math/mermaid source+preview: {needle}"
        );
    }
    let mut files = Vec::new();
    collect_rs(&crate_root().join("src/richtext"), &mut files);
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") {
            continue;
        }
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        for needle in [
            "aimio_markdown::edit",
            "super::display",
            "super::layout",
            "EditLayout",
            "DisplayBlock",
            "EditEnv",
            "edit::scene",
            "edit::geometry",
            "fn compute_metrics",
            "fn layout_positions",
            "fn equalize_tables",
            "fn layout_block(",
            "fn layout_code_card",
            "fn paint_line(",
            "fn paint_inline(",
            "fn paint_code(",
            "fn paint_table(",
            "fn build_scene(",
            "fn measure_range(",
            "fn wrap_text(",
            // app 零纯逻辑：块输入规则/高亮/Markdown·TSV 剪贴板只归核心，编辑器不得自造平行实现。
            "fn detect_block_rule(",
            "fn apply_block_rule(",
            "fn highlight_source(",
            "fn highlight_line(",
            "fn looks_structured_markdown(",
            "fn paste_markdown(",
            "fn selection_markdown(",
        ] {
            assert!(
                !text.contains(needle),
                "app src/{rel} contains retired self-made editor layout/scene symbol `{needle}`"
            );
        }
    }
    let mod_rs = read("richtext/render.rs");
    assert!(mod_rs.contains("aimio_markdown::query"));
    assert!(mod_rs.contains("md_base::scene("));
    assert!(mod_rs.contains("md_base::paint_ops("));
    assert!(mod_rs.contains("md_base::paint_media("));
    assert!(mod_rs.contains("layout_windowed_with_ui("));
    let overlay = read("richtext/overlay.rs");
    assert!(overlay.contains("query::selection_rects("));
    assert!(overlay.contains("query::caret_rect("));
    let input = format!(
        "{}\n{}",
        read("richtext/input.rs"),
        read("richtext/input/keys.rs")
    );
    assert!(input.contains("query::caret::"));
    let input_source = read("richtext/input_source.rs");
    // M1a 编辑页查找：高亮/跳转几何也只经核心 query，不自行排版。
    let find = read("richtext/find.rs");
    assert!(find.contains("query::selection_rects("));
    assert!(find.contains("query::caret_rect("));
    // M1b 链接面板与行内对象浮层：上下文/命中/几何只经核心查询与场景命中，写入走模型事务。
    let links = read("richtext/links.rs");
    assert!(links.contains("link_context("));
    assert!(links.contains("apply_link("));
    let inline = read("richtext/inline_edit.rs");
    assert!(inline.contains("scene.hits"));
    assert!(inline.contains("HitPayload::InlineObject"));
    assert!(inline.contains("set_inline_math("));
    // 点击图片 / 引用图的顶部裸态编辑条已取消（链接编辑走 Phase-22 锚定浮层）。
    assert!(!inline.contains("set_inline_image_full("));
    assert!(!inline.contains("set_inline_image_ref("));
    assert_absent(
        "richtext/inline_edit.rs",
        &inline,
        &[
            "fn measure_range(",
            "fn layout_inline(",
            "fn build_scene(",
            "fn caret_rect(",
            "fn selection_rects(",
        ],
    );
    // M1c 选区工具栏/斜杠/右键菜单：几何只经核心 query，写入走命令层与模型事务。
    let toolbar = read("richtext/selection_toolbar.rs");
    assert!(toolbar.contains("query::selection_rects("));
    assert!(toolbar.contains("selection_activity("));
    assert!(toolbar.contains("apply_format("));
    assert!(toolbar.contains("run_block_target("));
    let slash = read("richtext/slash_menu.rs");
    assert!(slash.contains("query::caret_rect("));
    assert!(slash.contains("set_block_kind("));
    assert!(slash.contains("insert_block("));
    let menu = format!(
        "{}\n{}",
        read("richtext/context_menu.rs"),
        read("richtext/context_menu/menu.rs")
    );
    assert!(menu.contains("query::block_at("));
    assert!(menu.contains("run_block_target("));
    assert!(menu.contains("run_insert("));
    let choices = read("richtext/command_choices.rs");
    assert!(choices.contains("can_convert_target("));
    assert!(choices.contains("can_insert_block("));
    let lang = read("richtext/lang_bar.rs");
    assert!(lang.contains("set_code_language("));
    // M2a 属性块（代码块/表格）：交互态 UiState 与 Scene.hits 消费，写入走模型事务。
    let blocks = read("richtext/blocks.rs");
    let hits = read("richtext/hits.rs");
    assert!(blocks.contains("HitPayload::Action"));
    assert!(hits.contains("HitPayload::Action"));
    assert!(hits.contains("HitPayload::ScrollRegion"));
    assert!(blocks.contains("ui_state("));
    assert!(blocks.contains("lang_bar::open("));
    assert!(blocks.contains("edit_table("));
    assert!(mod_rs.contains("blocks::ui_state("));
    assert!(!mod_rs.contains("UiState::default()"));
    assert!(menu.contains("TableEdit::"));
    assert!(blocks.contains("table_context("));
    assert!(input.contains("table_enter("));
    assert!(input.contains("table_tab("));
    // M2b 容器/源块：callout 头面板走核心 parse_head/set_callout_head；源码框输入走源事务。
    let callout = read("richtext/callout_bar.rs");
    assert!(callout.contains("parse_head("));
    assert!(callout.contains("set_callout_head("));
    assert!(blocks.contains("ActionKind::CalloutEdit"));
    assert!(menu.contains("RichCommand::EditCallout"));
    let source_box = fs::read_to_string(crate_root().join("../aimio-editor/src/source_box.rs"))
        .expect("aimio-editor source_box");
    assert!(source_box.contains("pub fn insert_edit("));
    assert!(!source_box.contains("SourceContext"));
    assert!(!source_box.contains("source_context("));
    let bridge = read("richtext/bridge.rs");
    assert!(
        input_source.contains("rebuild_derived_doc(")
            && bridge.contains("aimio_markdown::document::reparse_blocks(")
            && bridge.contains("aimio_markdown::document::plan_reparse("),
        "unified source card edits rebuild derived RichDoc from TextDoc"
    );
    assert!(
        input_source.contains("app.text.apply("),
        "unified source card commits through TextDoc"
    );
    assert!(!input_source.contains("source_context"));
    assert!(!input_source.contains("edit_source_block("));
    // M3/M4 收口：块输入规则/剪贴板走核心；操作按钮 overlay 先于右键菜单渲染（不盖菜单）。
    assert!(input.contains("detect_block_rule("));
    assert!(input.contains("apply_block_rule("));
    assert!(input.contains("paste_clipboard("));
    let clipboard = read("richtext/clipboard.rs");
    assert!(clipboard.contains("selection_markdown("));
    assert!(clipboard.contains("looks_structured_markdown("));
    assert!(clipboard.contains("paste_markdown("));
    let hits_at = mod_rs.find("hits::render_hits(");
    let menu_at = mod_rs.find("context_menu::render(");
    assert!(
        hits_at.is_some() && menu_at.is_some() && hits_at < menu_at,
        "operation buttons overlay must render before the context menu"
    );
    for rel in [
        "richtext/selection_toolbar.rs",
        "richtext/slash_menu.rs",
        "richtext/context_menu.rs",
        "richtext/popup_list.rs",
        "richtext/blocks.rs",
        "richtext/hits.rs",
        "richtext/callout_bar.rs",
        "richtext/block_handle.rs",
    ] {
        let text = read(rel);
        assert_absent(
            rel,
            &text,
            &[
                "fn measure_range(",
                "fn layout_inline(",
                "fn build_scene(",
                "fn caret_rect(",
                "fn selection_rects(",
                "fn line_width_for_offset(",
            ],
        );
    }
    // Phase-20 M3 块手柄/块菜单：几何只经核心 query::block_at 与 LaidDoc 块顶，动作走命令层事务。
    let handle = read("richtext/block_handle.rs");
    assert!(handle.contains("query::block_at("));
    assert!(handle.contains("can_move_block("));
    assert!(handle.contains("menu_system::dropdown("));
    assert!(handle.contains("run_move_block("));
    assert!(handle.contains("run_delete_block("));
    assert!(handle.contains("run_copy_block_markdown("));
    assert_absent(
        "richtext/block_handle.rs",
        &handle,
        &["fn hit_test(", "fn block_rect(", "fn block_at("],
    );
    let handle_at = mod_rs.find("block_handle::render(");
    assert!(
        hits_at.is_some_and(|at| handle_at.is_some_and(|h| at < h))
            && handle_at.is_some_and(|h| menu_at.is_some_and(|m| h < m)),
        "block handle overlay renders after operation buttons and before the context menu"
    );
    // Phase-20 M4 拖拽排序：几何只消费 LaidDoc 顶层块顶/块高，落点走命令层 move_block_to
    // （核心 block_ops 重排事务）；指示线固定 widget id（P-059）且画布不拦指针。
    let drag = read("richtext/block_drag.rs");
    assert!(drag.contains("LaidDoc"));
    assert!(drag.contains("run_move_block_to("));
    assert!(drag.contains("set_scroll_offset("));
    assert!(drag.contains("richtext-block-drop-line"));
    assert!(drag.contains("pointer_events_none("));
    assert!(read("richtext/block_handle.rs").contains("block_drag::poll("));
    assert!(handle.contains("block_drag::poll("));
    assert!(input.contains("block_drag_engaged("));
    let shortcuts = read("shell/shortcuts.rs");
    assert!(shortcuts.contains("block_drag_engaged("));
    assert_absent(
        "richtext/block_drag.rs",
        &drag,
        &[
            "fn measure_range(",
            "fn layout_inline(",
            "fn build_scene(",
            "fn caret_rect(",
            "fn selection_rects(",
            "fn hit_test(",
        ],
    );
}

/// M4c-2：旧预览回退路径（旧渲染/窗口化/第二套表格/HTML/行内排版/高度表）已删除，
/// 阅读、译文、缩略图无条件走统一基座；内部回退开关不得回潮。
#[test]
fn legacy_preview_fallback_and_second_layout_stay_deleted() {
    let src = crate_root().join("src");
    for gone in [
        "preview/md_view.rs",
        "preview/md_view_tests.rs",
        "preview/md_window.rs",
        "preview/md_extra.rs",
        "preview/md_inline.rs",
        "preview/md_list.rs",
        "preview/table.rs",
        "preview/table_tests.rs",
        "preview/callout.rs",
        "preview/code.rs",
        "preview/link_action.rs",
        "preview/html",
        "preview/inline_text",
        "preview/math/inline.rs",
        "preview/math/inline_layout.rs",
        "preview/math/inline_select.rs",
        "preview/math/inline_source.rs",
        "preview/math/inline_tests.rs",
        "gallery/thumb/render.rs",
        "md_base/shadow_tests.rs",
        "richtext/tests_baseline.rs",
    ] {
        assert!(
            !src.join(gone).exists(),
            "retired M4c-2 legacy preview module returned: {gone}"
        );
    }
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "base_reading.enabled",
            "AIMIO_MD_LEGACY_PREVIEW",
            "md_view::",
            "md_window::",
            "md_extra::",
            "preview::code::",
            "BlockWindow",
            "RowWindow",
            "CodeCtx",
            "CodeSession",
            "render_block_inner",
            "render_markdown(",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains retired legacy-preview symbol `{needle}`"
            );
        }
    }
    // 阅读 / 译文 / 缩略图入口无条件走统一基座，不再有第二套渲染选择分支。
    let panes = read("workspace/panes.rs");
    assert!(panes.contains("reading_base::render_document("));
    assert!(
        !panes.contains("source_doc") && !panes.contains("md_view"),
        "reading page must not keep an alternate preview render branch"
    );
    let translate_view = read("translate/translate_view.rs");
    assert!(translate_view.contains("translate_base::render("));
    let thumb_state = read("gallery/thumb/state.rs");
    let thumb_state_doc = read("gallery/thumb/state_doc.rs");
    assert!(
        thumb_state_doc.contains("raster::rasterize_doc("),
        "thumbnails rasterize through the single thumbnail department"
    );
    let thumb_raster = read("gallery/thumb/raster.rs");
    assert!(thumb_raster.contains("base_render::render_document("));
    assert!(thumb_raster.contains("Offscreen::with_fonts("));
    assert!(!thumb_state.contains("super::render::render"));
    let app = read("app.rs");
    assert!(!app.contains("base_reading.enabled"));
}

/// UI 设计系统守卫：输入框一律走 `ui::input::TextField`（外层 1px 边框 + 聚焦 accent
/// 发丝线，无 cpui 原生 3px 焦点环）；禁止页面直接调用 `ui.text_input` / `ui.textarea`。
#[test]
fn raw_text_inputs_go_through_design_system() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        if rel == "ui/input.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [".text_input(", ".textarea("] {
            assert!(
                !code.contains(needle),
                "app src/{rel} calls raw `ui{needle}...)`; use `crate::ui::input::TextField` \
                 so the focus is a 1px accent hairline instead of cpui's 3px ring"
            );
        }
    }
}

/// ADR-0022：焦点环全局统一 1px accent 发丝线（由 theme.focus_ring_width + ring 驱动，
/// 原生与 `.focusable()` 自绘组件自动生效）；禁止页面手写 `Style::ring` 另搞一套粗细/颜色。
#[test]
fn manual_focus_rings_are_forbidden() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains(".ring("),
            "app src/{rel} hand-writes `Style::ring(...)`; the focus ring is standardized at \
             1px accent via theme (ADR-0022), use `.focusable()` / `focus_within` instead"
        );
    }
}

/// Q-204：界面字重统一 400（标题靠字号分层；唯一例外品牌 logo 首字块 `ui/provider_logo.rs`）。
#[test]
fn ui_font_weights_are_uniform() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        if rel == "ui/provider_logo.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [".font_medium()", ".font_bold()", ".font_semibold()"] {
            assert!(
                !code.contains(needle),
                "app src/{rel} uses `{needle}`; UI text is 400 only (typography.md, Q-204)"
            );
        }
    }
}

/// Q-204：动效只经 `ui/motion` 的时长档与预设（展开 fold、面板 panel、游动 glide、平滑滚动）。
/// 出口自身是唯一白名单；任何页面/业务模块都不得手写 `Motion::new` / `animate_with`。
#[test]
fn manual_motion_timings_are_forbidden() {
    const ALLOWLIST: &[&str] = &["ui/motion/mod.rs"];
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        if ALLOWLIST.contains(&rel.as_str()) {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in ["Motion::new(", ".animate_with("] {
            assert!(
                !code.contains(needle),
                "app src/{rel} hand-writes `{needle}`; use the ui::motion presets \
                 (motion-standards.md, Q-204)"
            );
        }
    }
}

/// Q-204：界面颜色只经 theme / token（component-standards §6）；禁止页面/控件手写
/// `Color::hex` / `Color::rgb` / `Color::rgba`。白名单只留 token/主题/品牌与既有定稿装饰 owner。
#[test]
fn ui_colors_come_from_tokens() {
    const ALLOWLIST: &[&str] = &[
        "ui/tokens.rs",
        "ui/provider_logo.rs",
        "preview/document_theme.rs",
        "preview/diagram_theme.rs",
    ];
    const ALLOW_PREFIXES: &[&str] = &["gallery/card/"];
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        if ALLOWLIST.contains(&rel.as_str())
            || ALLOW_PREFIXES.iter().any(|prefix| rel.starts_with(prefix))
        {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in ["Color::hex(", "Color::rgb(", "Color::rgba("] {
            assert!(
                !code.contains(needle),
                "app src/{rel} hand-writes `{needle}`; use theme / tokens \
                 (component-standards.md §6, Q-204)"
            );
        }
    }
}

/// Q-204：自绘可聚焦控件必须有无障碍名称（component-standards.md §3）。
///
/// 按 `;` 切语句：语句含 `.focusable()` 必须同句含 `.aria_label(`。
/// 跳过测试文件；白名单逐条写明标签在哪补（绑定链/调用方）。
#[test]
fn focusable_controls_have_aria_labels() {
    const ALLOWLIST: &[(&str, &str)] = &[
        (
            "ui/buttons.rs",
            "canvas 先设 aria_role/aria_label，再以赋值语句启用 focusable",
        ),
        (
            "richtext/selection_toolbar.rs",
            "标签在下一个 canvas.aria_role/aria_label 绑定语句",
        ),
        (
            "ui/menu_row.rs",
            "MenuRowWidget 的标签由 ui.add(...) 调用方补",
        ),
    ];
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        if ALLOWLIST.iter().any(|(path, _)| *path == rel) {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for statement in code.split(';') {
            if statement.contains(".focusable()") {
                assert!(
                    statement.contains(".aria_label("),
                    "app src/{rel} makes a self-drawn control focusable without \
                     .aria_label(...): `{}` (component-standards.md §3, Q-204)",
                    statement.trim()
                );
            }
        }
    }
}

/// Phase-14 结构守卫：工作区/文件/文档域纯逻辑只经 `aimio-workspace` 公开入口调用，
/// app 不得再定义扫描/过滤/写盘/链接/大纲/文件动作实现，也不得直接依赖回收站 crate。
#[test]
fn workspace_domain_logic_lives_in_aimio_workspace() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "fn scan(",
            "fn read_dir(",
            "fn normalize_config_paths(",
            "fn document_trail(",
            "fn build_rows(",
            "fn format_of(",
            "fn filter_outcome(",
            "fn heading_slugs(",
            "fn github_slug(",
            "fn same_file(",
            "fn resolve_link(",
            "fn heading_plain(",
            "fn plain_titles(",
            "fn extract_outline(",
            "fn write_document(",
            "fn plan_save_as(",
            "fn modified_since(",
            "fn migrate_caches_in(",
            "fn markdown_targets(",
            "fn next_path(",
            "fn valid_component(",
            "fn rename_case_only_with(",
            "fn is_cross_device(",
            "fn map_path(",
            "fn count_dirs(",
            "fn collect_dirs(",
            "fn move_targets(",
            "fn move_to(",
            "fn delete_with(",
            "trash::",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains workspace-domain implementation `{needle}` (Phase-14 structure guard)"
            );
        }
    }
    let workspace_mod = read("workspace/mod.rs");
    assert!(
        workspace_mod.contains("aimio_workspace::"),
        "app workspace module must call aimio-workspace public entries"
    );
    let manifest = fs::read_to_string(crate_root().join("Cargo.toml")).expect("manifest");
    assert!(manifest.contains("aimio-workspace"));
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("[dependencies] section");
    assert!(
        !deps
            .lines()
            .any(|line| line.trim_start().starts_with("trash")),
        "trash dependency belongs to aimio-workspace"
    );
}

/// Q-205-A：菜单 / 快捷键页的键位查询与标签引用只能使用 `aimio-actions` 注册表里的动作 id。
///
/// 扫描 `shortcut_text` / `shortcuts::{hint,stroke,tooltip,label}` 调用中的字符串字面量
/// （arg 位置按签名：查询取第 2 参，`label` 取第 1 参）与 `MenuEntry.shortcut` 字面量；
/// 任何不存在的动作 id（含旧下划线写法）立即失败。跳过测试文件。
#[test]
fn action_ids_used_in_menus_and_shortcuts_exist_in_registry() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let text = fs::read_to_string(&file).expect("source");
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for (needle, id_arg) in [
            ("shortcut_text(", 1usize),
            ("shortcuts::hint(", 1),
            ("shortcuts::stroke(", 1),
            ("shortcuts::tooltip(", 1),
            ("shortcuts::label(", 0),
        ] {
            let mut rest = code.as_str();
            while let Some(at) = rest.find(needle) {
                let call = &rest[at + needle.len()..];
                rest = call;
                let Some(end) = matching_paren(call) else {
                    continue;
                };
                let args = split_args(&call[..end]);
                let Some(arg) = args.get(id_arg) else {
                    continue;
                };
                let Some(quoted) = quoted_literal(arg) else {
                    continue;
                };
                assert!(
                    aimio_actions::action(&quoted).is_some(),
                    "app src/{rel} uses unknown action id `{quoted}` in {needle}..."
                );
            }
        }
        let mut rest = code.as_str();
        while let Some(at) = rest.find("shortcut: Some(\"") {
            let tail = &rest[at + "shortcut: Some(\"".len()..];
            let end = tail.find('"').expect("closing quote");
            let id = &tail[..end];
            assert!(
                aimio_actions::action(id).is_some(),
                "app src/{rel} uses unknown action id `{id}` in MenuEntry.shortcut"
            );
            rest = &tail[end..];
        }
    }
}

/// Phase-29 M4：统一选区（`TextDoc.selection`）与单一 `SourceDisplay` 展开状态守卫。
#[test]
fn phase29_unified_selection_and_display_guards() {
    let reading = read("workspace/reading_base/mod.rs");
    let start = reading
        .find("pub(crate) struct ReadingBase {")
        .expect("ReadingBase struct");
    let end = reading[start..]
        .find("\n}")
        .map(|offset| start + offset)
        .expect("ReadingBase struct end");
    let reading_fields: String = reading[start..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !reading_fields.contains("selection"),
        "ReadingBase must not hold a local selection field (canonical selection lives in TextDoc)"
    );
    let panes = read("workspace/panes.rs");
    assert!(
        panes.contains("let selection_before = app.text.selection();")
            && panes.contains("app.text.set_selection(selection);"),
        "reading page (incl. split right pane) reads/writes the canonical TextDoc selection"
    );
    assert!(
        panes.contains("app.layout == Layout::Split")
            && panes.contains("app.source_editor.refocus = true")
            && panes.contains("app.source_editor.follow = true"),
        "split right-pane selection returns focus and reveals caret in the left source editor"
    );
    let app = read("app.rs");
    assert!(
        app.contains("editor.selection = self.text.selection().snapped(&editor.doc.source);"),
        "derived planner selection mirrors TextDoc selection every frame"
    );
    let overlay = read("workspace/reading_base/overlay.rs");
    let selection_overlay = read("workspace/reading_base/selection.rs");
    assert!(
        overlay.contains("super::selection::paint(")
            && selection_overlay.contains("query::text_selection_rects("),
        "readonly preview paints selection highlight through the selection helper"
    );
    assert!(
        !selection_overlay.contains("caret_rect_for_source("),
        "readonly preview must not paint a collapsed caret marker"
    );
    let blocks = read("richtext/blocks.rs");
    let render = read("richtext/render.rs");
    let reading = read("workspace/reading_base/mod.rs");
    assert!(
        blocks.contains("fn source_fold_progress(")
            && render.contains("source_fold_progress(")
            && reading.contains("fn source_fold_progress("),
        "source card expand/collapse fold progress is driven by the shared motion fold on both pages"
    );
    assert!(
        blocks.contains("fn keep_source_viewport(")
            && blocks.contains("keep_source_viewport(app)")
            && blocks.contains("app.viewport.pending_anchor = app.viewport.anchor")
            && blocks.contains("app.rich_editor.follow = false"),
        "source card toggle/layout keeps the viewport anchored instead of scrolling to the card"
    );
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "source_open",
            "source_fading",
            "source_media",
            "source_reveal",
            "source_target:",
            "expanded_blocks",
            "selected_block",
            "paint_selected_ring",
            "MathTarget::Block",
            "struct TextDoc",
            "struct EditorState",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains retired Phase-29 state `{needle}`"
            );
        }
        if rel.starts_with("editor/") || rel.starts_with("richtext/") || rel.starts_with("md_base/")
        {
            assert!(
                !code.contains("chars().count()"),
                "app src/{rel} estimates width by character count (use TextEngine measurement)"
            );
        }
    }
}

/// Phase-29 M3：`TextDoc` 是唯一可变真源；正文编辑只能经规划器产出 `TextEdit` 写入，
/// 不得复活字符串副本、导出回写或第二份富编辑历史。
#[test]
fn unified_source_truth_has_no_second_editor_copy() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for needle in [
            "sync_rich_to_app",
            "ensure_rich_session",
            "pub(crate) editor: String",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains retired second-copy symbol `{needle}` (Phase-29 M3)"
            );
        }
        if rel.starts_with("richtext/") {
            for needle in [
                "EditPlanner::from_source(",
                "edit_source_block(",
                ".history.",
                "editor.export(",
                "editor.undo(",
                "editor.redo(",
            ] {
                assert!(
                    !code.contains(needle),
                    "app src/{rel} bypasses TextDoc through `{needle}` (Phase-29 M3)"
                );
            }
            assert!(
                !code.contains("App.editor") && !code.contains("app.editor"),
                "app src/{rel} reads retired `App.editor` string copy"
            );
        }
    }
    let bridge = read("richtext/bridge.rs");
    assert!(
        bridge.contains("self.text.apply(edit)"),
        "正文规划器产出的 TextEdit 必须落到唯一文本真源 TextDoc"
    );
    let command = read("richtext/command.rs");
    assert!(
        command.contains("commit_editor_edits("),
        "正文命令提交统一走 TextDoc 提交入口"
    );
}

fn matching_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    for (index, ch) in s.char_indices() {
        if ch == '"' {
            in_string = !in_string;
        }
        if in_string {
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_args(s: &str) -> Vec<&str> {
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut in_string = false;
    for (index, ch) in s.char_indices() {
        if ch == '"' {
            in_string = !in_string;
        }
        if in_string {
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(&s[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    args.push(&s[start..]);
    args
}

fn quoted_literal(arg: &str) -> Option<String> {
    let start = arg.find('"')?;
    let rest = &arg[start + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

/// Q-204-K（G-06）：设置页原生开关/下拉必须有无障碍名称（component-standards.md §3/§9）。
///
/// 设置行的说明文字在左侧标签上，控件自身文本为空，所以每个 `ui.switch` / `ui.select`
/// 语句链必须同句带 `.aria_label(...)`。跳过测试文件。
#[test]
fn settings_native_controls_have_accessible_names() {
    let dir = crate_root().join("src").join("settings");
    let mut files = Vec::new();
    collect_rs(&dir, &mut files);
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("tests") || name.ends_with("_tests.rs") {
            continue;
        }
        let rel = file
            .strip_prefix(crate_root().join("src"))
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        let text = fs::read_to_string(&file).expect("source");
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for statement in code.split(';') {
            if statement.contains("ui.switch(") || statement.contains("ui.select(") {
                assert!(
                    statement.contains(".aria_label("),
                    "app src/{rel} native control needs .aria_label(...): `{}` \
                     (component-standards.md §9 G-06, Q-204-K)",
                    statement.trim()
                );
            }
        }
    }
}
