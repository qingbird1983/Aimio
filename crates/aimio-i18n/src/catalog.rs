//! 编译期嵌入的 catalog。
//!
//! 每种语言由若干 `.ftl` 文件组成，文件按区域划分；文件清单见 [`FILES`]。
//! 新增区域时在 `FILES` 里加名字，并给每种语言补上同名文件。

use crate::Locale;

/// 列出各区域文件；每种语言在 `locales/<tag>/` 下都有同名文件。
macro_rules! catalog {
    ($($file:literal),+ $(,)?) => {
        /// 区域文件清单（不含扩展名）。
        pub(crate) const FILES: &[&str] = &[$($file),+];
        /// 简体中文的各文件内容，顺序与 [`FILES`] 一致。
        const ZH_CN: &[&str] = &[$(include_str!(concat!("../locales/zh-CN/", $file, ".ftl"))),+];
        /// 英文的各文件内容，顺序与 [`FILES`] 一致。
        const EN_US: &[&str] = &[$(include_str!(concat!("../locales/en-US/", $file, ".ftl"))),+];
    };
}

catalog![
    "common",
    "menu",
    "workspace",
    "editor",
    "preview",
    "settings",
    "commands",
    "errors"
];

/// 某种语言的全部文件：`(文件名, 内容)`。
pub(crate) fn sources(locale: Locale) -> impl Iterator<Item = (&'static str, &'static str)> {
    let sources = match locale {
        Locale::ZhCn => ZH_CN,
        Locale::EnUs => EN_US,
    };
    FILES.iter().copied().zip(sources.iter().copied())
}
