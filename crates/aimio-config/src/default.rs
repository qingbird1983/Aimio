//! `Config` 默认值（自 `lib.rs` 拆出守体量）。

use std::collections::BTreeMap;

use crate::{
    BodyWidth, Config, DefaultLayout, DefaultTranslation, DisplaySettings, FORMAT_VERSION,
    Features, GallerySettings, LocaleChoice, OutlineSide, ProxySettings, RAIL_OPACITY_DEFAULT,
    READING_FONT_SIZE_DEFAULT, READING_LINE_HEIGHT_DEFAULT, READING_PARAGRAPH_SPACING_DEFAULT,
    SIDEBAR_WIDTH_DEFAULT, SourceExpandKind, Startup, Theme, UpdateSettings,
};

impl Default for Config {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            theme: Theme::default(),
            language: LocaleChoice::default(),
            providers: Vec::new(),
            features: Features::default(),
            workspaces: Vec::new(),
            workspace_colors: BTreeMap::new(),
            recent: Vec::new(),
            recent_workspaces: Vec::new(),
            startup: Startup::default(),
            rail_glass: true,
            rail_opacity: RAIL_OPACITY_DEFAULT,
            default_layout: DefaultLayout::default(),
            default_translation: DefaultTranslation::default(),
            body_width: BodyWidth::default(),
            reading_font_size: READING_FONT_SIZE_DEFAULT,
            reading_line_height: READING_LINE_HEIGHT_DEFAULT,
            reading_paragraph_spacing: READING_PARAGRAPH_SPACING_DEFAULT,
            reading_font: None,
            reading_code_font: None,
            sidebar_width: SIDEBAR_WIDTH_DEFAULT,
            outline_side: OutlineSide::default(),
            shortcuts: BTreeMap::new(),
            opened_file_hides_sidebar: true,
            scroll_sync: None,
            updates: UpdateSettings::default(),
            proxy: ProxySettings::default(),
            show_status_bar: false,
            show_markup: false,
            editor_expand_kinds: SourceExpandKind::ALL.to_vec(),
            input_assist: true,
            reduce_motion: false,
            display: DisplaySettings::default(),
            gallery: GallerySettings::default(),
        }
    }
}
