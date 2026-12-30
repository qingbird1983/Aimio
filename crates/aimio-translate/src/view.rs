//! 对照视图与导出：按视图模式把"原文 + 译文"渲染成一份 Markdown。

use std::path::{Component, Path, PathBuf};

use crate::cache::TranslationCache;
use crate::key::content_key;
use crate::unit::{TranslationUnit, UnitKind};

/// 视图模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// 逐段对照：原文后紧跟译文（引用块），未译段落给出「翻译此段」入口。
    Both,
    /// 仅译文：未译段落保留原文——导出 `<文档>.zh.md` 用这个。
    TranslationOnly,
    /// 仅原文。
    SourceOnly,
}

/// 「翻译此段」链接前缀；界面拦截以该前缀开头的链接点击。
pub const TRANSLATE_LINK_PREFIX: &str = "aimio://translate/";

/// 未译提示的占位 token：逻辑层不产出界面文案，UI 渲染前替换为当前语言文案。
pub const UNTRANSLATED_TOKEN: &str = "aimio://i18n/untranslated";

/// 「翻译此段」链接文字的占位 token（链接地址仍是 [`TRANSLATE_LINK_PREFIX`]）。
pub const TRANSLATE_THIS_TOKEN: &str = "aimio://i18n/translate-this";

/// 按视图模式渲染：单元之间的原文间隙（空行等）原样保留，原样保留块（代码等）不动。
pub fn render_view(
    source: &str,
    units: &[TranslationUnit],
    cache: &TranslationCache,
    mode: ViewMode,
) -> String {
    if mode == ViewMode::SourceOnly {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for unit in units {
        let range = unit.range();
        if range.start > cursor {
            out.push_str(&source[cursor..range.start]);
        }
        cursor = range.end;

        if !unit.is_translatable() {
            out.push_str(unit.source());
            continue;
        }
        push_rendered_unit(&mut out, unit, cache.get(unit.key()), mode);
    }
    if cursor < source.len() {
        out.push_str(&source[cursor..]);
    }
    out
}

/// 把单元按视图模式写进 `out`。
fn push_rendered_unit(
    out: &mut String,
    unit: &TranslationUnit,
    translation: Option<&str>,
    mode: ViewMode,
) {
    // 表格译文形状必须与原表一致（与投影同口径，审计 45·18）：形状不符的坏表
    // 不能写进 `.zh.md`，回退原表（TranslationOnly）或未译占位（Both）。
    let translation = translation.filter(|text| {
        unit.kind() != UnitKind::Table
            || crate::projection::table_translation_matches(unit.source(), text)
    });
    match (mode, translation) {
        (ViewMode::TranslationOnly, Some(translation)) => out.push_str(translation),
        (ViewMode::TranslationOnly, None) => out.push_str(unit.source()),
        (_, Some(translation)) => {
            out.push_str(unit.source());
            out.push_str("\n\n");
            // 表格译文不套引用块：`> |` 会把表头 / 分隔行拆成引用里的文本，
            // 整张表退化成段落（Q-030）。原文表 + 译文表并排即可，结构都合法。
            if unit.kind() == UnitKind::Table {
                out.push_str(translation);
            } else {
                push_quote(out, translation);
            }
        }
        (_, None) => {
            out.push_str(unit.source());
            out.push_str("\n\n> ");
            out.push_str(UNTRANSLATED_TOKEN);
            out.push_str(" · [");
            out.push_str(TRANSLATE_THIS_TOKEN);
            out.push_str("](");
            out.push_str(TRANSLATE_LINK_PREFIX);
            out.push_str(unit.key());
            out.push(')');
        }
    }
}

/// 导出译文文档：仅译文，原样保留块与未译段落保留原文。
pub fn export_translation(
    source: &str,
    units: &[TranslationUnit],
    cache: &TranslationCache,
) -> String {
    render_view(source, units, cache, ViewMode::TranslationOnly)
}

/// 译文导出路径：`doc.md` → `doc.zh.md`。
pub fn export_path(document: &Path) -> PathBuf {
    let mut name = document
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    name.push(".zh.md");
    document.with_file_name(name)
}

/// 译文缓存根下子目录名（`cache/translation/`）。
pub const TRANSLATION_DIR: &str = "translation";
/// 不属于任何工作区的文档缓存桶（`cache/translation/_loose/`）。
pub const LOOSE_BUCKET: &str = "_loose";
/// 免费源译文域（`.../free/<hash>.json`）。
pub const DOMAIN_FREE: &str = "free";
/// 大模型译文域（`.../model/<hash>.json`）。
pub const DOMAIN_MODEL: &str = "model";

/// 路径写法折叠（保留原大小写）：剥 `\\?\`（`\\?\UNC\` 还原 `\\` UNC 形式——
/// canonicalize 会把 UNC 写成 `\\?\UNC\server\share`，只剥 `\\?\` 会得到 `UNC\...`），
/// Windows 下 `/`→`\`，按组件折叠 `.`/`..` 并去尾分隔符。
pub fn folded_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned(),
    };
    let unified = if cfg!(windows) {
        std::borrow::Cow::Owned(text.replace('/', "\\"))
    } else {
        std::borrow::Cow::Borrowed(text.as_str())
    };
    let source = Path::new(unified.as_ref());
    let relative = !source.is_absolute();
    let mut folded = PathBuf::new();
    for component in source.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(folded.components().next_back(), Some(Component::Normal(_))) {
                    folded.pop();
                } else if relative {
                    folded.push("..");
                }
            }
            other => folded.push(other.as_os_str()),
        }
    }
    folded
}

/// 路径归一化文本（比较 / 哈希共用口径，全仓收敛到这一处）：
/// 统一分隔符、折叠 `.`/`..`、去尾分隔符、剥 `\\?\` 并还原 UNC；Windows 下再做
/// Unicode 大小写折叠（与 `cache_path` 同口径，ASCII 折叠会漏掉非 ASCII 字母的
/// 大小写差异），非 Windows 保留大小写（审计 35·15③ + 审计 36·8）。
pub fn normalized_path_text(path: &Path) -> String {
    let text = folded_path(path).to_string_lossy().into_owned();
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    }
}

/// 写法归一比较：走共享归一口径；非 Windows 下补 ASCII 折叠保持既有跨平台语义。
///
/// ASCII 折叠在大小写敏感的文件系统上会把仅大小写不同的两个路径判为同一
/// （export 多拒一次）——方向安全（不会把不同文件当同一文件误写），产品仅发
/// Windows（FS 大小写不敏感），不收敛；留档（审计 39 未编号项）。
pub fn same_spelling(a: &Path, b: &Path) -> bool {
    let (a, b) = (normalized_path_text(a), normalized_path_text(b));
    a == b || a.eq_ignore_ascii_case(&b)
}

/// 路径同一性（归一 + `canonicalize` 兜底）：解析 symlink / subst 等文件系统层差异；
/// 两侧都不存在时 `canonicalize` 不参与判定（`None == None` 不算同一路径，审计 36·19）。
/// 与无 IO 的 `aimio_workspace::same_path` 区分。
pub fn same_path_resolved(a: &Path, b: &Path) -> bool {
    a == b
        || same_spelling(a, b)
        || matches!(
            (a.canonicalize(), b.canonicalize()),
            (Ok(x), Ok(y)) if x == y
        )
}

/// 路径的稳定哈希键（16 hex；归一口径见 [`normalized_path_text`]）。
fn path_hash(path: &Path) -> String {
    content_key(&normalized_path_text(path))[..16].to_owned()
}

/// 工作区缓存桶名：归一化工作区根路径的哈希，`ws-<16 hex>`（与文档哈希同口径，
/// Windows 下 Unicode 大小写折叠；去 `\\?\` 前缀）。
pub fn workspace_cache_bucket(root: &Path) -> String {
    format!("ws-{}", path_hash(root))
}

/// 目录节点缓存文件名键：归一化目录路径哈希，`d-<16 hex>`（分目录树形缓存用）。
pub fn directory_cache_bucket(dir: &Path) -> String {
    format!("d-{}", path_hash(dir))
}

/// 译文缓存路径：`cache/translation/<桶>/<域>/<文档路径哈希>.json`。
///
/// 桶 = 工作区哈希 `ws-<hash>` 或 `_loose`；域 = 免费源 `free` 或大模型 `model`
/// （两类译文质量不同，物理分域，互不读取/回退/覆盖，未来迁移也不跨域）。
/// 文件名取文档绝对路径的 SHA-256 前 16 位，避免同名文档互相覆盖。
///
/// 文件名归一与桶同口径（[`normalized_path_text`]）：同一文档从不同入口
/// （命令行 / recent 列表 / 文件对话框 / canonicalize）拿到的路径大小写与前缀
/// 写法可能不同，哈希前先归一，缓存不再按写法分裂成多份。
pub fn cache_path(cache_dir: &Path, bucket: &str, domain: &str, document: &Path) -> PathBuf {
    let key = content_key(&normalized_path_text(document));
    cache_dir
        .join(TRANSLATION_DIR)
        .join(bucket)
        .join(domain)
        .join(format!("{}.json", &key[..16]))
}

/// 旧版缓存位置（文档同目录的 `doc.zh.cache.json`），只用于兼容读取。
pub fn legacy_cache_path(document: &Path) -> PathBuf {
    let mut name = document
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    name.push(".zh.cache.json");
    document.with_file_name(name)
}

/// 读一个缓存文件；加载失败（损坏 JSON / 版本不符）时把坏文件改名留档为
/// `<原名>.json.bad`（与 config 侧的 `config.json.bad` 惯例一致）再返回空缓存——
/// 损坏可诊断，且不会被下次保存静默覆盖。留档失败（如权限）也返回空缓存，不阻断翻译。
fn load_cache_file(path: &Path) -> TranslationCache {
    match TranslationCache::load(path) {
        Ok(cache) => cache,
        Err(_error) => {
            let bad = path.with_extension("json.bad");
            std::fs::rename(path, bad).ok();
            TranslationCache::default()
        }
    }
}

/// 载入文档缓存（保存总是写新位置）。返回缓存与**新**缓存文件路径。
///
/// 旧版布局（文档同目录 `<doc>.zh.cache.json`）不再回读（审计 43·8）：新位置
/// 为空时回读 legacy，会让「清空全部译文缓存」后未打开文档的旧译文在下次
/// 打开时复活，清除功能名不副实。legacy 布局只存在于公开发布（v0.1.0）前的
/// 开发期版本；残留文件由「清空译文缓存」按最近文档列表尽力删除释放空间
/// （`legacy_cache_path` 仅供清理面使用）。
pub fn load_cache(
    cache_dir: &Path,
    bucket: &str,
    domain: &str,
    document: &Path,
) -> (TranslationCache, PathBuf) {
    let path = cache_path(cache_dir, bucket, domain, document);
    let cache = load_cache_file(&path);
    (cache, path)
}

fn push_quote(out: &mut String, text: &str) {
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str("> ");
        out.push_str(line);
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
