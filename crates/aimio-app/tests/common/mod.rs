//! UI 自测工具箱（standards/07 §6/§7）：临时夹具、Harness 入口、后台等待、像素探针。
//!
//! 测试文件顶部 `mod common;` 即用；纯测试代码，不进正式产物。

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cpui::Rect;
use cpui_test::{Harness, Setup};

/// 临时夹具目录；Drop 时清理。并发测试用 tag 区分。
pub struct Fixture {
    pub root: PathBuf,
}

impl Fixture {
    /// 新建空目录（同名残留先清掉）。
    pub fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("aimio-test-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture dir");
        Self { root }
    }

    /// 新建目录并写入 `doc.md`，返回 `(夹具, 文档路径)`。
    pub fn with_doc(tag: &str, markdown: &str) -> (Self, PathBuf) {
        let fixture = Self::new(tag);
        let doc = fixture.write("doc.md", markdown);
        (fixture, doc)
    }

    /// 写入相对路径文件（必要时建父目录），返回完整路径。
    pub fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::write(&path, content).expect("write fixture file");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// 便捷入口：临时夹具 + `doc.md`（等价 `Fixture::with_doc`）。
pub fn with_doc(tag: &str, markdown: &str) -> (Fixture, PathBuf) {
    Fixture::with_doc(tag, markdown)
}

/// 真实后台工作的等待上限（正常几百毫秒内完成；并行/慢机下只作兜底防挂死）。
pub const WAIT_MS: u64 = 30_000;

/// 统一 Harness 入口：离屏页 + 尺寸/主题，创建后等全部后台工作落地再 `settle`。
pub fn open(
    page: &str,
    path: Option<PathBuf>,
    workspace: Option<PathBuf>,
    dark: bool,
    size: (u32, u32),
) -> Harness<aimio_app::Offscreen> {
    let setup = Setup::new()
        .size(size.0, size.1)
        .theme(aimio_app::theme(dark));
    let mut harness = Harness::with(setup, aimio_app::offscreen(page, path, workspace, dark));
    // Harness 不经过 `Options::keymap`：补装默认全局快捷键，让应用级动作测试与真实窗口一致。
    harness.ctx.set_keymap(aimio_app::default_keymap());
    wait_idle(&mut harness, WAIT_MS);
    harness
}

/// 真实等待全部后台工作（文档读盘/解析、宫格目录与根、文件夹摘要、本地图片解码）落地
/// 再 `settle`——不只看虚拟时间的 `settle`（并行/慢机下后台线程未必在虚拟帧内完成）。
pub fn wait_idle(harness: &mut Harness<aimio_app::Offscreen>, millis: u64) {
    let deadline = Instant::now() + Duration::from_millis(millis);
    loop {
        harness.frame();
        if !harness.app.background_pending() && !harness.app.thumbnails_pending() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "后台加载超时: {:?} 后仍有在途任务 ({})",
            Duration::from_millis(millis),
            harness.app.gallery_debug_state()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

/// 取当前语言文案（测试里免写死中文）。
pub fn label(id: &'static str) -> &'static str {
    aimio_i18n::tr(id)
}

/// 持续画帧直到 `ready` 成立（后台解析/翻译/扫描落地），超时即失败。
pub fn wait_until<A: cpui::App>(
    harness: &mut Harness<A>,
    millis: u64,
    what: &str,
    mut ready: impl FnMut(&Harness<A>) -> bool,
) {
    let deadline = Instant::now() + Duration::from_millis(millis);
    while !ready(harness) {
        assert!(Instant::now() < deadline, "等待超时: {what}");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
}

/// 让真实时间的后台工作跑一段（翻译等无明确可见条件的场景），期间持续画帧。
pub fn wait_background<A: cpui::App>(harness: &mut Harness<A>, millis: u64) {
    let deadline = Instant::now() + Duration::from_millis(millis);
    while Instant::now() < deadline {
        harness.advance(Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
}

/// 逻辑坐标 `(x, y)` 处的 RGB（快照是物理像素，窗口按 `window_width` 逻辑像素宽）。
pub fn rgb_at(
    harness: &Harness<impl cpui::App>,
    window_width: f32,
    x: f32,
    y: f32,
) -> (u8, u8, u8) {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
    let pixel = snapshot.pixels[at] & 0x00ff_ffff;
    ((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
}

/// 区域 `rect` 内平均亮度低于 180 的像素数（文字/墨迹探针）。
pub fn ink_pixels(harness: &Harness<impl cpui::App>, rect: Rect, window_width: f32) -> usize {
    let snapshot = harness.snapshot();
    let scale = snapshot.width as f32 / window_width;
    let x0 = (rect.x * scale).floor().max(0.) as usize;
    let y0 = (rect.y * scale).floor().max(0.) as usize;
    let x1 = ((rect.x + rect.w) * scale).ceil() as usize;
    let y1 = ((rect.y + rect.h) * scale).ceil() as usize;
    let width = snapshot.width as usize;
    let height = snapshot.height as usize;
    let mut count = 0;
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            let pixel = snapshot.pixels[y * width + x] & 0x00ff_ffff;
            let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            if (r * 3 + g * 6 + b) / 10 < 180 {
                count += 1;
            }
        }
    }
    count
}

/// 整帧中指定 RGB（`0xRRGGBB`）的像素数。
pub fn count_rgb(harness: &Harness<impl cpui::App>, rgb: u32) -> usize {
    harness
        .snapshot()
        .pixels
        .iter()
        .filter(|&&pixel| (pixel & 0x00ff_ffff) == rgb)
        .count()
}

/// 等宽小工具：建一个带 `a.md` 与 `sub/b.md` 的标准工作区夹具。
pub fn workspace(tag: &str) -> (Fixture, PathBuf) {
    let fixture = Fixture::new(tag);
    let a = fixture.write("a.md", "# A\n\n正文 A。\n");
    fixture.write("sub/b.md", "# B\n\n正文 B。\n");
    (fixture, a)
}

/// 离屏页冒烟清单（新增页面/表面在此登记，`tests/smoke_pages.rs` 自动做亮暗首帧检查）。
pub const PAGES: &[&str] = &[
    "empty",
    "document",
    "editor",
    "preview",
    "preview+full",
    "preview+reading-large",
    "document+status",
    "gallery",
    "home",
    "quick-open",
    "library-roots",
    "gallery+formats-empty",
    "settings",
    "settings/appearance",
    "settings/display",
    "settings/display+formats-empty",
    "settings/model",
    "settings/translation",
    "settings/translation-model",
    "settings/library",
    "settings/shortcuts",
    "settings/about",
];

/// 夹具内文件路径是否存在（测试里常用）。
pub fn exists(path: &Path) -> bool {
    path.exists()
}
