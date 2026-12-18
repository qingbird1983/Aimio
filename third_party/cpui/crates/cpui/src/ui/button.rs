//! Buttons.

use std::fmt::Display;
use std::ops::Range;

use super::{Element, IconSource, Kind, Response, Size, Ui, Widget};
use crate::action::{Action, ActionKey};
use crate::element::Content;
use crate::input::{KeySet, Shortcut};
use crate::style::{Sizing, Style};

/// The look of a button.
///
/// # Examples
///
/// ```
/// # use cpui::ButtonVariant;
/// # let destructive = true;
/// # cpui::doctest::show(move |ui| {
/// let variant = if destructive {
///     ButtonVariant::Danger
/// } else {
///     ButtonVariant::Primary
/// };
/// ui.button("Apply").variant(variant);
/// # });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// The main action: accent background.
    Primary,
    /// An ordinary action: [`Theme::secondary`](crate::Theme::secondary) background.
    #[default]
    Secondary,
    /// A transparent button with a border.
    Outline,
    /// No background until hovered.
    Ghost,
    /// A destructive action: red background.
    Danger,
    /// Accent text without a background.
    Link,
}

/// A button made by [`Ui::button`], set up through [`Element`].
///
/// # Examples
///
/// ```
/// # use cpui::IconName;
/// # cpui::doctest::show(move |ui| {
/// ui.button("Save").primary().w_fill();
/// ui.button("Cancel").outline().small();
/// ui.button("Delete").icon(IconName::Trash).danger().disabled(true);
/// # });
/// ```
#[derive(Debug, Clone)]
pub struct Button {
    text: Range<u32>,
    width: Sizing,
    variant: ButtonVariant,
    size: Size,
    icon: Option<IconSource>,
    icon_end: Option<IconSource>,
    icon_only: bool,
    loading: bool,
    focusable_when_disabled: bool,
    /// The action triggered on click and its first key.
    action: Option<(ActionKey, Option<Shortcut>)>,
    /// Local aimio-md patch: explicit pill overrides (text ink, rest/hover/pressed fills,
    /// corner radius, horizontal padding, font size) for code card pills.
    fg: Option<cpui_render::Color>,
    fill: Option<(cpui_render::Color, cpui_render::Color, cpui_render::Color)>,
    radius: Option<f32>,
    px: Option<f32>,
    height: Option<f32>,
    font_size: Option<f32>,
}

impl<'a> Ui<'a> {
    /// A button showing `text`. It is neutral unless a variant such as
    /// [`primary`](Element::primary) is set.
    ///
    /// # Examples
    ///
    /// ```
    /// # let mut count = 0;
    /// # cpui::doctest::show(move |ui| {
    /// if ui.button("Add one").clicked() {
    ///     count += 1;
    /// }
    /// ui.text(format_args!("Clicked {count} times"));
    /// # });
    /// ```
    pub fn button(&mut self, text: impl Display) -> Element<'_, 'a, Button> {
        let text = self.push_text(text);
        self.button_from(text)
    }

    pub(crate) fn button_from(&mut self, text: Range<u32>) -> Element<'_, 'a, Button> {
        let button = Button {
            text,
            width: Sizing::Fit,
            variant: ButtonVariant::default(),
            size: Size::Medium,
            icon: None,
            icon_end: None,
            icon_only: false,
            loading: false,
            focusable_when_disabled: false,
            action: None,
            fg: None,
            fill: None,
            radius: None,
            px: None,
            height: None,
            font_size: None,
        };
        Element::new(self, button)
    }
}

impl Element<'_, '_, Button> {
    /// The look.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::ButtonVariant;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Cancel").variant(ButtonVariant::Ghost);
    /// # });
    /// ```
    pub fn variant(self, variant: ButtonVariant) -> Self {
        self.with(|b| b.variant = variant)
    }

    /// The main action: accent background.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Save").primary();
    /// # });
    /// ```
    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    /// A transparent button with a border.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Export").outline();
    /// # });
    /// ```
    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    /// No background until hovered.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("More").ghost();
    /// # });
    /// ```
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    /// A destructive action.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Delete account").danger();
    /// # });
    /// ```
    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    /// Accent text without a background.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.row().children(|ui| {
    ///     ui.text("No account yet?");
    ///     ui.button("Sign up").link();
    /// });
    /// # });
    /// ```
    pub fn link(self) -> Self {
        self.variant(ButtonVariant::Link)
    }

    /// The small size.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Edit").outline().small();
    /// # });
    /// ```
    pub fn small(self) -> Self {
        self.with(|b| b.size = Size::Small)
    }

    /// The large size.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Get started").primary().large();
    /// # });
    /// ```
    pub fn large(self) -> Self {
        self.with(|b| b.size = Size::Large)
    }

    /// The size of the widget this button belongs to.
    pub(crate) fn control_size(self, size: Size) -> Self {
        self.with(|b| b.size = size)
    }

    /// The width; a plain length is a fixed width.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("OK").w(120);
    /// # });
    /// ```
    pub fn w(self, width: impl Into<Sizing>) -> Self {
        let width = width.into();
        self.with(|b| b.width = width)
    }

    /// Takes the remaining width.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.column().w(240).children(|ui| {
    ///     ui.button("Sign in").primary().w_fill();
    /// });
    /// # });
    /// ```
    pub fn w_fill(self) -> Self {
        self.w(Sizing::FILL)
    }

    /// Shows the icon `icon` before the text.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("New").icon(IconName::Plus).primary();
    /// ui.button("Delete").icon(IconName::Trash).danger();
    /// # });
    /// ```
    pub fn icon(self, icon: impl Into<IconSource>) -> Self {
        self.with(|b| b.icon = Some(icon.into()))
    }

    /// Shows the icon `icon` after the text.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Next").icon_end(IconName::ChevronRight);
    /// # });
    /// ```
    pub fn icon_end(self, icon: impl Into<IconSource>) -> Self {
        self.with(|b| b.icon_end = Some(icon.into()))
    }

    /// Shows only the icon; the text stays the accessible name. Without an icon the text shows.
    ///
    /// Add a [`tooltip`](Element::tooltip): debug builds check for one.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Refresh").icon(IconName::Refresh).ghost().icon_only().tooltip("Refresh");
    /// # });
    /// ```
    pub fn icon_only(self) -> Self {
        self.with(|b| b.icon_only = true)
    }

    /// Local aimio-md patch: the text and icon color.
    pub fn text_color(self, color: cpui_render::Color) -> Self {
        self.with(|b| b.fg = Some(color))
    }

    /// Local aimio-md patch: the rest, hover and pressed background fills.
    pub fn fills(
        self,
        rest: cpui_render::Color,
        hover: cpui_render::Color,
        pressed: cpui_render::Color,
    ) -> Self {
        self.with(|b| b.fill = Some((rest, hover, pressed)))
    }

    /// Local aimio-md patch: overrides the corner radius.
    pub fn corner_radius(self, radius: f32) -> Self {
        self.with(|b| b.radius = Some(radius))
    }

    /// Local aimio-md patch: overrides the horizontal padding.
    pub fn pad_x(self, padding: f32) -> Self {
        self.with(|b| b.px = Some(padding))
    }

    /// Local aimio-md patch: overrides the control height.
    pub fn control_height(self, height: f32) -> Self {
        self.with(|b| b.height = Some(height))
    }

    /// Local aimio-md patch: overrides the font (and icon) size.
    pub fn font_size(self, size: f32) -> Self {
        self.with(|b| b.font_size = Some(size))
    }

    /// While `loading`, shows a spinner in place of the icon and ignores clicks.
    ///
    /// # Examples
    ///
    /// ```
    /// # let saving = true;
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Save").primary().loading(saving);
    /// # });
    /// ```
    pub fn loading(self, loading: bool) -> Self {
        self.with(|b| b.loading = loading).disabled(loading)
    }

    /// Keeps this button focusable while disabled, without allowing activation. Use this when
    /// the user needs to find an unavailable action and read its explanation. A tooltip still
    /// shows on keyboard focus, and [`tab_stop(false)`](Element::tab_stop) still skips it.
    /// A disabled enclosing container still prevents focus.
    ///
    /// # Examples
    ///
    /// ```
    /// # cpui::doctest::show(move |ui| {
    /// ui.button("Stop reading")
    ///     .disabled(true)
    ///     .focusable_when_disabled(true)
    ///     .tooltip("Nothing is playing");
    /// # });
    /// ```
    pub fn focusable_when_disabled(self, on: bool) -> Self {
        self.with(|button| button.focusable_when_disabled = on)
    }

    /// Triggers `action` on click; handle it in [`Ui::action`], together with the action's keys.
    /// The button is disabled while the action is ([`Ui::set_action_enabled`]).
    ///
    /// The tooltip shows the action's first key, using the button's text if it has none. A later
    /// [`tooltip`](Element::tooltip) replaces both.
    ///
    /// # Examples
    ///
    /// ```
    /// # use cpui::IconName;
    /// cpui::actions! {
    ///     enum Command {
    ///         Rescan = "rescan",
    ///     }
    /// }
    ///
    /// # cpui::doctest::show(move |ui| {
    /// if ui.action(Command::Rescan) {
    ///     // Scan again.
    /// }
    /// ui.button("Rescan").icon(IconName::Refresh).action(Command::Rescan);
    /// # });
    /// ```
    pub fn action<A: Action>(mut self, action: A) -> Self {
        let action = ActionKey::of(action);
        let key = self.ui.ctx.keymap().first_key(action);
        let enabled = self.ui.ctx.action_enabled(action);
        if key.is_some() && self.tooltip.is_none() {
            self.tooltip = Some(self.spec().text.clone());
        }
        self.tooltip_key = key;
        self.with(|b| b.action = Some((action, key))).disabled(!enabled)
    }
}

impl Widget for Button {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let id = ui.next_id(Kind::Button);
        let disabled = ui.disabled;
        let focus_only = disabled && !ui.disabled_by_parent && self.focusable_when_disabled;
        let mut response = ui.respond_with_focus(id, !disabled || focus_only);
        let (focused, ring) = if focus_only {
            ui.focus_state(id, KeySet::ACTIVATE)
        } else {
            ui.take_focus(id, KeySet::ACTIVATE)
        };
        if !disabled && ui.activated(focused) {
            response.activate();
        }
        if response.clicked
            && let Some((action, _)) = self.action
        {
            ui.ctx.trigger(action);
        }
        let t = ui.ctx.theme;
        let hover = ui.ctx.animate(id, 0, if response.hovered { 1.0 } else { 0.0 });
        let clear = t.muted.alpha(0.0);
        // (background, hover, pressed, text, border).
        let (bg, over, down, text, border) = match self.variant {
            ButtonVariant::Primary => (
                t.accent,
                t.accent_hover,
                t.accent_active,
                t.accent_foreground,
                None,
            ),
            ButtonVariant::Danger => (
                t.danger,
                t.danger_hover,
                t.danger_active,
                t.danger_foreground,
                None,
            ),
            ButtonVariant::Secondary => (
                t.secondary,
                t.secondary.mix(t.secondary_foreground, 0.05),
                t.secondary.mix(t.secondary_foreground, 0.1),
                // Local aimio-md patch: button labels read as body ink.
                t.foreground,
                None,
            ),
            ButtonVariant::Outline => (
                t.surface,
                t.muted,
                t.muted.mix(t.foreground, 0.06),
                t.foreground,
                Some(t.border_strong),
            ),
            ButtonVariant::Ghost => (
                clear,
                t.foreground.alpha(0.06),
                t.foreground.alpha(0.10),
                t.foreground,
                None,
            ),
            ButtonVariant::Link => (
                clear,
                clear,
                clear,
                t.accent.mix(t.accent_hover, hover),
                None,
            ),
        };
        let (bg, over, down) = self.fill.unwrap_or((bg, over, down));
        let text = self.fg.unwrap_or(text);
        let background = if response.pressed {
            down
        } else {
            bg.mix(over, hover)
        };
        let (height, px, size) = (
            self.size.height(&t),
            self.size.padding(&t),
            self.size.font(&t),
        );
        let height = self.height.unwrap_or(height);
        let px = self.px.unwrap_or(if self.variant == ButtonVariant::Link {
            2.0
        } else {
            px
        });
        let size = self.font_size.unwrap_or(size);
        let mut style = Style::row()
            .w(self.width)
            .h(height)
            .px(px)
            .rounded(self.radius.unwrap_or(t.radius))
            .bg(background)
            .center();
        if let Some(border) = border {
            style = style.border(1, border);
        }
        style = style.dimmed(&t, disabled && !self.loading);
        style = style.focus_ring(&t, ring);
        let icon_size = size + 2.0;
        // 普通按钮的文字默认浅灰,悬停/按下加深到前景;主按钮与链接保持自身前景。
        let text = if self.fg.is_some() {
            text
        } else {
            match self.variant {
                ButtonVariant::Primary | ButtonVariant::Danger | ButtonVariant::Link => text,
                _ => text.mix(t.foreground, hover),
            }
        };
        let icon = if self.loading { None } else { self.icon };
        let has_icon = self.loading || icon.is_some();
        let icon_only = self.icon_only && has_icon;
        debug_assert!(
            !icon_only || ui.tooltip_pending,
            "an icon-only button needs a tooltip"
        );
        if icon_only {
            style = style.w(height).p(0);
        } else if has_icon || self.icon_end.is_some() {
            style = style.gap(t.spacing * 0.75);
        }
        let node = ui.open(style, Content::Box);
        ui.interactive(id, node);
        if focus_only {
            ui.widget(id, node, true);
            ui.ctx.focusables.push((id, node));
        }
        // Local aimio-md patch: icon-only buttons keep the icon shallow until hovered, while
        // labelled buttons keep the icon in the label's color.
        let icon_color = if icon_only
            && !matches!(self.variant, ButtonVariant::Primary | ButtonVariant::Danger)
        {
            t.muted_foreground.mix(t.foreground, hover)
        } else {
            text
        };
        if self.loading {
            ui.spinner_leaf(icon_size, icon_color);
        } else if let Some(icon) = icon {
            ui.icon_slot(&icon, icon_size, icon_color);
        }
        if !icon_only {
            ui.text_leaf_range(self.text.clone(), size, text, false);
            if let Some(icon) = self.icon_end {
                ui.icon_slot(&icon, icon_size, text);
            }
        }
        ui.ctx.tree.close();
        let access = ui.describe(id, node, accesskit::Role::Button);
        (access.label, access.disabled) = (self.text, disabled);
        access.focus_only = focus_only;
        access.shortcut = self.action.and_then(|(_, key)| key);
        response
    }
}
