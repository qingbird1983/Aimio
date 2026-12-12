//! 宫格缩略快照管线（ADR-0013 / Q-075）。
//!
//! 卡片缩略显示文档第一页的**栅格化快照**：一个卡片比例的辅助渲染窗（与预览
//! 同一条 TextView 管线、正常 16pt 字号）装载文档前缀，帧稳定后用 Windows
//! `PrintWindow(PW_RENDERFULLCONTENT)` 抓客户区，存 PNG。快照与预览是同一次
//! 渲染的产物，只差整体缩放——比例正确性由同源渲染结构性保证，不再随新语法
//! 逐个打缩放补丁。
//!
//! - **存储**：`cache/thumbs/<fnv64(文档内容)>-{l|d}.png`，亮暗主题分键；
//! - **更新**：进入目录扫描时按内容哈希比对，只有缺失 / 变动的文档进后台空闲
//!   队列逐个重生成（静默，用户无感）；
//! - **兜底**：快照未生成期间，卡片沿用文本微缩（`gallery_thumb`，Q-074 链路）。
//!
//! 渲染窗必须可见（参与 DWM 合成才有可抓表面），靠 `HWND_BOTTOM` 置底被主窗
//! 完全遮挡实现「后台无感」；窗体被用户直接看到属可接受风险（生成瞬时、不抢
//! 焦点，且主窗最小化时才会露出）。

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use gpui_kit::base::text::TextView;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::TextViewState;
use gpui_kit::gpui::{
    App, AppContext as _, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    WindowBounds, WindowOptions, div, px, size,
};

use crate::app::App as AimioApp;

/// 快照窗标题（EnumWindows 按 pid + 标题定位 HWND；须与主窗标题区分开）。
const SHOT_TITLE: &str = "Aimio Snapshot";
/// 快照窗逻辑尺寸 = 卡片 (260×312) 的 2×；PNG 按此分辨率存盘（贴到卡片为 1:2 超采样）。
const SHOT_W: f32 = 520.;
const SHOT_H: f32 = 624.;
/// 装载文档后的渲染稳定等待：TextViewState 后台解析 8KB 前缀 + 远程图首帧。
const SETTLE: Duration = Duration::from_millis(700);
/// 双帧稳定检测上限（远程图陆续就绪时帧间有差异，最多再等这么多轮）。
const SETTLE_MAX_ROUNDS: usize = 3;
/// 快照目录文件数上限（超过按修改时间从最旧删；总量控制随 backlog）。
const SNAPSHOT_MAX_FILES: usize = 600;

// ---------------------------------------------------------------- 存储

/// 快照文件：`cache/thumbs/<fnv64(内容)>-{l|d}.png`。
fn snapshot_path(hash: u64, dark: bool) -> Option<PathBuf> {
    aimio_config::cache_dir().map(|dir| {
        dir.join("thumbs")
            .join(format!("{hash:016x}-{}.png", if dark { 'd' } else { 'l' }))
    })
}

/// 文档内容哈希（FNV-1a 64，全文件流式读；变动检测以内容为准而非 mtime）。
pub(crate) fn content_hash(path: &Path) -> Option<u64> {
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

/// 快照目录治理：文件数超上限时按修改时间从最旧开始删（进程首轮生成前一次）。
fn clean_snapshots() {
    static CLEANED: std::sync::Once = std::sync::Once::new();
    CLEANED.call_once(|| {
        let Some(dir) = aimio_config::cache_dir().map(|d| d.join("thumbs")) else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut files: Vec<(PathBuf, std::time::SystemTime)> = entries
            .flatten()
            .filter_map(|e| {
                let modified = e.metadata().ok()?.modified().ok()?;
                Some((e.path(), modified))
            })
            .collect();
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

/// 快照生成队列：待生成文档、快照代数（宫格重建信号）、App 刷新目标。
#[derive(Default)]
struct Queue {
    pending: Vec<PathBuf>,
    queued: HashSet<PathBuf>,
    generating: bool,
    revision: u64,
    app: Option<gpui_kit::gpui::WeakEntity<AimioApp>>,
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

/// 把缺失快照的文档入队并启动后台泵（幂等：已排队 / 正在生成的跳过）。
pub(crate) fn enqueue(cx: &mut App, paths: Vec<PathBuf>) {
    clean_snapshots();
    let mut need = false;
    {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        for path in paths {
            if queue.queued.insert(path.clone()) {
                queue.pending.push(path);
                need = true;
            }
        }
    }
    if need {
        start_pump(cx);
    }
}

fn start_pump(cx: &mut App) {
    let already = {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        if queue.generating {
            true
        } else {
            queue.generating = true;
            false
        }
    };
    if already {
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            let next = QUEUE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pending
                .first()
                .cloned();
            let Some(path) = next else { break };
            // 失败的文档本轮跳过（不无限重试；下次目录扫描仍会再次入队）。
            let ok = generate_one(cx, &path).await.is_ok();
            {
                let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                queue.pending.remove(0);
                queue.queued.remove(&path);
                if ok {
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

/// 生成一份快照：确保渲染窗 → 装载文档前缀 → 等帧稳定 → 抓客户区 → 存 PNG。
async fn generate_one(cx: &mut gpui_kit::gpui::AsyncApp, path: &Path) -> Result<(), String> {
    let view = ensure_window(cx).await?;
    let dark = cx.update(|cx| gpui_kit::component::ActiveTheme::theme(cx).is_dark());
    let prefix = crate::gallery_thumb::excerpt(path).unwrap_or_default();
    view.update(cx, |view, cx| view.load(path.to_path_buf(), prefix, cx));
    align_window_below_main();
    // 双帧稳定检测：相邻两帧像素一致才认定渲染完成（远程图陆续就绪时多等几轮）；
    // 多轮仍不稳定（如远程图持续下载）也以最后一帧落盘，避免永不收敛。
    let mut last: Option<image::RgbaImage> = None;
    for _ in 0..=SETTLE_MAX_ROUNDS {
        cx.background_executor().timer(SETTLE).await;
        let frame = capture_client(find_hwnd(SHOT_TITLE).ok_or("snapshot window gone")?)?;
        if let Some(prev) = &last
            && prev.as_raw() == frame.as_raw()
        {
            return save_snapshot(&frame, path, dark);
        }
        last = Some(frame);
    }
    match last {
        Some(frame) => save_snapshot(&frame, path, dark),
        None => Err("snapshot settle loop produced no frame".into()),
    }
}

fn save_snapshot(frame: &image::RgbaImage, path: &Path, dark: bool) -> Result<(), String> {
    let hash = content_hash(path).ok_or("unreadable document")?;
    let Some(target) = snapshot_path(hash, dark) else {
        return Err("cache dir unavailable".into());
    };
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut bytes = Vec::new();
    frame
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .map_err(|e| format!("encode png: {e}"))?;
    aimio_config::write_atomic(&target, &bytes).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- 渲染窗

/// 快照渲染窗的根视图：主题底色铺满 + 文档前缀的预览排版（与预览窗格同源）。
struct SnapshotView {
    state: Option<Entity<TextViewState>>,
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

/// 快照窗根视图的进程内引用（一个应用只有一个快照窗）。
static VIEW: LazyLock<Mutex<Option<Entity<SnapshotView>>>> = LazyLock::new(|| Mutex::new(None));

/// 确保快照渲染窗存在；返回其根视图实体。
async fn ensure_window(cx: &mut gpui_kit::gpui::AsyncApp) -> Result<Entity<SnapshotView>, String> {
    if let Some(view) = VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Ok(view);
    }
    let created = cx.update(|cx| {
        let bounds = gpui_kit::gpui::Bounds::new(
            gpui_kit::gpui::point(px(100.), px(100.)),
            size(px(SHOT_W), px(SHOT_H)),
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            focus: false,
            show: true,
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            // 标题是 EnumWindows 定位 HWND 的锚点（PrintWindow / 置底都靠它）。
            window.set_window_title(SHOT_TITLE);
            cx.new(|_| SnapshotView {
                state: None,
                base: PathBuf::new(),
            })
        })
        .map(|(_, view)| view)
        .map_err(|e| format!("open snapshot window: {e}"))
    });
    let view = created?;
    *VIEW.lock().unwrap_or_else(|e| e.into_inner()) = Some(view.clone());
    // 窗口落位后压到主窗之下；每轮装载还会再次对齐 + 置底。
    align_window_below_main();
    Ok(view)
}

// ---------------------------------------------------------------- Win32 抓屏与置底

#[cfg(windows)]
mod win32 {
    use std::mem;
    use std::ptr;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, ClientToScreen, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, HWND_BOTTOM, IsWindowVisible, PW_RENDERFULLCONTENT,
        SWP_NOACTIVATE, SWP_NOSIZE, SetWindowPos,
    };

    /// 按 pid + 精确标题找本进程的顶层窗口（快照窗 / 主窗）。
    pub(super) fn find_window(target_pid: u32, title: &str) -> Option<HWND> {
        struct Ctx {
            pid: u32,
            title: Vec<u16>,
            found: Option<HWND>,
        }
        unsafe extern "system" fn proc_fn(hwnd: HWND, lparam: LPARAM) -> i32 {
            unsafe {
                let ctx = &mut *(lparam as *mut Ctx);
                let mut win_pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut win_pid);
                if win_pid != ctx.pid || IsWindowVisible(hwnd) == 0 {
                    return 1;
                }
                if GetWindowTextLengthW(hwnd) + 1 == ctx.title.len() as i32 {
                    let mut buf = [0u16; 128];
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 128) as usize;
                    if len + 1 == ctx.title.len() && buf[..len] == ctx.title[..len] {
                        ctx.found = Some(hwnd);
                        return 0;
                    }
                }
                1
            }
        }
        let mut ctx = Ctx {
            pid: target_pid,
            title: {
                let mut t = title.encode_utf16().collect::<Vec<_>>();
                t.push(0);
                t
            },
            found: None,
        };
        let proc: unsafe extern "system" fn(HWND, LPARAM) -> i32 = proc_fn;
        unsafe { EnumWindows(Some(proc), &mut ctx as *mut Ctx as LPARAM) };
        ctx.found
    }

    fn find_main_window(target_pid: u32, exclude: HWND) -> Option<HWND> {
        struct Ctx {
            pid: u32,
            exclude: HWND,
            found: Option<HWND>,
        }
        unsafe extern "system" fn proc_fn(hwnd: HWND, lparam: LPARAM) -> i32 {
            unsafe {
                let ctx = &mut *(lparam as *mut Ctx);
                let mut win_pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut win_pid);
                if win_pid != ctx.pid || IsWindowVisible(hwnd) == 0 || hwnd == ctx.exclude {
                    return 1;
                }
                // 主窗标题以 "Aimio" 结尾（`路径 — Aimio` 或 `Aimio`）；快照窗被 exclude 排除。
                let mut buf = [0u16; 128];
                let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 128) as usize;
                let tail: Vec<u16> = "Aimio".encode_utf16().collect();
                if len >= tail.len() && buf[len - tail.len()..len] == tail[..] {
                    ctx.found = Some(hwnd);
                    return 0;
                }
                1
            }
        }
        let mut ctx = Ctx {
            pid: target_pid,
            exclude,
            found: None,
        };
        let proc: unsafe extern "system" fn(HWND, LPARAM) -> i32 = proc_fn;
        unsafe { EnumWindows(Some(proc), &mut ctx as *mut Ctx as LPARAM) };
        ctx.found
    }

    /// 把快照窗压到 z 序底部、对齐主窗中心（生成期间被主窗完全遮挡）。
    pub(super) fn align_below_main(shot: HWND) {
        let Some(main) = find_main_window(std::process::id(), shot) else {
            return;
        };
        let mut main_rect = zeroed_rect();
        unsafe { GetWindowRect(main, &mut main_rect) };
        let mut shot_rect = zeroed_rect();
        unsafe { GetWindowRect(shot, &mut shot_rect) };
        let shot_w = shot_rect.right - shot_rect.left;
        let shot_h = shot_rect.bottom - shot_rect.top;
        let x = (main_rect.left + main_rect.right) / 2 - shot_w / 2;
        let y = (main_rect.top + main_rect.bottom) / 2 - shot_h / 2;
        unsafe {
            SetWindowPos(shot, HWND_BOTTOM, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    fn zeroed_rect() -> RECT {
        unsafe { mem::zeroed() }
    }

    /// 抓窗口客户区为 RGBA 图（PrintWindow 全窗后按客户区偏移裁掉边框）。
    pub(super) fn capture_client(hwnd: HWND) -> Result<image::RgbaImage, String> {
        unsafe {
            let mut win = zeroed_rect();
            if GetWindowRect(hwnd, &mut win) == 0 {
                return Err("GetWindowRect failed".into());
            }
            let mut cli = zeroed_rect();
            if GetClientRect(hwnd, &mut cli) == 0 {
                return Err("GetClientRect failed".into());
            }
            let win_w = (win.right - win.left).max(1);
            let win_h = (win.bottom - win.top).max(1);
            let cli_w = (cli.right - cli.left).max(1);
            let cli_h = (cli.bottom - cli.top).max(1);

            let hdc_window = GetDC(ptr::null_mut());
            let hdc_mem = CreateCompatibleDC(hdc_window);
            let mut bmi: BITMAPINFO = mem::zeroed();
            let mut header: BITMAPINFOHEADER = mem::zeroed();
            header.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            header.biWidth = win_w;
            header.biHeight = -win_h; // top-down
            header.biPlanes = 1;
            header.biBitCount = 32;
            header.biCompression = BI_RGB;
            bmi.bmiHeader = header;
            let mut bits: *mut core::ffi::c_void = ptr::null_mut();
            let hbmp =
                CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            if hbmp.is_null() || bits.is_null() {
                ReleaseDC(ptr::null_mut(), hdc_window);
                DeleteDC(hdc_mem);
                return Err("CreateDIBSection failed".into());
            }
            let old = SelectObject(hdc_mem, hbmp);
            let printed = PrintWindow(hwnd, hdc_mem, PW_RENDERFULLCONTENT);
            let stride = (win_w as usize) * 4;
            let full: Vec<u8> =
                std::slice::from_raw_parts(bits as *const u8, stride * win_h as usize).to_vec();
            SelectObject(hdc_mem, old);
            DeleteObject(hbmp);
            DeleteDC(hdc_mem);
            ReleaseDC(ptr::null_mut(), hdc_window);
            if printed == 0 {
                return Err("PrintWindow failed (content not rendered?)".into());
            }

            // 客户区原点相对窗口左上角的偏移（窗口边框宽度）。
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut origin);
            let dx = (origin.x - win.left).clamp(0, win_w - cli_w);
            let dy = (origin.y - win.top).clamp(0, win_h - cli_h);

            let mut out = image::RgbaImage::new(cli_w as u32, cli_h as u32);
            for row in 0..cli_h as usize {
                let src = &full[(row + dy as usize) * stride + (dx as usize) * 4..]
                    [..(cli_w as usize) * 4];
                for (col, px) in src.as_chunks::<4>().0.iter().enumerate() {
                    // BGRA → RGBA
                    out.put_pixel(
                        col as u32,
                        row as u32,
                        image::Rgba([px[2], px[1], px[0], px[3]]),
                    );
                }
            }
            Ok(out)
        }
    }
}

#[cfg(windows)]
fn find_hwnd(title: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    win32::find_window(std::process::id(), title)
}

#[cfg(windows)]
fn align_window_below_main() {
    let Some(shot) = find_hwnd(SHOT_TITLE) else {
        return;
    };
    win32::align_below_main(shot);
}

#[cfg(windows)]
fn capture_client(hwnd: windows_sys::Win32::Foundation::HWND) -> Result<image::RgbaImage, String> {
    win32::capture_client(hwnd)
}

#[cfg(not(windows))]
mod placeholders {
    /// 非 Windows 平台暂无快照管线：调用一律报错（aimio 只发布 Windows 版）。
    pub(crate) fn unavailable() -> String {
        "thumbnails snapshot requires Windows".into()
    }
}

#[cfg(not(windows))]
fn find_hwnd(_title: &str) -> Option<core::convert::Infallible> {
    None
}

#[cfg(not(windows))]
fn align_window_below_main() {}

#[cfg(not(windows))]
fn capture_client(_hwnd: core::convert::Infallible) -> Result<image::RgbaImage, String> {
    Err(placeholders::unavailable())
}
