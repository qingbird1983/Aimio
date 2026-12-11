//! 文档视图：编辑器与右栏（原文预览 / 译文视图），以及空态与错误态。
//!
//! 布局（[`Layout`]）与翻译开关是两个互不隶属的维度：布局决定编辑器与右栏谁在场，
//! 翻译开关决定右栏画原文预览还是译文（[`TranslationMode`] 再决定译文怎么摆）。
//! 右栏的两侧互斥：预览与译文共用一个 `TextView`，切换时只同步可见的那一侧
//! （Q-010 决策日志：隐藏的一侧不刷新，省掉一次全量解析）。
//!
//! 翻译中编辑器只读：编辑与翻译互斥（翻译状态下冻结编辑，编辑状态下冻结翻译）。

use std::path::{Path, PathBuf};

use aimio_config::{DefaultLayout, DefaultTranslation, OutlineSide};
use aimio_i18n::{Text, tr};
use aimio_translate::TRANSLATE_LINK_PREFIX;
use gpui_kit::base::text::TextView;
use gpui_kit::component::{
    ActiveTheme as _,
    input::Editor,
    resizable::{h_resizable, resizable_panel},
    text::MarkdownExtensions,
    v_flex,
};
use gpui_kit::gpui::{
    AnimationExt as _, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, SpringAnimation, Styled as _, Window, px, relative,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App;
use crate::document::Document;
use crate::outline::{
    FLOAT_BOTTOM, FLOAT_TOP, FLOAT_X, PAGE_BOTTOM, PANEL_TOP, PANEL_WIDTH, float_height,
};
use crate::rail::RAIL_SPRING;
use crate::title_bar::TOPBAR_HEIGHT;

/// 正文布局：决定编辑器与右栏谁在场。
///
/// 布局与翻译是两组互不隶属的状态：布局只管「谁在场」，翻译只管「右栏显示原文还是译文」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// 只编辑器（源码）。
    Source,
    /// 编辑器 + 右栏（分栏）。
    Split,
    /// 只右栏（预览）。
    Preview,
}

/// 译文视图里原文与译文怎么摆。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TranslationMode {
    /// 译文替换原文（只显示译文）。
    Replace,
    /// 原文 + 译文逐段对照。
    SideBySide,
}

/// 主区显示什么：文档视图、文档库宫格，或整页替换的设置页。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MainView {
    Document,
    Gallery,
    Settings,
}

impl From<DefaultLayout> for Layout {
    fn from(value: DefaultLayout) -> Self {
        match value {
            DefaultLayout::Source => Layout::Source,
            DefaultLayout::Split => Layout::Split,
            DefaultLayout::Preview => Layout::Preview,
        }
    }
}

impl From<DefaultTranslation> for TranslationMode {
    fn from(value: DefaultTranslation) -> Self {
        match value {
            DefaultTranslation::Replace => TranslationMode::Replace,
            DefaultTranslation::SideBySide => TranslationMode::SideBySide,
        }
    }
}

impl App {
    /// 文档所在目录：frontmatter 插件的图片相对路径基准。
    fn document_base(&self) -> PathBuf {
        self.document_path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// 阅读区的 Markdown 扩展：GFM 之外加 frontmatter 元数据表、HTML `<img>`
    /// 与 GitHub 常用 HTML 子集（Q-072，容器对齐经共享状态栈传递）。
    fn markdown_extensions(&self) -> MarkdownExtensions {
        let base = self.document_base();
        let align = crate::html_img::AlignStack::default();
        MarkdownExtensions::default()
            .frontmatter()
            .plugin(crate::frontmatter::FrontmatterPlugin)
            .plugin(crate::html_img::HtmlImagePlugin::block(base.clone()))
            .plugin(crate::html_img::HtmlImagePlugin::inline(base.clone()))
            .plugin(crate::html_img::MarkdownImagePlugin::new(
                base.clone(),
                align.clone(),
            ))
            .plugin(crate::html_render::HtmlBlockPlugin::new(
                align.clone(),
                base.clone(),
            ))
            .plugin(crate::html_render::HtmlInlinePlugin)
            .plugin(crate::math_plugin::MathPlugin)
            .plugin(crate::math_plugin::InlineMathPlugin)
            .plugin(crate::mermaid::MermaidPlugin)
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // 右键菜单与快捷键共用同一组动作（Q-070）：闭包只捕获 locale，动作经根节点分发。
        let locale = self.locale;
        gpui_kit::gpui::div()
            .id("aimio-editor")
            .size_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .child(
                Editor::new(&self.editor_state)
                    .h(relative(1.))
                    .p_0()
                    .border_0()
                    .context_menu(move |menu, _window, _cx| {
                        menu.menu(
                            gpui_kit::SharedString::from(tr(locale, Text::EditorSelectionBold)),
                            Box::new(crate::shortcuts::SelectionBold),
                        )
                        .menu(
                            gpui_kit::SharedString::from(tr(locale, Text::EditorSelectionCode)),
                            Box::new(crate::shortcuts::SelectionCode),
                        )
                        .menu(
                            gpui_kit::SharedString::from(tr(locale, Text::EditorSelectionLink)),
                            Box::new(crate::shortcuts::SelectionLink),
                        )
                        .separator()
                        .menu(
                            gpui_kit::SharedString::from(tr(locale, Text::TranslateSelection)),
                            Box::new(crate::shortcuts::TranslateSelection),
                        )
                    })
                    // 翻译进行中冻结编辑：译文与编辑不同时进行。
                    .readonly(self.running),
            )
    }

    /// 右栏正文：原文预览或译文视图（切换入口在顶栏翻译分组）。
    fn render_right_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let dark = cx.theme().is_dark();
        let extensions = self.markdown_extensions();
        let image_base = self.document_base();
        // 远程图通道（Q-073）：绑定刷新目标与代理快照，并补发行内闭包入队的新 URL。
        let weak = cx.weak_entity();
        let proxy = self.effective_proxy();
        crate::remote_image::bind_refresh(cx, weak, proxy);
        crate::remote_image::flush(cx);
        let body = if !self.translation_on {
            let image_base = image_base.clone();
            TextView::new(&self.preview_state)
                .markdown_extensions(extensions)
                .style(crate::document_theme::text_style(dark))
                .text_size(px(crate::document_theme::BODY))
                .line_height(px(crate::document_theme::LINE_HEIGHT))
                .image_source(move |uri| {
                    let src = uri.as_ref();
                    if crate::remote_image::is_remote(src) {
                        // 行内闭包拿不到 App：入队交给入口 flush；path 作为图片键
                        // 只在文件就绪后首次使用（失败态会被 gpui 图片缓存记住）。
                        crate::remote_image::queue(src);
                        return gpui_kit::gpui::ImageSource::from(
                            crate::remote_image::cache_path(src)
                                .filter(|path| path.is_file())
                                .unwrap_or_else(|| {
                                    std::path::PathBuf::from(crate::remote_image::PENDING_KEY)
                                }),
                        );
                    }
                    crate::html_img::image_source(&image_base, src)
                })
                .scrollable(true)
                .selectable(true)
                .px_5()
                .h(relative(1.))
                .into_any_element()
        } else {
            // 块级列表：一行一个顶层块，流式回填只改当前块（Q-037）。
            let rows = self.translation.rows.clone();
            let weak = cx.weak_entity();
            gpui_kit::gpui::list(self.translation.list.clone(), move |ix, _window, _cx| {
                let text = rows.borrow().get(ix).cloned().unwrap_or_default();
                let weak = weak.clone();
                let image_base = image_base.clone();
                TextView::markdown(format!("translation-block-{ix}"), text)
                    .markdown_extensions(extensions.clone())
                    .style(crate::document_theme::text_style(dark))
                    .text_size(px(crate::document_theme::BODY))
                    .line_height(px(crate::document_theme::LINE_HEIGHT))
                    .image_source(move |uri| {
                        let src = uri.as_ref();
                        if crate::remote_image::is_remote(src) {
                            crate::remote_image::queue(src);
                            return gpui_kit::gpui::ImageSource::from(
                                crate::remote_image::cache_path(src)
                                    .filter(|path| path.is_file())
                                    .unwrap_or_else(|| {
                                        std::path::PathBuf::from(crate::remote_image::PENDING_KEY)
                                    }),
                            );
                        }
                        crate::html_img::image_source(&image_base, src)
                    })
                    .selectable(true)
                    .pb(px(12.))
                    .on_link_click(move |url, _event, _window, cx| {
                        // 「翻译此段」入口：只拦截本应用自己的链接，其余交给系统处理。
                        if let Some(key) = url.strip_prefix(TRANSLATE_LINK_PREFIX) {
                            let key = key.to_owned();
                            weak.update(cx, |this, cx| this.start_translation(Some(vec![key]), cx))
                                .ok();
                        }
                    })
                    .into_any_element()
            })
            .px_5()
            .h(relative(1.))
            .into_any_element()
        };

        gpui_kit::gpui::div()
            .relative()
            .size_full()
            .child(body)
            .into_any_element()
    }

    /// 单栏正文套列宽上限并居中（Q-019）；全宽档不套。
    ///
    /// 限宽放在 `TextView` 外层（而不是给它加内边距）：文本区域的宽度因此恒为上限，
    /// 左栏收放时预览不必重新测量块——这正是 Q-020 让占位与面板同步的前提。
    fn single_column(&self, pane: AnyElement) -> AnyElement {
        let Some(cap) = crate::body_width::column_max(self.config.body_width) else {
            return pane;
        };
        gpui_kit::gpui::div()
            .size_full()
            .flex()
            .justify_center()
            .child(
                gpui_kit::gpui::div()
                    .w_full()
                    .max_w(px(cap))
                    .min_w_0()
                    .h_full()
                    .child(pane),
            )
            .into_any_element()
    }

    /// 阅读栏 + 目录层：目录是页边上的浮层（quiet-md 的 catalogue），不参与正文布局，
    /// 所以开关和切换形态都不会重排正文；页边放不下时改悬浮（半透明玻璃层）。
    fn reading(&self, window: &Window, capped: bool, cx: &mut Context<Self>) -> AnyElement {
        let pane = self.render_right_pane(cx);
        let content = if capped {
            self.single_column(pane)
        } else {
            pane
        };
        gpui_kit::gpui::div()
            .relative()
            .size_full()
            // 底部留白与目录共用同一条线：正文视口、目录都停在窗口上方 `PAGE_BOTTOM`。
            .pb(px(PAGE_BOTTOM))
            .child(content)
            .child(self.outline_layer(window, capped, cx))
            .child(self.outline_trigger(window, capped, cx))
            .into_any_element()
    }

    /// 目录层：页边上的浮层（quiet-md 的 catalogue），不参与正文布局；
    /// 页边放不下时改悬浮（半透明玻璃层）。开关与两侧切换都只动这一层。
    fn outline_layer(&self, window: &Window, capped: bool, cx: &mut Context<Self>) -> AnyElement {
        let side = self.config.outline_side;
        let docked = self.outline_docked(window, capped);
        let target = px(if self.outline_open { PANEL_WIDTH } else { 0. });
        let inset = px(if docked { 0. } else { FLOAT_X });
        let top = if docked { PANEL_TOP } else { FLOAT_TOP };
        let bottom = px(if docked { PAGE_BOTTOM } else { FLOAT_BOTTOM });
        // 悬浮卡片按内容收缩：条目少时是一张小卡片，多时到可用高度后内部滚动。
        let available =
            f32::from(window.viewport_size().height) - TOPBAR_HEIGHT - top - f32::from(bottom);
        let float_h = float_height(self.outline.len(), available);
        let panel = gpui_kit::gpui::div()
            .h_full()
            .w(px(PANEL_WIDTH))
            .child(self.outline_panel(cx));
        // 面板常驻：宽度 0 ↔ 240 用左栏同一条弹簧，开 / 收都有动画；页边放得下时不铺底色，
        // 放不下时才铺半透明底、圆角、发丝线与阴影（悬浮）。
        gpui_kit::gpui::div()
            .absolute()
            .top(px(top))
            .when(docked, |this| this.bottom(bottom))
            .when(!docked, |this| this.h(px(float_h)))
            .when(side == OutlineSide::Left, |this| this.left(inset))
            .when(side == OutlineSide::Right, |this| this.right(inset))
            .flex()
            .when(side == OutlineSide::Right, |this| this.justify_end())
            .overflow_hidden()
            // 整块面板挡住指针：滚轮/点击不会穿透到下面的正文（悬浮时尤其明显）。
            .occlude()
            .when(!docked, |this| {
                this.rounded(px(10.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover.opacity(0.95))
                    .shadow_lg()
            })
            .with_spring(
                SharedString::from("outline-dock"),
                SpringAnimation::new(RAIL_SPRING).to(target).from(px(0.)),
                move |this, width| {
                    let this = this.w(width);
                    if docked {
                        this
                    } else {
                        // 悬浮层随宽度淡入淡出，滑出时不会剩下一块空玻璃。
                        this.opacity(f32::from(width) / PANEL_WIDTH)
                    }
                },
            )
            .child(panel)
            .into_any_element()
    }

    /// 文档区：正文（源码 / 预览 / 分栏）+ 目录。三种布局共用同一条底部留白；
    /// 目录挂在阅读栏上（分栏时只盖预览，不盖编辑器），页边放不下时悬浮。
    pub(crate) fn render_body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        match &self.document {
            Document::Loaded { .. } => {
                // overflow 包在外层普通 div 上：ResizablePanel 上加会裁掉拖拽手柄（P-001 坑 3）。
                let frame = || gpui_kit::gpui::div().flex_1().min_h_0().overflow_hidden();
                match self.layout {
                    Layout::Source => frame()
                        .pb(px(PAGE_BOTTOM))
                        .child(self.render_editor(cx))
                        .into_any_element(),
                    Layout::Preview => frame()
                        .child(self.reading(window, true, cx))
                        .into_any_element(),
                    Layout::Split => frame()
                        .child(
                            h_resizable("aimio-main")
                                .child(
                                    resizable_panel()
                                        .size(px(620.))
                                        .size_range(px(320.)..px(1000.))
                                        .child(
                                            gpui_kit::gpui::div()
                                                .size_full()
                                                .pb(px(PAGE_BOTTOM))
                                                .child(self.render_editor(cx)),
                                        ),
                                )
                                .child(resizable_panel().child(self.reading(window, false, cx))),
                        )
                        .into_any_element(),
                }
            }
            Document::Failed { name, error } => {
                let hint = tr(self.locale, Text::ErrorHintEncoding);
                let detail = [name.clone(), error.clone(), String::new(), hint.to_owned()];
                let lines: Vec<&str> = detail.iter().map(String::as_str).collect();
                self.notice(tr(self.locale, Text::ErrorTitle), &lines, cx)
            }
            Document::None => self.notice(
                tr(self.locale, Text::EmptyTitle),
                &[
                    tr(self.locale, Text::EmptyHintOpen),
                    tr(self.locale, Text::EmptyHintSamples),
                ],
                cx,
            ),
        }
    }

    fn notice(&self, title: &str, lines: &[&str], cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(
                gpui_kit::gpui::div()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.to_owned()),
            )
            .children(lines.iter().map(|line| {
                gpui_kit::gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child((*line).to_owned())
            }))
            .into_any_element()
    }
}
