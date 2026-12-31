//! 离开宫格后的工作集回收（Q-166）：静止一段时间后把空闲工作集还给系统。
//!
//! 只回收工作集（任务管理器“内存”），不改变私有提交；离开宫格 2.5 s 后触发一次，
//! 重进宫格取消。非 Windows 空实现。

use std::time::Duration;

use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};

/// 离开宫格后静止这么久才回收一次（避开转场与 `SNAPSHOT_TARGET` 的 2 s 空闲释放）。
pub(crate) const TRIM_IDLE: Duration = Duration::from_millis(2500);

#[derive(Default)]
pub(crate) struct State {
    /// 上一帧是否在宫格（用于检测离开）。
    in_gallery: bool,
    /// 上一帧是否在文档正文页（用于检测离开并释放编辑/源码工作集）。
    in_document: bool,
    /// 空闲回收截止帧时钟；None = 未计时。
    trim_due: Option<Duration>,
    #[cfg(test)]
    pub(crate) trims: u32,
}

fn in_gallery(app: &App) -> bool {
    // 资料库根视图(Q-187)是宫格家族的一部分:前纸缩略与工作区宫格共享同一份缓存。
    app.active_surface() == ActiveSurface::LibraryRoots
        || (app.active_surface() == ActiveSurface::LibraryContent
            && app.main_view == MainView::Gallery)
}

/// 每帧抽头（`App::ui` 帧首、缩略预取之后）。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    let now = ui.elapsed();
    // 离开文档正文页（去宫格/主页/设置）：释放编辑会话、源码行布局与排版等页面工作集，
    // 但保留唯一活文档 `RichDoc`（文档模型与文本保留，返回预览直接懒重排回填；Q-211）。
    let in_document = app.active_surface() == ActiveSurface::LibraryContent
        && app.main_view == MainView::Document;
    if in_document {
        app.gallery_memory.in_document = true;
    } else if app.gallery_memory.in_document {
        app.gallery_memory.in_document = false;
        app.rich_editor.release_document_page();
        app.display.clear();
        app.source_editor.layout = None;
        app.source_editor.highlights.reset();
        app.local_images.clear();
        app.remote_images.clear();
        app.base_reading.release_view_cache();
        app.translate_base.clear();
    }
    if in_gallery(app) {
        app.gallery_memory.in_gallery = true;
        app.gallery_memory.trim_due = None;
        return;
    }
    if app.gallery_memory.in_gallery {
        // 刚离开宫格：开始空闲计时。
        app.gallery_memory.in_gallery = false;
        app.gallery_memory.trim_due = Some(now + TRIM_IDLE);
        ui.request_repaint_after(TRIM_IDLE);
        return;
    }
    let Some(due) = app.gallery_memory.trim_due else {
        return;
    };
    if now >= due {
        app.gallery_memory.trim_due = None;
        trim_working_set();
        #[cfg(test)]
        {
            app.gallery_memory.trims += 1;
        }
    } else {
        ui.request_repaint_after(due - now);
    }
}

fn trim_working_set() {
    #[cfg(all(windows, not(test)))]
    {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn SetProcessWorkingSetSize(
                process: *mut c_void,
                minimum: usize,
                maximum: usize,
            ) -> i32;
        }
        // SAFETY: 当前进程伪句柄；(-1, -1) 按 Win32 约定尽可能回收工作集页。
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    use std::path::PathBuf;
    use std::time::Instant;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-memory-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        root
    }

    fn wait_cached(harness: &mut Harness<crate::app::App>) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            harness.frame();
            if harness.app.gallery_thumbs.borrow().cached_docs() > 0 {
                break;
            }
            assert!(Instant::now() < deadline, "thumbnail prefetch must finish");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn leaving_gallery_clears_thumbs_and_trims_only_after_idle() {
        let root = temp_root("trim");
        std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
        let mut harness = Harness::with(
            Setup::new()
                .size(1000, 700)
                .fonts(crate::preview::fonts::document_fonts()),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        wait_cached(&mut harness);
        assert!(harness.app.gallery_memory.trim_due.is_none());

        harness.click(Role::Button, "回到主页");
        harness.settle();
        assert_eq!(
            harness.app.gallery_thumbs.borrow().cached_docs(),
            0,
            "leaving the gallery drops thumbnail caches"
        );
        assert!(
            harness.app.gallery_memory.trim_due.is_some(),
            "leaving the gallery arms the idle working-set trim"
        );
        assert_eq!(harness.app.gallery_memory.trims, 0);

        // 离宫格后先经过 1s：不提前触发。
        harness.frame();
        harness.advance(Duration::from_millis(1000));
        assert_eq!(harness.app.gallery_memory.trims, 0);
        assert!(harness.app.gallery_memory.trim_due.is_some());

        // 满 2.5s：触发一次，之后不重复。
        harness.advance(TRIM_IDLE - Duration::from_millis(1000));
        assert_eq!(harness.app.gallery_memory.trims, 1);
        assert!(harness.app.gallery_memory.trim_due.is_none());
        harness.advance(TRIM_IDLE * 2);
        assert_eq!(harness.app.gallery_memory.trims, 1);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn leaving_document_view_releases_editing_session_and_source_layout() {
        let root = temp_root("doc-release");
        let path = root.join("a.md");
        std::fs::write(&path, "# A\n\nbody\n").unwrap();
        let mut harness = Harness::with(
            Setup::new()
                .size(1000, 700)
                .fonts(crate::preview::fonts::document_fonts()),
            crate::boot::offscreen("empty", None, None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.open_document(path);
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            harness.frame();
            if harness.app.rich_editor.editor.is_some() {
                break;
            }
            assert!(Instant::now() < deadline, "document did not load");
            std::thread::sleep(Duration::from_millis(2));
        }
        harness.app.rich_editor.synced_text = "stale editing session".into();
        harness.app.set_layout(crate::app::Layout::Source);
        harness.frame();
        assert!(
            harness.app.source_editor.layout.is_some(),
            "source page builds the line layout"
        );
        harness.click(Role::Button, "回到主页");
        harness.settle();
        assert!(
            harness.app.rich_editor.synced_text.is_empty(),
            "leaving the document page drops the editing session"
        );
        assert!(
            harness.app.source_editor.layout.is_none(),
            "leaving the document page drops the source line layout"
        );
        assert!(
            harness.app.document_path.is_some(),
            "document model stays loaded for an instant return"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn reopening_same_document_from_gallery_still_renders_preview() {
        let root = temp_root("same-doc-reopen");
        let sub = root.join("sub");
        std::fs::create_dir_all(&sub).expect("mkdir");
        let doc = sub.join("one.md");
        std::fs::write(&doc, "# One\n\nbody text\n").expect("write");
        let mut harness = Harness::with(
            Setup::new()
                .size(1000, 700)
                .fonts(crate::preview::fonts::document_fonts()),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);

        // 从宫格打开当前目录下的一篇文档。
        crate::gallery::open(&mut harness.app, sub.clone());
        harness.frame();
        crate::gallery::activate_item(&mut harness.app, false, doc.clone());
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            harness.frame();
            if harness.app.units_ready
                && harness.app.rich_editor.editor.is_some()
                && harness.app.base_reading.last_layout().is_some()
            {
                break;
            }
            assert!(Instant::now() < deadline, "document did not load");
            std::thread::sleep(Duration::from_millis(2));
        }

        // 点面包屑回到目录（离开文档页触发工作集回收）。
        crate::gallery::open(&mut harness.app, sub.clone());
        harness.frame();
        assert!(
            harness.app.rich_editor.editor.is_some(),
            "leaving the document page keeps the live document model for preview"
        );

        // 再点同一文档（open_document 同路径短路）：预览必须正常排版，不能是骨架白屏。
        crate::gallery::activate_item(&mut harness.app, false, doc.clone());
        harness.frame();
        assert!(matches!(
            harness.app.document,
            crate::workspace::document::Document::Loaded { .. }
        ));
        assert!(
            harness.app.base_reading.last_layout().is_some(),
            "reopened same document must render in the preview"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reentering_gallery_cancels_pending_trim() {
        let root = temp_root("cancel");
        std::fs::write(root.join("a.md"), "# A\n").expect("write");
        let mut harness = Harness::with(
            Setup::new()
                .size(1000, 700)
                .fonts(crate::preview::fonts::document_fonts()),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.click(Role::Button, "回到主页");
        harness.settle();
        assert!(harness.app.gallery_memory.trim_due.is_some());

        crate::gallery::open(&mut harness.app, root.clone());
        harness.frame();
        assert!(
            harness.app.gallery_memory.trim_due.is_none(),
            "re-entering the gallery cancels the pending trim"
        );
        harness.advance(TRIM_IDLE * 2);
        assert_eq!(harness.app.gallery_memory.trims, 0);
        std::fs::remove_dir_all(&root).ok();
    }
}
