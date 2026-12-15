//! 界面文案的多语言支持：Fluent 语法的编译期 catalog。
//!
//! 文案写在 `locales/<语言标签>/<区域>.ftl`，编译期嵌入。`t!("id")` 取当前语言的
//! `&'static str`；`t!("id", name = value)` 带参数时返回 `String`。缺文案回退源语言
//! （`Locale::SOURCE`），再缺则返回 id 本身。
//!
//! 区域文件清单见 [`catalog`]；新增区域时同步 `catalog::FILES`。

mod catalog;
mod locale;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{OnceLock, RwLock};

use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;

#[doc(hidden)]
pub use fluent_bundle::FluentArgs;
pub use locale::{Locale, LocaleChoice};

type Bundle = FluentBundle<FluentResource>;

/// 当前界面语言在 [`Locale::ALL`] 中的下标。
static CURRENT: AtomicU8 = AtomicU8::new(0);

/// 动态 id 的每种语言缓存槽。
type Slots = [Option<&'static str>; Locale::COUNT];

/// 动态 id（`&'static str` 变量）的跨语言缓存：每种语言一个槽，首次查表后固定。
static DYNAMIC: OnceLock<RwLock<HashMap<&'static str, Slots>>> = OnceLock::new();

/// 设置界面语言；之后的查表都使用它。
pub fn set_locale(locale: Locale) {
    CURRENT.store(locale.index() as u8, Ordering::Relaxed);
}

/// 当前界面语言。
pub fn locale() -> Locale {
    Locale::ALL[usize::from(CURRENT.load(Ordering::Relaxed))]
}

/// 缓存一种语言的整个 catalog；首次使用时装载该语言的各区域文件。
///
/// # Panics
///
/// catalog 语法错误或同一语言重复定义消息 id 时 panic（有测试在提交前覆盖）。
fn bundle(locale: Locale) -> &'static Bundle {
    static BUNDLES: [OnceLock<Bundle>; Locale::COUNT] = [const { OnceLock::new() }; Locale::COUNT];
    BUNDLES[locale.index()].get_or_init(|| {
        let mut bundle = Bundle::new_concurrent(vec![locale.langid()]);
        // 关闭参数隔离标记（U+2068/U+2069）：它们会随文案进入复制文本与宽度计算。
        bundle.set_use_isolating(false);
        for (file, source) in catalog::sources(locale) {
            let resource = FluentResource::try_new(source.to_owned())
                .unwrap_or_else(|(_, errors)| panic!("{}/{file}.ftl：{errors:?}", locale.tag()));
            bundle
                .add_resource(resource)
                .unwrap_or_else(|errors| panic!("{}/{file}.ftl：{errors:?}", locale.tag()));
        }
        bundle
    })
}

/// 消息可用的平台变量 `$platform`：`windows` / `macos` / `linux`。
///
/// 用于少数按平台取词的文案（如回收站名称）。非 macOS 的 Unix 也用 `linux`。
pub const PLATFORM: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(windows) {
    "windows"
} else {
    "linux"
};

/// 在 `locale` 中查消息 `id`；先带上参数，缺消息时回退源语言。
fn lookup(locale: Locale, id: &str, args: Option<&FluentArgs>) -> String {
    let mut all = FluentArgs::new();
    all.set("platform", PLATFORM);
    for (name, value) in args.into_iter().flat_map(FluentArgs::iter) {
        all.set(name.to_owned(), value.clone());
    }
    for locale in [locale, Locale::SOURCE] {
        let bundle = bundle(locale);
        if let Some(pattern) = bundle.get_message(id).and_then(|message| message.value()) {
            let mut errors = Vec::new();
            let text = bundle.format_pattern(pattern, Some(&all), &mut errors);
            debug_assert!(errors.is_empty(), "{}：{id}：{errors:?}", locale.tag());
            return text.into_owned();
        }
    }
    id.to_owned()
}

/// 动态 id 的 `&'static str` 查表（`t!` 只接字面量；这里接变量 id）。
///
/// 结果按语言缓存并泄漏一次，之后不再分配。
pub fn tr(id: &'static str) -> &'static str {
    let locale = locale();
    let cache = DYNAMIC.get_or_init(|| RwLock::new(HashMap::new()));
    if let Some(slots) = cache
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id)
        && let Some(text) = slots[locale.index()]
    {
        return text;
    }
    let text: &'static str = lookup(locale, id, None).leak();
    cache
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(id)
        .or_insert([None; Locale::COUNT])[locale.index()] = Some(text);
    text
}

/// 在当前语言中查消息 `id` 并带上 `args`（[`t!`] 带参数形式的实现）。
#[doc(hidden)]
pub fn format(id: &str, args: &FluentArgs) -> String {
    lookup(locale(), id, Some(args))
}

/// 无参数消息的按语言静态槽：首次查表后固定，之后零开销。
#[doc(hidden)]
pub struct Slot([OnceLock<&'static str>; Locale::COUNT]);

impl Slot {
    /// 一个尚未查表的槽。
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Slot([const { OnceLock::new() }; Locale::COUNT])
    }

    /// 消息 `id` 在当前语言中的文本。
    pub fn get(&self, id: &'static str) -> &'static str {
        let locale = locale();
        self.0[locale.index()].get_or_init(|| lookup(locale, id, None).leak())
    }
}

/// 取消息 `id` 的当前语言文案。
///
/// - `t!("id")`：无参数消息，返回 `&'static str`。
/// - `t!("id", name = value, …)`：带参数，返回 `String`；数值参与 Fluent 的复数选择。
#[macro_export]
macro_rules! t {
    ($id:literal) => {{
        static SLOT: $crate::Slot = $crate::Slot::new();
        SLOT.get($id)
    }};
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = $crate::FluentArgs::new();
        $(args.set(stringify!($name), $value);)+
        $crate::format($id, &args)
    }};
}
