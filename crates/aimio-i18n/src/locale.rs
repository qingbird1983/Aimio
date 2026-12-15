//! 支持的界面语言，以及用户在设置里选择的语言选项。

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use unic_langid::LanguageIdentifier;

/// 一种界面语言，对应 `locales/` 下的一个目录。
// TODO: 新增语言时同步 `COUNT`、`ALL`、`tag` 与 `native_name`（三者无编译期联动）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    /// 简体中文。
    #[default]
    ZhCn,
    /// 英文（美国）。
    EnUs,
}

impl Locale {
    /// 支持的语言数量，等于 [`Locale::ALL`] 的长度。
    pub const COUNT: usize = 2;

    /// 全部语言，顺序与设置页列表一致。
    pub const ALL: [Locale; Locale::COUNT] = [Locale::ZhCn, Locale::EnUs];

    /// 源语言：文案以它为主语言，其他语言缺消息时回退到它的文本。
    pub const SOURCE: Locale = Locale::ZhCn;

    /// 系统首选语言不受支持时使用的语言。
    pub const FALLBACK: Locale = Locale::EnUs;

    /// 在 [`Locale::ALL`] 中的下标。
    pub const fn index(self) -> usize {
        self as usize
    }

    /// BCP 47 标签，同时是 `locales/` 下的目录名。
    pub const fn tag(self) -> &'static str {
        match self {
            Locale::ZhCn => "zh-CN",
            Locale::EnUs => "en-US",
        }
    }

    /// 该语言自己的写法（不随界面语言变化）。
    pub const fn native_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "简体中文",
            Locale::EnUs => "English",
        }
    }

    /// 语言标识（Fluent 选择用）。
    pub(crate) fn langid(self) -> LanguageIdentifier {
        self.tag().parse().expect("内置的语言标签合法")
    }

    /// 把 BCP 47 标签 `tag` 映射到已支持的语言。
    ///
    /// 只关心语言本身（`zh-CN`、`zh-Hans`、`zh-Hant`、`en-GB` 都归到对应语言），
    /// 便于跟随系统首选语言。
    pub fn matching(tag: &str) -> Option<Locale> {
        let tag = tag.split('@').next().unwrap_or(tag).replace('_', "-");
        let langid: LanguageIdentifier = tag.parse().ok()?;
        match langid.language.as_str() {
            "zh" => Some(Locale::ZhCn),
            "en" => Some(Locale::EnUs),
            _ => None,
        }
    }

    /// 系统首选语言中第一个受支持的语言；都不支持时返回 [`Locale::FALLBACK`]。
    pub fn system() -> Locale {
        sys_locale::get_locales()
            .find_map(|tag| Locale::matching(&tag))
            .unwrap_or(Locale::FALLBACK)
    }
}

/// 用户在设置里选择的界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LocaleChoice {
    /// 跟随系统首选语言。
    #[default]
    Auto,
    /// 固定使用一种语言。
    Fixed(Locale),
}

impl LocaleChoice {
    /// 全部选项，顺序与设置页列表一致。
    pub const ALL: [LocaleChoice; Locale::COUNT + 1] = [
        LocaleChoice::Auto,
        LocaleChoice::Fixed(Locale::ZhCn),
        LocaleChoice::Fixed(Locale::EnUs),
    ];

    /// 实际生效的语言。
    pub fn resolve(self) -> Locale {
        match self {
            LocaleChoice::Auto => Locale::system(),
            LocaleChoice::Fixed(locale) => locale,
        }
    }

    /// 配置文件的写法：`auto` 或语言标签。
    pub const fn key(self) -> &'static str {
        match self {
            LocaleChoice::Auto => "auto",
            LocaleChoice::Fixed(locale) => locale.tag(),
        }
    }

    /// 从配置文件的 `key` 还原选项；未知值返回 `None`。
    pub fn from_key(key: &str) -> Option<LocaleChoice> {
        if key == "auto" {
            return Some(LocaleChoice::Auto);
        }
        Locale::ALL
            .into_iter()
            .find(|locale| locale.tag() == key)
            .map(LocaleChoice::Fixed)
    }
}

impl Serialize for LocaleChoice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for LocaleChoice {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Ok(LocaleChoice::from_key(&key).unwrap_or_default())
    }
}
