//! 缩略图部门 · 文档前缀读取与解析（后台预取线程用；纯 IO/解析，不碰 UI）。

use std::path::{Path, PathBuf};

/// 后台读文档前缀的安全阀（超大单块）；正常按首页所需行数停读。
pub(crate) use aimio_gallery::PREFIX_BYTES;

/// 缩略预览目标视觉行数（不含空行）：卡片缩略视口约 25–43 视觉行（含排版/绘制余量），
/// 64 行留出约 1.5–2× 向下余量；达到后仍会读完当前块到空行/受保护块闭合边界，
/// 避免切在段落/图片组一半导致丢块与下半段空白。
const THUMB_PREVIEW_ROWS: usize = 64;

/// 统一模型导入 + 缩略跳过文首 H1（卡片已用文件名作标题，避免两层重复）。
/// 在后台预取线程调用，UI 线程只接收构造好的 `RichDoc`。
pub(crate) fn build_thumb_rich(
    doc: &aimio_markdown::parse::Document,
) -> Option<aimio_markdown::document::RichDoc> {
    use aimio_markdown::document::BlockKind;
    let mut rich = aimio_markdown::document::import_document(doc, doc.source()).ok()?;
    let mut skip = None;
    for (index, block) in rich.blocks.iter().enumerate() {
        match &block.kind {
            BlockKind::Frontmatter { .. } | BlockKind::Definition { .. } => {}
            BlockKind::Heading { level: 1 } => {
                skip = Some(index);
                break;
            }
            _ => break,
        }
    }
    if let Some(index) = skip {
        rich.blocks.remove(index);
    }
    Some(rich)
}

/// 读文档前缀并解析 Markdown（去掉 UTF-8 BOM）；失败返回 None。
///
/// 读取上限防超大单块（固定 64KiB 只作安全阀），但只把**填满缩略视口所需的首页片段**
/// 交给解析并常驻（`preview_prefix_len`），长文档不会把整段前缀留在缩略缓存里。
/// 截断可能切在 UTF-8 多字节字符中，只接受「末尾不完整字符」并丢弃之；
/// 正文中的非法 UTF-8 仍按不可读文档处理（返回 None 走占位卡）。
pub(crate) fn parse_document(path: &Path) -> Option<(aimio_markdown::parse::Document, PathBuf)> {
    let text = read_preview_source(path)?;
    let text = text.trim_start_matches('\u{feff}');
    let doc = aimio_markdown::parse::Document::parse(text).ok()?;
    let base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    Some((doc, base))
}

/// 按行读取直到填满缩略首页（`preview_prefix_len` 给出停止位置）即停，不读整篇；
/// `PREFIX_BYTES` 只作超大单块的读取安全阀。截断可能切在 UTF-8 多字节字符中，
/// 只接受「末尾不完整字符」并丢弃之；正文中的非法 UTF-8 仍按不可读文档处理。
fn read_preview_source(path: &Path) -> Option<String> {
    use std::io::{BufRead, BufReader, Read};
    let file = std::fs::File::open(path).ok()?;
    // Take 把单行无换行超大文件也限制在安全阀内，不会把整行/整篇读进内存。
    let mut reader = BufReader::new(file).take(PREFIX_BYTES as u64 + 1);
    let mut bytes = Vec::new();
    let mut line = Vec::new();
    let mut truncated = false;
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        let remain = PREFIX_BYTES.saturating_sub(bytes.len());
        if line.len() > remain {
            bytes.extend_from_slice(&line[..remain]);
            truncated = true;
            break;
        }
        bytes.extend_from_slice(&line);
        let text = std::str::from_utf8(&bytes).ok()?;
        let keep = aimio_markdown::parse::preview_prefix_len(text, THUMB_PREVIEW_ROWS);
        if keep < bytes.len() {
            bytes.truncate(keep);
            break;
        }
    }
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) if truncated && error.utf8_error().error_len().is_none() => {
            let valid = error.utf8_error().valid_up_to();
            let mut bytes = error.into_bytes();
            bytes.truncate(valid);
            String::from_utf8(bytes).ok()?
        }
        Err(_) => return None,
    };
    Some(text)
}
