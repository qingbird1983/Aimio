//! 全局快捷键（Q-053）：一张动作表 + 默认键位，配置可覆盖。
//!
//! 三个地方共用这张表：启动时生成 gpui 的 `KeyBinding`、菜单行尾的键帽、
//! 气泡里的键帽。改键位只改 `config.shortcuts`（动作 id → keystroke），
//! 菜单与气泡自动跟着变——不各自硬编码「Ctrl+S」。

use aimio_config::Config;
use aimio_i18n::{Text, fill, tr};
use gpui_kit::actions;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::gpui::{
    Action, AnyElement, App as GpuiApp, Context, InteractiveElement as _, IntoElement, KeyBinding,
    KeyDownEvent, Keystroke, OperatingSystem, Window,
};

use crate::app::App;
use crate::panes::{Layout, TranslationMode};

actions!([
    NewDocument,
    SetLayoutSource,
    SetLayoutSplit,
    SetLayoutPreview,
    ToggleTranslation,
    TranslationReplace,
    TranslationSideBySide,
    SelectionBold,
    SelectionCode,
    SelectionLink,
    TranslateSelection,
]);

/// 设置页的分组。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    App,
    Document,
    View,
    Translation,
}

impl Group {
    pub(crate) fn label(self) -> Text {
        match self {
            Group::App => Text::SettingsShortcutsApp,
            Group::Document => Text::SettingsShortcutsDocument,
            Group::View => Text::SettingsShortcutsView,
            Group::Translation => Text::SettingsShortcutsTranslation,
        }
    }
}

/// 一个可绑定的动作：稳定的 id（写进配置）、界面文案、默认键、构造函数、分组。
pub(crate) struct Def {
    pub(crate) id: &'static str,
    pub(crate) label: Text,
    pub(crate) default: &'static str,
    pub(crate) action: fn() -> Box<dyn Action>,
    pub(crate) group: Group,
}

/// 全部可绑定动作（顺序即设置页的显示顺序）。
pub(crate) const DEFS: &[Def] = &[
    Def {
        id: "save",
        group: Group::Document,
        label: Text::Save,
        default: "ctrl-s",
        action: || Box::new(crate::save::Save),
    },
    Def {
        id: "save_as",
        group: Group::Document,
        label: Text::SaveAs,
        default: "ctrl-shift-s",
        action: || Box::new(crate::file_dialog::SaveAs),
    },
    Def {
        id: "open_file",
        group: Group::Document,
        label: Text::OpenFile,
        default: "ctrl-o",
        action: || Box::new(crate::file_dialog::OpenFile),
    },
    Def {
        id: "new_document",
        group: Group::App,
        label: Text::MenuNewDocument,
        default: "ctrl-shift-n",
        action: || Box::new(NewDocument),
    },
    Def {
        id: "add_folder",
        group: Group::Document,
        label: Text::AddFolder,
        default: "ctrl-shift-o",
        action: || Box::new(crate::sidebar::AddFolder),
    },
    Def {
        id: "selection_bold",
        group: Group::Document,
        label: Text::EditorSelectionBold,
        default: "ctrl-b",
        action: || Box::new(SelectionBold),
    },
    Def {
        id: "selection_code",
        group: Group::Document,
        label: Text::EditorSelectionCode,
        default: "ctrl-`",
        action: || Box::new(SelectionCode),
    },
    Def {
        id: "selection_link",
        group: Group::Document,
        label: Text::EditorSelectionLink,
        default: "ctrl-k",
        action: || Box::new(SelectionLink),
    },
    Def {
        id: "toggle_sidebar",
        group: Group::App,
        label: Text::ToggleSidebar,
        default: "ctrl-]",
        action: || Box::new(crate::sidebar::ToggleSidebar),
    },
    Def {
        id: "settings",
        group: Group::App,
        label: Text::Settings,
        default: "ctrl-,",
        action: || Box::new(crate::settings_view::OpenSettings),
    },
    Def {
        id: "layout_source",
        group: Group::View,
        label: Text::LayoutSource,
        default: "ctrl-1",
        action: || Box::new(SetLayoutSource),
    },
    Def {
        id: "layout_split",
        group: Group::View,
        label: Text::LayoutSplit,
        default: "ctrl-2",
        action: || Box::new(SetLayoutSplit),
    },
    Def {
        id: "layout_preview",
        group: Group::View,
        label: Text::PanePreview,
        default: "ctrl-3",
        action: || Box::new(SetLayoutPreview),
    },
    Def {
        id: "translate",
        group: Group::Translation,
        label: Text::TranslateAll,
        default: "ctrl-t",
        action: || Box::new(ToggleTranslation),
    },
    Def {
        id: "translation_replace",
        group: Group::Translation,
        label: Text::TranslationView,
        default: "ctrl-shift-1",
        action: || Box::new(TranslationReplace),
    },
    Def {
        id: "translation_side_by_side",
        group: Group::Translation,
        label: Text::TranslationSideBySideShort,
        default: "ctrl-shift-2",
        action: || Box::new(TranslationSideBySide),
    },
    Def {
        id: "translate_selection",
        group: Group::Translation,
        label: Text::TranslateSelection,
        default: "ctrl-shift-t",
        action: || Box::new(TranslateSelection),
    },
];

/// 动作当前生效的 keystroke 字符串（配置覆盖合法时优先，否则回退默认）。
pub(crate) fn stroke<'a>(config: &'a Config, id: &str) -> Option<&'a str> {
    let def = DEFS.iter().find(|def| def.id == id)?;
    let custom = config
        .shortcuts
        .get(id)
        .map(String::as_str)
        .filter(|s| Keystroke::parse_with_os(s, host_os()).is_ok());
    Some(custom.unwrap_or(def.default))
}

/// 动作当前生效的键位；配置里写了非法值时退回默认。
pub(crate) fn keystroke(config: &Config, id: &str) -> Option<Keystroke> {
    stroke(config, id).and_then(|s| Keystroke::parse_with_os(s, host_os()).ok())
}

/// `ctrl-shift-s` → `Ctrl+Shift+S`（纯文本气泡用；菜单与菜单气泡用键帽）。
pub(crate) fn label(config: &Config, id: &str) -> Option<String> {
    let stroke = stroke(config, id)?;
    Some(
        stroke
            .split('-')
            .map(|part| match part {
                "ctrl" => "Ctrl".to_owned(),
                "shift" => "Shift".to_owned(),
                "alt" => "Alt".to_owned(),
                "cmd" | "secondary" => "Ctrl".to_owned(),
                other => other.to_uppercase(),
            })
            .collect::<Vec<_>>()
            .join("+"),
    )
}

/// 菜单行尾的键帽。动作没有键位（不该发生）时不占位。
pub(crate) fn cap(config: &Config, id: &str) -> Option<AnyElement> {
    keystroke(config, id).map(|stroke| Kbd::new(stroke).into_any_element())
}

/// 启动时注册的全部绑定（`secondary-` 已按宿主平台解析；非法覆盖回退默认键位）。
pub(crate) fn bindings(config: &Config, cx: &GpuiApp) -> Vec<KeyBinding> {
    DEFS.iter()
        .filter_map(|def| {
            let effective = stroke(config, def.id).unwrap_or(def.default);
            KeyBinding::load(effective, (def.action)(), None, false, None, cx)
                .or_else(|_| KeyBinding::load(def.default, (def.action)(), None, false, None, cx))
                .ok()
        })
        .collect()
}

/// 宿主平台：只用于解析 `secondary-`；表里全用 `ctrl-`，跨平台结果一致。
fn host_os() -> OperatingSystem {
    if cfg!(target_os = "macos") {
        OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    }
}

impl App {
    /// 动作当前生效的键位（菜单 / 气泡显示用）。
    pub(crate) fn shortcut(&self, id: &str) -> Option<Keystroke> {
        keystroke(&self.config, id)
    }

    /// 菜单行尾的键帽。
    pub(crate) fn shortcut_cap(&self, id: &str) -> Option<AnyElement> {
        cap(&self.config, id)
    }

    /// 布局三档（顶栏分段控件 / Ctrl+1-3 共用）。
    pub(crate) fn switch_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        if self.layout == layout {
            return;
        }
        let order = [Layout::Source, Layout::Split, Layout::Preview];
        self.layout_thumb_from = order.iter().position(|it| *it == self.layout).unwrap_or(0);
        self.layout = layout;
        self.sync_visible_pane(cx);
        cx.notify();
    }

    /// 翻译开关（`Ctrl+T` / 菜单）：复用 `toggle_translation` 完整闭环。
    pub(crate) fn switch_translation(&mut self, cx: &mut Context<Self>) {
        self.toggle_translation(cx);
    }

    /// 切到某种译文呈现方式（译文 / 双语）；关着译文时顺便启动窗口翻译，源码布局下忽略。
    pub(crate) fn switch_translation_mode(
        &mut self,
        mode: TranslationMode,
        cx: &mut Context<Self>,
    ) {
        if self.layout == Layout::Source {
            return;
        }
        self.translation_mode = mode;
        if !self.translation_on {
            self.toggle_translation(cx);
        } else {
            self.sync_visible_pane(cx);
            cx.notify();
        }
    }

    /// 在当前目录（宫格 > 文档所在目录 > 第一个工作区）新建空白文档。
    pub(crate) fn new_document_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self
            .gallery_current_dir()
            .or_else(|| {
                self.document_path
                    .as_ref()
                    .and_then(|p| p.parent().map(Into::into))
            })
            .or_else(|| self.workspaces.first().cloned());
        if let Some(dir) = dir {
            self.create_document_menu(dir, window, cx);
        }
    }

    /// 进入录制（设置页点键帽）。
    pub(crate) fn begin_shortcut_capture(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.shortcut_capture = Some(id);
        cx.notify();
    }

    /// 恢复默认：删掉配置覆盖并重绑；录制中按 Backspace 也走这里。
    pub(crate) fn reset_shortcut(&mut self, id: &str, cx: &mut Context<Self>) {
        self.config.shortcuts.remove(id);
        self.shortcut_capture = None;
        rebind(&self.config, cx);
        self.save_config(cx);
        cx.notify();
    }

    /// 根节点的 key down：录制态把按下的组合变成新键位。
    ///
    /// 录制期间动作 handler 全部空转（见 [`guarded`]），所以按 Ctrl+S 不会先保存。
    pub(crate) fn on_shortcut_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.shortcut_capture else {
            return;
        };
        let pressed = &event.keystroke;
        let key = pressed.key.to_ascii_lowercase();
        // 单按 Esc 取消；Backspace / Delete 恢复默认（与参考产品一致）。
        if key == "escape" && !pressed.modifiers.modified() {
            self.shortcut_capture = None;
            cx.notify();
            return;
        }
        if (key == "backspace" || key == "delete") && !pressed.modifiers.modified() {
            self.reset_shortcut(id, cx);
            return;
        }
        // 纯修饰键继续等下一个键。
        if key.is_empty()
            || matches!(
                key.as_str(),
                "shift" | "control" | "alt" | "fn" | "cmd" | "platform" | "meta"
            )
        {
            return;
        }
        // 全局快捷键必须带 Ctrl / Alt / Cmd，避免把单个字母变成全局热键。
        if !(pressed.modifiers.control || pressed.modifiers.alt || pressed.modifiers.platform) {
            self.message = Some(tr(self.locale, Text::ShortcutNeedsModifier).into());
            cx.notify();
            return;
        }
        // Shift 会把 key 变成上档符号（Shift+9 → "("），存下来就成 `ctrl-(`。
        // 这里还原成基准键并补上 Shift，保存为 `ctrl-shift-9`，显示与匹配都正常。
        let mut normalized = pressed.clone();
        let base = base_key(&pressed.key);
        if base != pressed.key {
            normalized.key = base;
            normalized.modifiers.shift = true;
        }
        let new = normalized.unparse(host_os());
        if let Some(other) = DEFS.iter().find(|def| {
            def.id != id
                && stroke(&self.config, def.id)
                    .is_some_and(|current| current.eq_ignore_ascii_case(&new))
        }) {
            self.message = Some(fill(
                tr(self.locale, Text::ShortcutConflict),
                &[("action", tr(self.locale, other.label))],
            ));
            cx.notify();
            return;
        }
        self.config.shortcuts.insert(id.to_owned(), new);
        self.shortcut_capture = None;
        rebind(&self.config, cx);
        self.save_config(cx);
        cx.notify();
    }
}

/// Shift + 基准键在事件里是上档字符；存配置前还原成主键。
fn base_key(key: &str) -> String {
    let base = match key {
        "!" => "1",
        "@" => "2",
        "#" => "3",
        "$" => "4",
        "%" => "5",
        "^" => "6",
        "&" => "7",
        "*" => "8",
        "(" => "9",
        ")" => "0",
        "_" => "-",
        "+" => "=",
        "{" => "[",
        "}" => "]",
        "|" => "\\",
        ":" => ";",
        "\"" => "'",
        "<" => ",",
        ">" => ".",
        "?" => "/",
        "~" => "`",
        other => other,
    };
    base.to_lowercase()
}

/// 重新注册全部快捷键：先摘掉我们的旧绑定，再加新的。
///
/// gpui 的 keymap 只能追加，没有按 action 删除的接口；直接 `clear()` 会连组件库的
/// 输入框绑定一起清掉，所以取出现有绑定、过滤掉本表动作，再整体写回。
pub(crate) fn rebind(config: &Config, cx: &mut GpuiApp) {
    let ours: Vec<&'static str> = DEFS.iter().map(|def| (def.action)().name()).collect();
    let keymap = cx.key_bindings();
    let kept: Vec<KeyBinding> = keymap
        .borrow()
        .bindings()
        .filter(|binding| !ours.contains(&binding.action().name()))
        .cloned()
        .collect();
    keymap.borrow_mut().clear();
    cx.bind_keys(kept);
    cx.bind_keys(bindings(config, cx));
}

/// 根节点上的动作注册：录制快捷键时空转，避免触发原动作。
fn guarded<A: Action>(
    root: gpui_kit::gpui::Div,
    cx: &mut Context<App>,
    handler: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> gpui_kit::gpui::Div {
    root.on_action(cx.listener(move |this, _: &A, window, cx| {
        if this.shortcut_capture.is_some() {
            return;
        }
        handler(this, window, cx);
    }))
}

/// 全部动作在根节点上的注册（原在 `app.rs`，为守住 600 行上限挪出来）。
pub(crate) fn attach_actions(
    root: gpui_kit::gpui::Div,
    cx: &mut Context<App>,
) -> gpui_kit::gpui::Div {
    let root = guarded::<crate::save::Save>(root, cx, |this, _, cx| {
        this.save(cx);
    });
    let root = guarded::<crate::file_dialog::SaveAs>(root, cx, |this, window, cx| {
        this.prompt_save_as(window, cx)
    });
    let root = guarded::<crate::file_dialog::OpenFile>(root, cx, |this, window, cx| {
        this.prompt_open_file(window, cx)
    });
    let root = guarded::<crate::file_dialog::ExportTo>(root, cx, |this, window, cx| {
        this.prompt_export_to(window, cx)
    });
    let root = guarded::<crate::sidebar::AddFolder>(root, cx, |this, window, cx| {
        this.add_workspace(window, cx)
    });
    let root = guarded::<crate::sidebar::ToggleSidebar>(root, cx, |this, window, cx| {
        this.toggle_sidebar(window, cx)
    });
    let root = guarded::<crate::settings_view::OpenSettings>(root, cx, |this, _, cx| {
        this.main_view = crate::panes::MainView::Settings;
        cx.notify();
    });
    let root = guarded::<SetLayoutSource>(root, cx, |this, _, cx| {
        this.switch_layout(Layout::Source, cx)
    });
    let root = guarded::<SetLayoutSplit>(root, cx, |this, _, cx| {
        this.switch_layout(Layout::Split, cx)
    });
    let root = guarded::<SetLayoutPreview>(root, cx, |this, _, cx| {
        this.switch_layout(Layout::Preview, cx)
    });
    let root = guarded::<ToggleTranslation>(root, cx, |this, _, cx| this.switch_translation(cx));
    let root = guarded::<TranslationReplace>(root, cx, |this, _, cx| {
        this.switch_translation_mode(TranslationMode::Replace, cx)
    });
    let root = guarded::<TranslationSideBySide>(root, cx, |this, _, cx| {
        this.switch_translation_mode(TranslationMode::SideBySide, cx)
    });
    let root = guarded::<SelectionBold>(root, cx, |this, window, cx| {
        this.toggle_selection_wrap("**", window, cx)
    });
    let root = guarded::<SelectionCode>(root, cx, |this, window, cx| {
        this.toggle_selection_wrap("`", window, cx)
    });
    let root = guarded::<SelectionLink>(root, cx, |this, window, cx| {
        this.insert_selection_link(window, cx)
    });
    let root = guarded::<TranslateSelection>(root, cx, |this, window, cx| {
        this.translate_selection(window, cx)
    });
    guarded::<NewDocument>(root, cx, |this, window, cx| {
        this.new_document_here(window, cx)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_stroke_parses() {
        for def in DEFS {
            assert!(
                Keystroke::parse_with_os(def.default, OperatingSystem::Windows).is_ok(),
                "{} 的默认键 `{}` 不是合法 keystroke",
                def.id,
                def.default
            );
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = DEFS.iter().map(|def| def.id).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(total, ids.len(), "动作 id 必须唯一（配置按 id 覆盖）");
    }

    #[test]
    fn shift_symbols_map_back_to_base_keys() {
        assert_eq!(base_key("("), "9");
        assert_eq!(base_key("S"), "s");
        assert_eq!(base_key("k"), "k");
    }

    #[test]
    fn config_override_wins() {
        let mut config = Config::default();
        config
            .shortcuts
            .insert("save".to_owned(), "ctrl-alt-s".to_owned());
        assert_eq!(stroke(&config, "save"), Some("ctrl-alt-s"));
        assert_eq!(stroke(&config, "open_file"), Some("ctrl-o"));
        assert_eq!(label(&config, "save").as_deref(), Some("Ctrl+Alt+S"));
    }

    #[test]
    fn invalid_config_shortcut_falls_back_to_default() {
        let mut config = Config::default();
        config
            .shortcuts
            .insert("save".to_owned(), "ctrl-not-a-real-key---".to_owned());
        assert_eq!(stroke(&config, "save"), Some("ctrl-s"));
        assert_eq!(label(&config, "save").as_deref(), Some("Ctrl+S"));
    }
}
