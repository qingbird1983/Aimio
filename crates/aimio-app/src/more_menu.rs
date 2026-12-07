//! 顶栏「更多」菜单：一个入口收纳低频动作（Q-021）。
//!
//! 面板一行一个动作，图标 + 文字自解释——比一排只能靠气泡辨认的小图标好读，也给
//! 「页面宽度」这类设置型入口一个去处。两条**发丝线**（左右各留 8，两头不到边）把
//! 「视图」与「动作」分开：
//!
//! ```text
//! 页面设置 ‹      ← 悬停向左展开二级面板：三张小预览卡片（标准 / 较宽 / 全宽）
//! ─────────
//! 译文            ← 勾选态；点已勾选的那项 = 回原文
//! 对比
//! ─────────
//! 保存
//! 导出
//! ```
//!
//! 二级面板里的三张卡片与**设置页 › 通用 › 正文宽度是同一个设置**：都读写 `config.body_width`
//! （`BodyWidth`），像素只在 [`crate::body_width`]。两处入口、一份状态。卡片画的是缩小版面
//! （纸宽随档位变 + 四条线），当前档用 2px 深边框标出。
//!
//! 将来加功能先问一句「该不该进这个面板」：低频、单一动作、不必常驻可见的进这里；
//! 高频动作仍占顶栏图标位（同一动作只放一处，standards/10 §2）。

use aimio_config::BodyWidth;
use aimio_i18n::{Locale, Text, tr};
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::base::Popover;
use gpui_kit::component::{ActiveTheme as _, h_flex, kbd::Kbd, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, App as GpuiApp, ClickEvent, Context, Hsla, InteractiveElement as _,
    IntoElement, Keystroke, ParentElement as _, SharedString, Stateful, Styled as _, WeakEntity,
    Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::{App, Layout, TranslationMode};
use crate::document::Document;
use crate::sidebar::{hover_fills, ink2, muted};
use crate::title_bar::{ICON_BUTTON, ICON_BUTTON_RADIUS, icon};

/// 面板宽、条目高、条目圆角、勾选位宽；二级面板宽与三张页宽卡片的几何。
pub(crate) const MENU_WIDTH: f32 = 208.;
pub(crate) const MENU_ITEM_HEIGHT: f32 = 30.;
pub(crate) const MENU_ITEM_RADIUS: f32 = 7.;
pub(crate) const MENU_CHECK_WIDTH: f32 = 16.;
pub(crate) const MENU_TEXT: f32 = crate::typography::TEXT;

/// 页宽卡片：62×72，圆角 10，间距 10；面板 = 3 卡 + 2 缝 + 左右各 8 = 222。
pub(crate) const CARD_WIDTH: f32 = 62.;
pub(crate) const CARD_HEIGHT: f32 = 72.;
pub(crate) const CARD_RADIUS: f32 = 10.;
pub(crate) const CARD_GAP: f32 = 10.;
pub(crate) const CARD_LABEL: f32 = 11.;
/// 卡片里那块「纸」的基准尺寸；档位决定它的实际宽度（见 [`sheet_width`]）。
pub(crate) const SHEET_WIDTH: f32 = 46.;
pub(crate) const SHEET_HEIGHT: f32 = 30.;
pub(crate) const SUBMENU_WIDTH: f32 = CARD_WIDTH * 3. + CARD_GAP * 2. + 16.;

impl App {
    /// 「更多」入口：三横杠图标 + 悬停气泡「更多」，点开是上面那个面板。
    ///
    /// 面板用 `base::Popover` 的 `trigger_with`（与原来的译文下拉同一条路）：组件版
    /// `Popover::trigger` 要求 trigger 实现 `Selectable`，自绘 32×32 图标按钮做不到。
    pub(crate) fn render_more_menu(&self, hover: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let weak = cx.weak_entity();
        let open = self.more_menu_open;
        let submenu = self.more_submenu_open;
        let width = self.config.body_width;
        let translation_on = self.translation_on;
        let mode = self.translation_mode;
        // 源码布局下翻译只对右栏有意义：两条译文项画灰，其余（保存 / 导出 / 页宽）照常。
        let frozen = self.layout == Layout::Source;
        let dirty = self.dirty;
        let can_export = matches!(self.document, Document::Loaded { .. }) && self.units_ready;
        let can_save_as = matches!(self.document, Document::Loaded { .. });

        let open_key = self.shortcut("open_file");
        let save_key = self.shortcut("save");
        let save_as_key = self.shortcut("save_as");
        let replace_key = self.shortcut("translation_replace");
        let side_key = self.shortcut("translation_side_by_side");

        let on_open_change = {
            let weak = weak.clone();
            move |open: &bool, _window: &mut Window, cx: &mut GpuiApp| {
                weak.update(cx, |this, cx| {
                    this.more_menu_open = *open;
                    if !*open {
                        this.more_submenu_open = false;
                    }
                    cx.notify();
                })
                .ok();
            }
        };
        let content_weak = weak.clone();

        Popover::new("more-menu")
            .anchor(Anchor::TopRight)
            .open(open)
            .on_open_change(on_open_change)
            .trigger_with(move |is_open, _window, cx| {
                let hint = tr(locale, Text::More);
                div()
                    .id("more-menu-trigger")
                    .w(px(ICON_BUTTON))
                    .h(px(ICON_BUTTON))
                    .rounded(px(ICON_BUTTON_RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(ink2(cx))
                    .cursor_pointer()
                    .when(is_open, |this| this.bg(hover))
                    .hover(move |this| this.bg(hover))
                    .when(!is_open, |this| {
                        this.tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                    })
                    .child(icon(IconName::Ellipsis, 16., ink2(cx)))
                    .into_any_element()
            })
            .content(move |_state, _window, cx| {
                let hover = hover_fills(cx).0;
                let normal = ink2(cx);
                let dim = cx.theme().foreground.alpha(0.3);
                let tone = Tone::new(hover, normal, dim);

                // ── 页面设置：悬停开二级面板（不靠点击，鼠标扫过就能看三档） ──
                let setup_weak = content_weak.clone();
                let page_setup = row(
                    "more-page-setup",
                    Some(IconName::Frame),
                    tr(locale, Text::MenuPageSetup).into(),
                    // 二级面板往左开，箭头就指向左。
                    Some(icon(IconName::ChevronLeft, 14., muted(cx)).into_any_element()),
                    false,
                    tone,
                    |_, _, _| {},
                )
                .when(submenu, |this| this.bg(hover))
                .on_hover(move |hovered, _window, cx| {
                    if !*hovered {
                        return;
                    }
                    setup_weak
                        .update(cx, |this, cx| {
                            if !this.more_submenu_open {
                                this.more_submenu_open = true;
                                cx.notify();
                            }
                        })
                        .ok();
                });

                // ── 下半段：悬停任何一个非「页面设置」的条目就收起二级面板 ──
                let lower_weak = content_weak.clone();
                let mut lower = v_flex()
                    .id("more-lower")
                    .on_hover(move |hovered, _window, cx| {
                        if !*hovered {
                            return;
                        }
                        lower_weak
                            .update(cx, |this, cx| {
                                if this.more_submenu_open {
                                    this.more_submenu_open = false;
                                    cx.notify();
                                }
                            })
                            .ok();
                    });

                for (item_mode, id) in [
                    (TranslationMode::Replace, "more-translation"),
                    (TranslationMode::SideBySide, "more-side-by-side"),
                ] {
                    let (name, label) = match item_mode {
                        TranslationMode::Replace => (IconName::Languages, Text::TranslationView),
                        TranslationMode::SideBySide => {
                            (IconName::Columns2, Text::TranslationSideBySideShort)
                        }
                    };
                    let checked = translation_on && mode == item_mode;
                    // 勾选位 + 键帽：两样都靠右，勾选的排前面。
                    let item_key = match item_mode {
                        TranslationMode::Replace => replace_key.clone(),
                        TranslationMode::SideBySide => side_key.clone(),
                    };
                    let mut tail = h_flex()
                        .items_center()
                        .gap(px(6.))
                        .child(check_slot(checked, normal));
                    if let Some(stroke) = item_key {
                        tail = tail.child(Kbd::new(stroke));
                    }
                    let item_weak = content_weak.clone();
                    lower = lower.child(row(
                        id,
                        Some(name),
                        tr(locale, label).into(),
                        Some(tail.into_any_element()),
                        frozen,
                        tone,
                        move |_, _window, cx| {
                            item_weak
                                .update(cx, |this, cx| {
                                    this.more_menu_open = false;
                                    this.more_submenu_open = false;
                                    // 点已勾选的那项 = 关掉译文回到原文（与原来下拉一致）。
                                    if this.translation_on && this.translation_mode == item_mode {
                                        this.translation_on = false;
                                    } else {
                                        this.translation_mode = item_mode;
                                        this.translation_on = true;
                                    }
                                    this.sync_visible_pane(cx);
                                })
                                .ok();
                        },
                    ));
                }

                lower = lower.child(hairline(cx));

                let open_weak = content_weak.clone();
                lower = lower.child(row(
                    "more-open-file",
                    Some(IconName::FolderOpen),
                    tr(locale, Text::OpenFile).into(),
                    key_cap(open_key.clone()),
                    false,
                    tone,
                    move |_, window, cx| {
                        open_weak
                            .update(cx, |this, cx| {
                                this.more_menu_open = false;
                                this.more_submenu_open = false;
                                this.prompt_open_file(window, cx);
                            })
                            .ok();
                    },
                ));

                let save_weak = content_weak.clone();
                lower = lower.child(row(
                    "more-save",
                    Some(IconName::Save),
                    tr(locale, Text::Save).into(),
                    key_cap(save_key.clone()),
                    !dirty,
                    tone,
                    move |_, _window, cx| {
                        save_weak
                            .update(cx, |this, cx| {
                                this.more_menu_open = false;
                                this.more_submenu_open = false;
                                this.save(cx);
                            })
                            .ok();
                    },
                ));

                let save_as_weak = content_weak.clone();
                lower = lower.child(row(
                    "more-save-as",
                    Some(IconName::SavePlus),
                    tr(locale, Text::SaveAs).into(),
                    key_cap(save_as_key.clone()),
                    !can_save_as,
                    tone,
                    move |_, window, cx| {
                        save_as_weak
                            .update(cx, |this, cx| {
                                this.more_menu_open = false;
                                this.more_submenu_open = false;
                                this.prompt_save_as(window, cx);
                            })
                            .ok();
                    },
                ));

                let export_weak = content_weak.clone();
                lower = lower.child(row(
                    "more-export",
                    Some(IconName::Download),
                    tr(locale, Text::ExportTranslation).into(),
                    None,
                    !can_export,
                    tone,
                    move |_, window, cx| {
                        export_weak
                            .update(cx, |this, cx| {
                                this.more_menu_open = false;
                                this.more_submenu_open = false;
                                this.export(window, cx);
                            })
                            .ok();
                    },
                ));

                let export_to_weak = content_weak.clone();
                lower = lower.child(row(
                    "more-export-to",
                    Some(IconName::FileOutput),
                    tr(locale, Text::ExportTo).into(),
                    None,
                    !can_export,
                    tone,
                    move |_, window, cx| {
                        export_to_weak
                            .update(cx, |this, cx| {
                                this.more_menu_open = false;
                                this.more_submenu_open = false;
                                this.prompt_export_to(window, cx);
                            })
                            .ok();
                    },
                ));

                let panel = v_flex()
                    .w(px(MENU_WIDTH))
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .child(page_setup)
                    .child(hairline(cx))
                    .child(lower);

                // 二级面板是**同一个 popover 里的兄弟节点**，不是绝对定位溢出到外面的浮层：
                // popover 一旦发现按下点在自己的边界外就会关闭（`on_mouse_down_out`），
                // 溢出边界的那块面板会被当成「外面」，点它等于关菜单——这是第一版实测踩到的坑。
                // 并排放之后内容宽 392 且右边缘仍锚在触发按钮上，菜单本体不动，二级面板往左长。
                h_flex()
                    .items_start()
                    .when(submenu, |this| {
                        this.child(page_width_panel(
                            width,
                            locale,
                            tone,
                            content_weak.clone(),
                            cx,
                        ))
                    })
                    .child(panel)
                    .into_any_element()
            })
            .into_any_element()
    }
}

/// 键帽：菜单行尾显示快捷键；没有键位（不该发生）时不占位。
fn key_cap(stroke: Option<Keystroke>) -> Option<AnyElement> {
    stroke.map(|stroke| Kbd::new(stroke).into_any_element())
}

/// 二级面板：正文宽度三档，贴着「页面设置」往左展开。
///
/// 三档画成**小预览卡片**（一张纸 + 四条线，纸宽随档位变），不做文字单选行：页宽是"看起来
/// 多宽"的事，用一张缩小的版面示意比读"标准 / 较宽 / 全宽"三个词更快，也让人一眼看出当前选中。
/// 三张卡片与设置页 › 通用用的是同一份 `config.body_width`。
fn page_width_panel(
    current: BodyWidth,
    locale: Locale,
    tone: Tone,
    weak: WeakEntity<App>,
    cx: &mut GpuiApp,
) -> AnyElement {
    let mut cards = h_flex().gap(px(CARD_GAP));

    for (tier, id, label) in [
        (
            BodyWidth::Standard,
            "more-bw-standard",
            Text::BodyWidthStandard,
        ),
        (BodyWidth::Wide, "more-bw-wide", Text::BodyWidthWide),
        (BodyWidth::Full, "more-bw-full", Text::BodyWidthFull),
    ] {
        let item_weak = weak.clone();
        cards = cards.child(width_card(
            tier,
            id,
            tr(locale, label).into(),
            tier == current,
            tone,
            cx,
            move |_, _window, cx| {
                item_weak
                    .update(cx, |this, cx| {
                        this.set_body_width(tier, cx);
                        this.more_menu_open = false;
                        this.more_submenu_open = false;
                    })
                    .ok();
            },
        ));
    }

    div()
        // 与菜单本体并排：自己占一列，右侧留 8 的缝（这段缝也在 popover 的内容区里）。
        .w(px(SUBMENU_WIDTH))
        .mr(px(8.))
        .p(px(8.))
        .rounded(px(10.))
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .shadow_lg()
        // 小标题：面板离开父条目后仍能自述「这三张是什么」。
        .child(
            div()
                .px(px(2.))
                .pb(px(8.))
                .text_size(px(CARD_LABEL))
                .text_color(muted(cx))
                .child(tr(locale, Text::SettingsBodyWidth)),
        )
        .child(cards)
        .into_any_element()
}

/// 页宽卡片：一块「纸」的缩略 + 档位名，整张可点。
///
/// 纸宽 = 基准宽 × 档位系数（0.66 / 0.84 / 1.0），纸上四条线跟着变长——标准档两侧留白最多、
/// 全宽档铺到卡片边缘，正是三档在正文里的差别。选中卡片换成 2px 深边框，**用内边距补齐**
/// （未选 `border_1 + p(1)`、选中 `border_2`，内容盒都是 58×68），切换时文字不跳 1px。
fn width_card(
    tier: BodyWidth,
    id: &'static str,
    label: SharedString,
    selected: bool,
    tone: Tone,
    cx: &GpuiApp,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> Stateful<gpui_kit::gpui::Div> {
    let sheet = sheet_width(tier);
    // 纸上的线：纸越窄线越短，长度还递减，才像一段落而不是四条等长的横杠。
    let line_color = if selected { tone.ink } else { tone.dim };
    let mut paper = v_flex()
        .w(px(sheet))
        .h(px(SHEET_HEIGHT))
        .rounded(px(4.))
        .bg(tone.hover)
        .justify_center()
        .items_center()
        .gap(px(3.));
    for ratio in [1., 1., 0.88, 0.62] {
        paper = paper.child(
            div()
                .w(px((sheet - 8.) * ratio))
                .h(px(2.))
                .rounded(px(1.))
                .bg(line_color),
        );
    }

    div()
        .id(id)
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .rounded(px(CARD_RADIUS))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .bg(cx.theme().background)
        .cursor_pointer()
        .hover(move |this| this.bg(tone.hover))
        .when(selected, |this| {
            this.border_2().border_color(tone.ink.alpha(0.45))
        })
        .when(!selected, |this| {
            this.border_1().border_color(cx.theme().border).p(px(1.))
        })
        .child(paper)
        .child(
            div()
                .text_size(px(CARD_LABEL))
                .text_color(if selected { tone.ink } else { muted(cx) })
                .child(label),
        )
        .on_click(on_click)
}

/// 纸宽：标准档最窄（左右留白最多）、较宽档居中、全宽档铺满预览区。
fn sheet_width(tier: BodyWidth) -> f32 {
    SHEET_WIDTH
        * match tier {
            BodyWidth::Standard => 0.66,
            BodyWidth::Wide => 0.84,
            BodyWidth::Full => 1.,
        }
}

/// 面板里的一行用到的三种色：悬停底、正文、禁用灰。
///
/// 收成一个参数是因为它们总是一起出现——分开传会让 [`row`] 的参数表超过 clippy 的 7 个上限，
/// 也让调用点每行都重复取同一组 token。
#[derive(Clone, Copy)]
pub(crate) struct Tone {
    pub(crate) hover: Hsla,
    pub(crate) ink: Hsla,
    pub(crate) dim: Hsla,
}

impl Tone {
    pub(crate) fn new(hover: Hsla, ink: Hsla, dim: Hsla) -> Self {
        Self { hover, ink, dim }
    }
}

/// 面板里的一行：左图标 + 文字 + 右侧尾位（勾选 / 箭头）；30 高、圆角 7、悬停换底色。
///
/// 禁用（`disabled`）时只换灰、不响应悬停与点击——菜单里不能出现「点了没反应」的行。
pub(crate) fn row(
    id: impl Into<SharedString>,
    name: Option<IconName>,
    label: SharedString,
    trailing: Option<AnyElement>,
    disabled: bool,
    tone: Tone,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> Stateful<gpui_kit::gpui::Div> {
    let id: SharedString = id.into();
    let color = if disabled { tone.dim } else { tone.ink };
    div()
        .id(id)
        .h(px(MENU_ITEM_HEIGHT))
        .px(px(8.))
        .rounded(px(MENU_ITEM_RADIUS))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(MENU_TEXT))
        .text_color(color)
        .when(!disabled, |this| {
            // 可点的行给手指光标（Q-021 后统一：所有可点位置都不是默认箭头）。
            this.cursor_pointer().hover(move |this| this.bg(tone.hover))
        })
        .when_some(name, |this, n| this.child(icon(n, 14., color)))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when_some(trailing, |this, tail| this.child(tail))
        .when(!disabled, |this| this.on_click(on_click))
}

/// 勾选位：**始终占 16 宽**，未勾选时留空，文字左边缘因此不会跳动。
pub(crate) fn check_slot(checked: bool, color: Hsla) -> AnyElement {
    div()
        .w(px(MENU_CHECK_WIDTH))
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |this| {
            this.child(icon(IconName::Check, 14., color))
        })
        .into_any_element()
}

/// 发丝线：左右各留 8，**两头不到边**（Quiet 基准里分组线不贴面板边缘）。
pub(crate) fn hairline(cx: &GpuiApp) -> AnyElement {
    div()
        .flex_none()
        .h(px(1.))
        .mx(px(8.))
        .bg(cx.theme().border)
        .into_any_element()
}

/// 设置页下拉沿用的条目构造：勾选位当尾位，条目恒可点（可用性由调用方在文案与回调里处理）。
///
/// 顶栏面板用的是 [`row`]——它多一个「禁用」维度，菜单里不该出现「点了没反应」的行；
/// 设置页下拉的条目本来就只在有效值上生成，不需要那一维。
pub(crate) fn menu_item(
    id: &str,
    name: Option<IconName>,
    label: SharedString,
    checked: bool,
    hover: Hsla,
    color: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> AnyElement {
    row(
        id.to_owned(),
        name,
        label,
        Some(check_slot(checked, color)),
        false,
        Tone::new(hover, color, color),
        on_click,
    )
    .into_any_element()
}
