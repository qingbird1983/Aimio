//! 文档会话的缓存作用域与缓存文件路径（App 侧薄适配；规则本体在
//! `aimio-workspace::document`）。

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::workspace::document::cache_dir_for;

impl App {
    /// 缓存作用域:免费源/模型作用域规则在 `aimio-workspace::document::cache_scope`。
    pub(crate) fn cache_scope(&self) -> String {
        let env_model = std::env::var(aimio_translate::ENV_MODEL)
            .ok()
            .filter(|value| !value.is_empty());
        aimio_workspace::cache_scope(&self.config, self.mock, env_model.as_deref())
    }

    /// 迁移前的旧作用域,只读回退(规则在 `aimio-workspace::document::legacy_cache_scopes`)。
    pub(crate) fn legacy_cache_scopes(&self) -> Vec<String> {
        aimio_workspace::legacy_cache_scopes(&self.config, self.mock)
    }

    /// 按当前翻译引擎 / 模型重设缓存作用域(启动、切文档、切换配置后调用)。
    pub(crate) fn apply_cache_scope(&mut self) {
        self.cache.set_scope(self.cache_scope());
        self.cache.set_fallback_scopes(self.legacy_cache_scopes());
    }

    /// 当前翻译引擎的缓存域（免费源 / 大模型）。
    pub(crate) fn translation_domain(&self) -> aimio_workspace::TranslationDomain {
        aimio_workspace::translation_domain(&self.config, self.mock)
    }

    /// 文档在当前工作区与引擎域下的译文缓存文件路径。
    pub(crate) fn translation_cache_file(&self, path: &Path) -> PathBuf {
        aimio_workspace::translation_cache_path(
            &cache_dir_for(path),
            path,
            &self.workspaces,
            self.translation_domain(),
        )
    }
}
