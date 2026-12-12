//! 快照存储层（ADR-0013 / Q-076 自 `thumb_shot` 拆出）：文件命名、内容哈希、
//! 缓存查询与目录治理。生成队列与渲染窗见 [`crate::thumb_shot`]。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

/// 快照目录文件数上限（超过按修改时间从最旧删）。
pub(crate) const SNAPSHOT_MAX_FILES: usize = 600;
/// 存盘分辨率（卡片 260×312 的 2× 超采样）：渲染窗按正常阅读宽度排版，
/// 帧在此分辨率下采样落盘——排版真实性与文件体积解耦（Q-077）。
pub(crate) const SNAPSHOT_W: u32 = 520;
pub(crate) const SNAPSHOT_H: u32 = 624;
/// JPEG 编码质量：缩略场景（贴卡片再 1:2 下采样）下 75 即视觉无差，
/// 约 PNG 的 1/3~1/2（q85 实测均值 82KB，q75 预期 ~55KB）。
pub(crate) const SNAPSHOT_JPEG_Q: u8 = 75;
/// 快照管线版本：掺进文件名。渲染管线本身变化时 +1，旧文件由孤儿清理迁出、
/// 快照自然全量重生成。v1→v2：修 base（相对图全挂）；v2→v3：PrintWindow 抓屏
/// 换 gpui 离屏渲染回读（无窗后台化，输出尺寸随窗口边框样式变化）；
/// v3→v4：渲染窗从卡片尺寸改正常阅读宽度（窄列换行与真实阅读不符，Q-077），
/// 帧下采样到存盘分辨率。
pub(crate) const SNAPSHOT_VERSION: u32 = 4;

/// 快照文件：`cache/thumbs/<fnv64(内容)>-v<管线版本>-{l|d}.jpg`。
///
/// 编码选 JPEG q75 而非 PNG：快照是「文字 + 纯色背景」的渲染帧，PNG 压不动
/// （实测均值 ~120KB/张），JPEG 有损在同场景约 1/4；贴到卡片还有 1:2 下采样，
/// 压缩伪影不可见。WebP 有损需要 libwebp 绑定（image crate 只能写无损），
/// AVIF/JXL 依赖更重，都不值得为一个缩略缓存引入。
pub(crate) fn snapshot_path(hash: u64, dark: bool) -> Option<PathBuf> {
    aimio_config::cache_dir().map(|dir| {
        dir.join("thumbs").join(format!(
            "{hash:016x}-v{SNAPSHOT_VERSION}-{}.jpg",
            if dark { 'd' } else { 'l' }
        ))
    })
}

/// 哈希缓存键：(mtime 纳秒, 文件长度)。mtime 变了或长度变了才算失效——
/// 宫格每次重建都会对全部节点 lookup（主线程渲染路径），无缓存时每次
/// 重建都要把整个目录的文档重读一遍。
type Stamp = (u64, u64);

static HASH_CACHE: LazyLock<Mutex<HashMap<PathBuf, (Stamp, u64)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 文档内容哈希（FNV-1a 64，全文件流式读；变动检测以内容为准而非 mtime）。
/// 带 (mtime, len) 会话缓存：同一次会话里未变更的文档只读一次盘。
pub(crate) fn content_hash(path: &Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    let nanos = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as u64;
    let stamp: Stamp = (nanos, meta.len());
    {
        let cache = HASH_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((cached, hash)) = cache.get(path)
            && *cached == stamp
        {
            return Some(*hash);
        }
    }
    let hash = hash_file(path)?;
    HASH_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(path.to_path_buf(), (stamp, hash));
    Some(hash)
}

fn hash_file(path: &Path) -> Option<u64> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 16 * 1024];
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    loop {
        let read = file.read(&mut buf).ok()?;
        if read == 0 {
            break;
        }
        for &b in &buf[..read] {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    Some(hash)
}

/// 该文档当前可用的快照文件（内容哈希 + 主题都匹配且文件存在）。
pub(crate) fn lookup(path: &Path, dark: bool) -> Option<PathBuf> {
    let hash = content_hash(path)?;
    let file = snapshot_path(hash, dark)?;
    file.is_file().then_some(file)
}

/// 快照目录治理（每次入队都跑，Q-076 起）：① 迁出旧版本/旧格式的孤儿文件（文件名
/// 不含当前管线版本标记的不会再被 `snapshot_path` 命中，留着只占盘——编码与
/// 渲染管线的升级都靠它迁移）；② 文件数超上限时按修改时间从最旧删。
pub(crate) fn clean_snapshots() {
    // 每次入队都清（不再是进程一次）：上限治理要对「持续增长」生效——亮暗两套
    // 键陆续生成时（429+429>600），Once 模式首轮清完后超限就没人管了。目录几百
    // 个文件，read_dir+排序毫秒级；孤儿迁移（非当前版本文件删除）在版本稳定后
    // 是空集，同样每次过一遍无妨。
    let Some(dir) = aimio_config::cache_dir().map(|d| d.join("thumbs")) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let version_tag = format!("-v{SNAPSHOT_VERSION}-");
    let mut files: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        // 当前管线版本的快照（<hash>-vN-{l|d}.jpg）登记进上限治理，其余删。
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg"))
            && name.contains(&version_tag)
        {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if let Ok(modified) = meta.modified() {
                files.push((path, modified));
            }
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
    if files.len() <= SNAPSHOT_MAX_FILES {
        return;
    }
    files.sort_by_key(|(_, modified)| *modified);
    let excess = files.len() - SNAPSHOT_MAX_FILES;
    for (path, _) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}
