//! `App` 的启动组装（`App::new`；自 `app.rs` 拆出守 600 行，审计 28·13）。
//!
//! cpui 是 immediate-mode：构造器只是把平铺字段一次性初始化；boot.rs 构建完
//! 配置与引擎后调用，窗口打开后首帧前触发一次启动恢复。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use aimio_config::Config;
use aimio_translate::{CancelToken, OrderedCommitter, TranslationCache, TranslationProvider};

use crate::workspace::document::{self, Document};

use super::{App, MainView};

impl App {
    /// 启动组装:boot.rs 构建完配置与引擎后调用;窗口打开后首帧前触发一次启动恢复。
    pub(crate) fn new(
        startup_path: Option<PathBuf>,
        mock: bool,
        config: Config,
        config_file: Option<PathBuf>,
        config_error: Option<document::ConfigFailure>,
        provider: Option<Arc<dyn TranslationProvider>>,
    ) -> Self {
        // 单元测试进程共享全局 i18n/快照状态：固定中文，避免 CI 系统语言（en-US）
        // 或并行测试互相改写全局语言导致界面与断言不一致。
        let locale = if cfg!(test) {
            aimio_i18n::set_locale(aimio_i18n::Locale::ZhCn);
            aimio_i18n::Locale::ZhCn
        } else {
            crate::i18n::apply(config.language)
        };
        let side_by_side =
            config.default_translation == aimio_config::DefaultTranslation::SideBySide;
        let workspaces: Vec<PathBuf> = config
            .workspaces
            .iter()
            .map(std::path::PathBuf::from)
            .collect();
        let active_workspace = workspaces.first().cloned();
        let dirty = false;
        let loaded_mtime = None;
        let layout = config.default_layout.into();
        let sidebar_width = config.sidebar_width as f32;
        Self {
            startup_path,
            startup_done: false,
            offscreen_translation: None,
            offscreen_unlock: false,
            debug_translate: false,
            mock,
            config,
            config_file,
            config_error,
            locale,
            provider,
            engine_fingerprint: None,
            document: Document::None,
            document_path: None,
            text: aimio_editor::TextDoc::default(),
            saved_text: String::new(),
            dirty,
            loaded_mtime,
            unsaved: None,
            dialogs: Default::default(),
            menu: Default::default(),
            prompt: None,
            main_view: MainView::default(),
            active_section: crate::workspace::section::SectionId::Home,
            library_roots: false,
            library_expanded: false,
            workspace_detail: None,
            history: Default::default(),
            sidebar_reveal: None,
            settings_return: MainView::Document,
            settings_nav_width: aimio_config::SIDEBAR_WIDTH_DEFAULT as f32,
            gallery_stack: Vec::new(),
            gallery_scroll_reset: false,
            gallery_thumbs: Default::default(),
            gallery_cards: None,
            gallery_rows: None,
            gallery_roots: None,
            gallery_scroll: 0.,
            gallery_access_dirty_at: None,
            gallery_layout: Default::default(),
            gallery_folder_summaries: Default::default(),
            sidebar_wants: Default::default(),
            dir_load: None,
            roots_load: None,
            scan_epoch: 0,
            transition: crate::gallery::transition::State::default(),
            gallery_memory: crate::gallery::memory::State::default(),
            settings_section: crate::settings::Section::default(),
            settings_add_open: false,
            settings_add_filter: String::new(),
            shortcut_capture: None,
            shortcut_query: String::new(),
            quick_open_open: false,
            quick_open_query: String::new(),
            quick_open_selected: 0,
            quick_open_scroll: 0.,
            quick_open_dirty: false,
            quick_open_entries: Vec::new(),
            quick_open_entries_gen: u64::MAX,
            quick_open_entries_workspaces: usize::MAX,
            quick_open_hits: Vec::new(),
            quick_open_truncated: false,
            quick_open_group: false,
            quick_open_cache_query: String::new(),
            catalog: aimio_translate::Catalog::default(),
            catalog_loaded: false,
            catalog_loading: false,
            catalog_error: None,
            probe_rx: None,
            catalog_rx: None,
            proxy_ui: Default::default(),
            storage: Default::default(),
            update_ui: Default::default(),
            find: crate::editor::find_replace::FindState::default(),
            editor_response: None,
            source_editor: crate::editor::model::EditorState::default(),
            editor_was_focused: false,
            viewer: None,
            viewer_rx: None,
            source: String::new(),
            source_counts: (0, 0),
            base_reading: {
                let mut reading = crate::workspace::reading_base::ReadingBase::default();
                reading.set_deferred_images(true);
                reading
            },
            local_images: Default::default(),
            ui_waker: None,
            edit_on_load: None,
            draft_new: false,
            footnote_index: std::rc::Rc::new(
                aimio_markdown::semantic::footnote::FootnoteIndex::default(),
            ),
            translation_projection: None,
            translation_revision: 0,
            translation_side_by_side: side_by_side,
            image_base: PathBuf::new(),
            wiki_links: Default::default(),
            source_dirty_at: None,
            editor_mutated: false,
            debounce_rev_seen: 0,
            units: Vec::new(),
            block_ranges: Vec::new(),
            outline: Vec::new(),
            outline_blocks: Vec::new(),
            outline_titles: Vec::new(),
            outline_titles_dirty: false,
            outline_open: false,
            outline_active: None,
            outline_target: None,
            pending_anchor: None,
            pending_bridge: Vec::new(),
            outline_tops: Vec::new(),
            units_ready: true,
            units_generation: 0,
            parse_rx: None,
            parse_pending: false,
            parse_token: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            document_generation: 0,
            load_rx: None,
            selection_rx: None,
            selection_cancel: None,
            cache: TranslationCache::new(),
            cache_file: None,
            translation_on: false,
            running: false,
            progress: None,
            streamed: Arc::new(AtomicUsize::new(0)),
            failures: Vec::new(),
            cancel: CancelToken::new(),
            commit_queue: OrderedCommitter::new(),
            stream_units: BTreeMap::new(),
            stream_drawn: 0,
            translate_rx: None,
            visible_blocks: None,
            pumped_window: None,
            last_export: None,
            last_cache_save: None,
            export_overwrite: None,
            settings_edit: None,
            clear_cache_confirm: false,
            layout,
            page_locked: true,
            doc_windows: Default::default(),
            paint_window: None,
            suppress_sidebar_sync: false,
            rich_editor: Default::default(),
            display: Default::default(),
            split_pane: 620.,
            workspaces,
            active_workspace,
            scanned: Vec::new(),
            dir_cache: std::collections::HashMap::new(),
            dir_cache_used: std::collections::HashMap::new(),
            dir_cache_clock: 0,
            sidebar_loaded: std::collections::HashSet::new(),
            full_scan_done: false,
            visibility: Default::default(),
            expanded: BTreeSet::new(),
            sidebar_selected: None,
            sidebar_open: true,
            sidebar_width,
            sidebar_auto_hidden: false,
            scan_generation: 0,
            scan_rx: None,
            scan_pending: false,
            scan_full: false,
            sidebar_width_changed_at: None,
            reading_changed_at: None,
            font_prefs: crate::settings::fonts::FontPrefs::default(),
            sidebar_dragging: false,
            message: None,
            viewport: Default::default(),
            translate_base: Default::default(),
            reading_style_key: None,
            pending_open_edit: false,
            gifs: aimio_markdown::media::image::GifPlayer::default(),
            remote_images: crate::md_base::remote::RemoteImages::default(),
            lightbox: crate::preview::lightbox::Lightbox::default(),
            preview_image_copy: None,
            preview_image_save: None,
            pending_image_save: None,
            home_recent_cache: Default::default(),
            trail_cache: None,
            jump_row: None,
            scroll_jump: None,
            reading_scroll_response: None,
            outline_reveal: false,
            outline_follow: None,
            scroll_sync_anchor: crate::workspace::scroll_sync::ScrollSyncAnchor::default(),
            source_scroll_offset: 0.0,
            source_scroll_byte: None,
        }
    }
}
