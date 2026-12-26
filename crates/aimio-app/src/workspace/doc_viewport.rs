//! 文档视口唯一状态（Phase-23 I5）：预览/编辑/译文共用同一份滚动锚点与偏移，
//! 页面切换只传 `(BlockId, 块内偏移)`，由本帧基座排版换算目标偏移，不再各页存像素回退。

use aimio_markdown::document::BlockId;
use aimio_markdown::query;

use crate::md_base::LaidDoc;

/// 页面按待恢复状态应用滚动偏移的结果。
pub(crate) enum ViewportRestore {
    None,
    /// 新文档：回到顶部。
    Top,
    /// 锚点换算出的目标偏移（内容坐标，含页顶留白）。
    Offset(f32),
}

#[derive(Default)]
pub(crate) struct DocViewport {
    /// 上一帧滚动偏移（内容坐标，含页顶留白）。
    pub(crate) offset: f32,
    /// 上一帧视口顶锚点：视口顶可归属到的块与其块内偏移。
    pub(crate) anchor: Option<(BlockId, f32)>,
    /// 下一帧排版后要恢复到的锚点（页面切换/回焦/译文切换共用）。
    pub(crate) pending_anchor: Option<(BlockId, f32)>,
    /// 换文档后下一帧回到顶部。
    pub(crate) reset_top: bool,
}

impl DocViewport {
    /// 换文档/清文档：清全部视口状态并请求回到顶部。
    pub(crate) fn reset(&mut self) {
        *self = Self {
            reset_top: true,
            ..Self::default()
        };
    }

    /// 页面切换：把当前视口顶锚点登记为下一帧恢复目标。
    pub(crate) fn keep_anchor(&mut self) {
        self.reset_top = false;
        self.pending_anchor = self.anchor;
    }

    /// 本帧滚动容器读当前偏移。
    pub(crate) fn offset(&self) -> f32 {
        self.offset
    }

    /// 排版完成后消费待恢复标记，换算成滚动目标。
    pub(crate) fn take_restore(
        &mut self,
        laid: Option<&LaidDoc>,
        page_top: f32,
    ) -> ViewportRestore {
        if std::mem::take(&mut self.reset_top) {
            self.pending_anchor = None;
            return ViewportRestore::Top;
        }
        let Some((block, within)) = self.pending_anchor.take() else {
            return ViewportRestore::None;
        };
        laid.and_then(|laid| query::scroll_offset_for(laid, block, within))
            .map_or(ViewportRestore::None, |y| {
                ViewportRestore::Offset(page_top + y)
            })
    }

    /// 渲染后记录本帧偏移与锚点。
    pub(crate) fn record(&mut self, laid: &LaidDoc, offset: f32, page_top: f32) {
        self.offset = offset;
        self.anchor = query::scroll_anchor(laid, offset - page_top);
    }
}
