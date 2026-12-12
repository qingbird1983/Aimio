//! 宫格缩略快照管线（ADR-0013 / Q-075）。
//!
//! 卡片缩略显示文档第一页的**栅格化快照**：卡片比例的辅助渲染窗（与预览
//! 同一条 TextView 管线、正常 16pt 字号）装载文档前缀，帧稳定后用 gpui 的
//! `Window::render_to_image()` 离屏读回像素，存 JPEG。快照与预览是同一次
//! 渲染的产物，只差整体缩放——比例正确性由同源渲染结构性保证，不再随新语法
//! 逐个打缩放补丁。
//!
//! - **存储**：`cache/thumbs/<fnv64(文档内容)>-{l|d}.jpg`，亮暗主题分键；
//! - **触发**：**主动**——工作区扫描一落地就把整棵树的文档全量入队（`enqueue_workspace`），
//!   不等用户进目录；每次重扫同样全量入队，未变更的由 worker 按内容哈希查缓存跳过。
//!   进入目录时缺失的以 `enqueue(…, front=true)` 插队首（正在看的优先）；
//! - **并行**：`PARALLEL` 路渲染窗各配一个 worker，`SETTLE` 等待互相重叠，
//!   抓帧 / 装载 / 编码仍串行落主线程（每步都很短）；
//! - **兜底**：快照未生成期间，卡片沿用文本微缩（`gallery_thumb`，Q-074 链路）。
//!
//! 渲染窗**完全不可见**：`WindowKind::PopUp`（`WS_EX_TOOLWINDOW`，不进任务栏 /
//! Alt-Tab）+ 窗口定位在屏幕外 (-10000,-10000) + 不抢焦点——抓帧走 D3D11 离屏
//! target 回读，不依赖 DWM 屏幕表面（参考 rune 的 headless offscreen 思路；
//! gpui Windows 后端内置同款能力，经 `test-support` feature 解锁）。
//! 曾用 PrintWindow + HWND_BOTTOM 置底遮挡，被「抓完不退窗 / 主窗最小化露出」
//! 困扰，v3 起退役。

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use gpui_kit::base::text::TextView;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::TextViewState;
use gpui_kit::gpui::{
    AnyWindowHandle, App, AppContext as _, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, WindowBounds, WindowKind, WindowOptions, div, px, size,
};

use crate::app::App as AimioApp;
use crate::workspace::{Entry, Kind};

/// 快照窗标题（并行路各一窗一号：`Aimio Snapshot #0`）。不再用于 HWND 定位
/// （抓帧走离屏回读），仅留给调试工具（spy++ / 截图）辨认窗口。
const SHOT_TITLE: &str = "Aimio Snapshot";
/// 并行抓取路数：每路一个独立渲染窗 + worker；SETTLE 等待互相重叠。
const PARALLEL: usize = 3;
/// 快照窗逻辑尺寸 = 卡片 (260×312) 的 2×；JPEG 按此分辨率存盘（贴到卡片为 1:2 超采样）。
const SHOT_W: f32 = 520.;
const SHOT_H: f32 = 624.;
/// 装载文档后的渲染稳定等待：TextViewState 后台解析 8KB 前缀 + 远程图首帧。
const SETTLE: Duration = Duration::from_millis(700);
/// 双帧稳定检测上限（远程图陆续就绪时帧间有差异，最多再等这么多轮）。
const SETTLE_MAX_ROUNDS: usize = 3;
/// 快照目录文件数上限（超过按修改时间从最旧删；总量控制随 backlog）。
const SNAPSHOT_MAX_FILES: usize = 600;
/// JPEG 编码质量：缩略场景（贴卡片再 1:2 下采样）下 75 即视觉无差，
/// 约 PNG 的 1/3~1/2（q85 实测均值 82KB，q75 预期 ~55KB）。
const SNAPSHOT_JPEG_Q: u8 = 75;
/// 快照管线版本：掺进文件名。渲染管线本身变化时 +1，旧文件由孤儿清理迁出、
/// 快照自然全量重生成。v1→v2：修 base（相对图全挂）；v2→v3：PrintWindow 抓屏
/// 换 gpui 离屏渲染回读（无窗后台化，输出尺寸随窗口边框样式变化）。
const SNAPSHOT_VERSION: u32 = 3;

fn shot_title(slot: usize) -> String {
    format!("{SHOT_TITLE} #{slot}")
}

// ---------------------------------------------------------------- 存储

/// 快照文件：`cache/thumbs/<fnv64(内容)>-v<管线版本>-{l|d}.jpg`。
///
/// 编码选 JPEG q75 而非 PNG：快照是「文字 + 纯色背景」的渲染帧，PNG 压不动
/// （实测均值 ~120KB/张），JPEG 有损在同场景约 1/4；贴到卡片还有 1:2 下采样，
/// 压缩伪影不可见。WebP 有损需要 libwebp 绑定（image crate 只能写无损），
/// AVIF/JXL 依赖更重，都不值得为一个缩略缓存引入。
fn snapshot_path(hash: u64, dark: bool) -> Option<PathBuf> {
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

/// 快照目录治理（进程首轮生成前一次）：① 迁出旧版本/旧格式的孤儿文件（文件名
/// 不含当前管线版本标记的不会再被 `snapshot_path` 命中，留着只占盘——编码与
/// 渲染管线的升级都靠它迁移）；② 文件数超上限时按修改时间从最旧删。
fn clean_snapshots() {
    static CLEANED: std::sync::Once = std::sync::Once::new();
    CLEANED.call_once(|| {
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
    });
}

// ---------------------------------------------------------------- 队列与泵

/// 快照生成队列：待生成文档、各路 worker 在跑标志（与渲染窗一一对应）、
/// 快照代数（宫格重建信号）、App 刷新目标。
struct Queue {
    pending: Vec<PathBuf>,
    queued: HashSet<PathBuf>,
    /// 每路并行 worker 的在跑标志；`busy[slot]` 与渲染窗 `#slot` 绑定，
    /// 一个 slot 同时最多一个 worker（否则两路会往同一窗装载不同文档）。
    busy: [bool; PARALLEL],
    revision: u64,
    app: Option<gpui_kit::gpui::WeakEntity<AimioApp>>,
}

impl Default for Queue {
    fn default() -> Self {
        Self {
            pending: Vec::new(),
            queued: HashSet::new(),
            busy: [false; PARALLEL],
            revision: 0,
            app: None,
        }
    }
}

static QUEUE: LazyLock<Mutex<Queue>> = LazyLock::new(|| Mutex::new(Queue::default()));

/// 当前快照代数（宫格 RebuildKey 的组成；生成完成后递增触发卡片重建）。
pub(crate) fn generation() -> u64 {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).revision
}

/// 登记刷新目标（App 渲染入口每帧调用，幂等）。
pub(crate) fn bind_app(weak: gpui_kit::gpui::WeakEntity<AimioApp>) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).app = Some(weak);
}

/// 工作区扫描落地后的**主动抓取**入口（ADR-0013 后台管线）：整棵树的所有文档
/// 一次性入队，不等用户进目录。重扫全量入队是刻意的——文档变更后这里就是
/// 重新生成快照的触发点；未变更的由 worker 取出时按内容哈希查缓存跳过。
pub(crate) fn enqueue_workspace(scanned: &[(PathBuf, Vec<Entry>)], cx: &mut App) {
    let mut paths = Vec::new();
    for (_, entries) in scanned {
        collect_documents(entries, &mut paths);
    }
    enqueue(cx, paths, false);
}

fn collect_documents(entries: &[Entry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        if entry.kind == Kind::File {
            out.push(entry.path.clone());
        } else {
            collect_documents(&entry.children, out);
        }
    }
}

/// 把缺失快照的文档入队并启动后台泵（幂等：已排队 / 已有快照的跳过）。
/// `front` 为真时插队首（用户正在看的目录优先于全量后台扫描）。
pub(crate) fn enqueue(cx: &mut App, paths: Vec<PathBuf>, front: bool) {
    clean_snapshots();
    let mut need = false;
    {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        for path in paths {
            if queue.queued.insert(path.clone()) {
                if front {
                    queue.pending.insert(0, path);
                } else {
                    queue.pending.push(path);
                }
                need = true;
            }
        }
    }
    if need {
        start_pump(cx);
    }
}

/// 把空闲 worker 补到 `min(PARALLEL, 待生成数)`；每路绑定自己的渲染窗。
fn start_pump(cx: &mut App) {
    let slots: Vec<usize> = {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        let running = queue.busy.iter().filter(|slot| **slot).count();
        let want = queue.pending.len().min(PARALLEL - running);
        let mut slots = Vec::new();
        for (slot, busy) in queue.busy.iter_mut().enumerate() {
            if slots.len() == want {
                break;
            }
            if !*busy {
                *busy = true;
                slots.push(slot);
            }
        }
        slots
    };
    for slot in slots {
        spawn_worker(cx, slot);
    }
}

fn spawn_worker(cx: &mut App, slot: usize) {
    cx.spawn(async move |cx| {
        loop {
            // 「弹出下一份 / 队列空则归还 slot」必须同一锁内原子完成：
            // 弹出（而非 peek）才不会两路 worker 领到同一份；归还与
            // start_pump 的补位在同一把锁下，enqueue 挤不进出题缝隙
            // （否则队列空刚 break、新文档入队却看到忙标志，永远没人处理）。
            let next = {
                let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                if queue.pending.is_empty() {
                    queue.busy[slot] = false;
                    None
                } else {
                    Some(queue.pending.remove(0))
                }
            };
            let Some(path) = next else {
                // 队列清空：worker 归还 slot 即退出。快照窗常驻屏幕外且不进
                // 任务栏，对用户不可见，无需收尾。
                break;
            };
            let dark = cx.update(|cx| gpui_kit::component::ActiveTheme::theme(cx).is_dark());
            // 全量入队下大量文档已有快照：取出时按内容哈希查缓存直接跳过，
            // 不开窗不抓帧。已跳过的不递增代数（宫格本就在用这张贴图）。
            let (ok, fresh) = if lookup(&path, dark).is_some() {
                (true, false)
            } else {
                (generate_one(cx, slot, &path).await.is_ok(), true)
            };
            {
                let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                queue.queued.remove(&path);
                if ok && fresh {
                    queue.revision += 1;
                }
            }
            if let Some(weak) = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).app.clone() {
                let _ = weak.update(cx, |_, cx| cx.notify());
            }
        }
    })
    .detach();
}

/// 生成一份快照：确保渲染窗 → 装载文档前缀 → 等帧稳定 → 离屏读回 → 存 JPEG。
/// `slot` 指定用哪一路渲染窗（并行 worker 与窗一一对应）。
async fn generate_one(
    cx: &mut gpui_kit::gpui::AsyncApp,
    slot: usize,
    path: &Path,
) -> Result<(), String> {
    let (handle, view) = ensure_window(cx, slot).await?;
    let dark = cx.update(|cx| gpui_kit::component::ActiveTheme::theme(cx).is_dark());
    let prefix = crate::gallery_thumb::excerpt(path).unwrap_or_default();
    // base 必须是文档所在目录（RenderEnv / image_source 按「相对文档目录」解析
    // 相对路径）——曾误传文档完整路径，join 出 `README.md\docs\x.png` 这样的
    // 死路径，快照里本地相对图全部挂掉（远程徽章走下载通道不受影响）。
    let dir = path.parent().unwrap_or(path).to_path_buf();
    view.update(cx, |view, cx| view.load(dir, prefix, cx));
    // 双帧稳定检测：相邻两帧像素一致才认定渲染完成（远程图陆续就绪时多等几轮）；
    // 多轮仍不稳定（如远程图持续下载）也以最后一帧落盘，避免永不收敛。
    // 抓帧 = `Window::render_to_image()`：D3D11 把当前 scene 画到离屏 target
    // 再 staging 回读，不经 DWM / PrintWindow——窗口在不在屏幕上都能拿全帧。
    let mut last: Option<image::RgbaImage> = None;
    for _ in 0..=SETTLE_MAX_ROUNDS {
        cx.background_executor().timer(SETTLE).await;
        let frame = match handle.update(cx, |_view, window, _cx| window.render_to_image()) {
            Ok(Ok(frame)) => Some(frame),
            // 窗被销毁而实体还挂在 VIEW 上：不清掉的话这一路永远拿旧实体
            // 开不出新窗（每份文档都"window gone"）。交还缓存下次重建。
            Err(_) | Ok(Err(_)) => {
                VIEW.lock().unwrap_or_else(|e| e.into_inner())[slot] = None;
                return Err("snapshot window gone".into());
            }
        };
        let Some(frame) = frame else {
            last = None;
            continue;
        };
        if let Some(prev) = &last
            && prev.as_raw() == frame.as_raw()
        {
            return save_snapshot(cx, &frame, path, dark).await;
        }
        last = Some(frame);
    }
    match last {
        Some(frame) => save_snapshot(cx, &frame, path, dark).await,
        None => Err("snapshot settle loop produced no frame".into()),
    }
}

/// 编码 JPEG 与落盘是纯 CPU/IO：交给后台执行器，主线程只做装载与抓帧。
async fn save_snapshot(
    cx: &gpui_kit::gpui::AsyncApp,
    frame: &image::RgbaImage,
    path: &Path,
    dark: bool,
) -> Result<(), String> {
    let hash = content_hash(path).ok_or("unreadable document")?;
    let Some(target) = snapshot_path(hash, dark) else {
        return Err("cache dir unavailable".into());
    };
    let frame = frame.clone();
    cx.background_executor()
        .spawn(async move {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            // JPEG 无 alpha 通道：RGBA 帧先转 RGB8；4:2:0 色度下采样（缩略贴卡片
            // 还有 1:2 下采样，色度减半不可见）。
            let rgb = image::DynamicImage::ImageRgba8(frame).to_rgb8();
            let mut bytes = Vec::new();
            let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, SNAPSHOT_JPEG_Q);
            encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
            encoder
                .encode(
                    rgb.as_raw(),
                    rgb.width() as u16,
                    rgb.height() as u16,
                    jpeg_encoder::ColorType::Rgb,
                )
                .map_err(|e| format!("encode jpeg: {e}"))?;
            aimio_config::write_atomic(&target, &bytes).map_err(|e| e.to_string())
        })
        .await
}

// ---------------------------------------------------------------- 渲染窗

/// 快照渲染窗的根视图：主题底色铺满 + 文档前缀的预览排版（与预览窗格同源）。
struct SnapshotView {
    state: Option<Entity<TextViewState>>,
    /// 图片相对路径基准：文档所在**目录**（`RenderEnv` / `image_source` 的约定，
    /// 误传文档完整路径会让本地相对图全部挂掉，见 `generate_one`）。
    base: PathBuf,
}

impl SnapshotView {
    fn load(&mut self, base: PathBuf, prefix: String, cx: &mut gpui_kit::gpui::Context<Self>) {
        self.base = base;
        self.state = Some(cx.new(|cx| TextViewState::markdown(&prefix, cx)));
        cx.notify();
    }
}

impl Render for SnapshotView {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui_kit::gpui::Context<Self>,
    ) -> impl IntoElement {
        let dark = cx.theme().is_dark();
        let mut el = div().size_full().bg(cx.theme().background);
        if let Some(state) = &self.state {
            let base = self.base.clone();
            el = el.child(
                TextView::new(state)
                    .markdown_extensions(crate::html_img::document_extensions(
                        crate::document_theme::RenderEnv::full(base.clone()),
                        true,
                    ))
                    .style(crate::document_theme::text_style(dark))
                    .text_size(px(crate::document_theme::BODY))
                    .line_height(px(crate::document_theme::LINE_HEIGHT))
                    .image_source(move |uri| {
                        let src = uri.as_ref();
                        if crate::remote_image::is_remote(src) {
                            crate::remote_image::queue(src);
                            return gpui_kit::gpui::ImageSource::from(
                                crate::remote_image::cache_path(src)
                                    .filter(|p| p.is_file())
                                    .unwrap_or_else(|| {
                                        std::path::PathBuf::from(crate::remote_image::PENDING_KEY)
                                    }),
                            );
                        }
                        crate::html_img::image_source(&base, src)
                    })
                    .px_5()
                    .py_4(),
            );
        }
        el
    }
}

/// 快照窗引用：窗口句柄 + 根视图实体（`VIEW[slot]`）。
type ShotWindow = (AnyWindowHandle, Entity<SnapshotView>);

/// 快照窗的进程内引用：每路并行 worker 一个窗。窗口常驻复用（屏幕外 PopUp，
/// 用户不可见），免每份文档重建窗口的开销。
static VIEW: LazyLock<Mutex<Vec<Option<ShotWindow>>>> =
    LazyLock::new(|| Mutex::new((0..PARALLEL).map(|_| None).collect()));

/// 把快照窗挪到屏幕外（窗口保持「已显示」状态：WM_PAINT 照常投递，paint 循环
/// 与离屏抓帧链照常运转；Windows 不会回拉用户自主 SetWindowPos 的位置）。
#[cfg(windows)]
fn park_window_offscreen(window: &gpui_kit::gpui::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    // `Window` 有同名的固有 `window_handle()`（返回 AnyWindowHandle），
    // trait 方法须显式消歧调用。
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return;
    };
    let hwnd: HWND = win.hwnd.get() as _;
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            -20000,
            -20000,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// 非 Windows 平台无屏外停靠（Aimio 仅发 Windows 桌面版，此分支仅为可编译性）。
#[cfg(not(windows))]
fn park_window_offscreen(_window: &gpui_kit::gpui::Window) {}

/// 确保第 `slot` 路快照渲染窗存在；返回其（窗口句柄, 根视图实体）。
async fn ensure_window(
    cx: &mut gpui_kit::gpui::AsyncApp,
    slot: usize,
) -> Result<(AnyWindowHandle, Entity<SnapshotView>), String> {
    if let Some(shot) = VIEW.lock().unwrap_or_else(|e| e.into_inner())[slot].clone() {
        return Ok(shot);
    }
    // 0.13 起窗口异步打开：返回 Task，窗口落位后 resolve（丢弃会取消）。
    let created = cx.update(|cx| {
        // 初始 bounds 必须是屏内合法位置：gpui-fast 的 initial_placement 只认
        // 「中心点落在显示器上」的 bounds，否则回退显示器默认尺寸（窗尺寸会
        // 错）。屏内 (100,100) 创建 → build 阶段立即整体挪到屏幕外（见
        // `park_window_offscreen`，ShowWindow 前执行，窗口从未在屏上出现）。
        // PopUp = WS_EX_TOOLWINDOW：不进任务栏 / Alt-Tab；focus:false 不抢焦点。
        let bounds = gpui_kit::gpui::Bounds::new(
            gpui_kit::gpui::point(px(100.), px(100.)),
            size(px(SHOT_W), px(SHOT_H)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            // 标题仅供调试辨认；并行路各带 slot 号。
            window.set_window_title(&shot_title(slot));
            // 在窗口首帧前挪到屏幕外：初始 bounds 必须给合法屏内位置（gpui-fast
            // 的 initial_placement 会把中心点不在显示器上的 bounds 回退到默认
            // 屏幕位置），但用户代码的 SetWindowPos 不会被系统回拉。挪走发生在
            // ShowWindow 之前，窗口从未在屏幕上出现过。
            park_window_offscreen(window);
            cx.new(|_| SnapshotView {
                state: None,
                base: PathBuf::new(),
            })
        })
    });
    let (handle, view) = created.await.map_err(|e| format!("open snapshot window: {e}"))?;
    VIEW.lock().unwrap_or_else(|e| e.into_inner())[slot] = Some((handle, view.clone()));
    Ok((handle, view))
}

