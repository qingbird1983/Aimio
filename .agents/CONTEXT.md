# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-217 修复审计 36 全部发现（6 Must + 14 Should + 全部 Nice，待所有者实机验收后重建安装版）** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Q-217 修复完成待验收（2026-12-26）**：按 [调研 36](../docs/design/research/36-ponytail-audit-2026-12-26.md) 6 Must + 14 Should + 全部 Nice 落地，明细见 CHANGELOG Q-217；全量测试 **1222 通过 0 失败 1 ignored**（基线 1182 → +40），fmt / clippy `-D warnings` / check-size / check-secrets 通过（check-size 常驻提醒 briefs/tmp）；待所有者实机验收后重建安装版（默认 0.1.0 不升）。
- **已验收封存链**：Q-194~198、Q-200~204、Phase-20 M1~M4、Phase-21、Q-211~216、Phase-22 一~二十轮（2026-12-26 验收，安装版 `dist\aimio-md-0.1.0-setup.exe` **8,328,582 B** / 2026-12-26 00:43:50）。Q-215（审计 35）与 Q-216 均已验收封存。
- **Phase-22 后续**：Block 4+ 示例按案例驱动下次续做（编辑页媒体块交互、链接 Ctrl+点击/气泡、行内只读源码卡、表外图标/页边 38 等已验收）。

## 上一轮完成了什么（Q-217）

- **Must**：`source_scan` UTF-8 字节切片 panic（改字节域比较）；多窗口会话统一由根 `App` 唯一注册表 + 共享 `DocWindowQueue`（全局递增 id、`ui_inner` 分派不重入 trait `ui`）；`forget_dir_cache_under` 清 `sidebar_loaded`/`expanded`；HTML 表格实体光标映射 `SourcePiece/Span.raw_len` 全链换算；导出覆盖原文保护统一路径判定（组件/`normalized_path_text`/`canonicalize`）；本地文件链接限文档目录内 + 安全扩展名白名单。
- **Should**：HTML 扫描器与语义层同忽略规则；路径归一统一（分隔符/`..`/大小写折叠 + app `path_norm`）；`move_block_to` 去重复段且原位不改选区；宽表横滚同步平移媒体槽与块级 chrome；表格多图换行与列宽合计；空渲染 HTML 块占位+源码入口；`source_scan` 跳注释/行内公式 + 线性扫描；只读源码卡收起不弹走光标；子窗口 `ui_waker` 注入；离开编辑页清远程 watch + `RemoteImages` 帧末收割释放 inflight；`Document::Loaded` 才允许解锁编辑；SSE `total_read` 按实际消费计；`gallery::same_path` 两缺失路径不再判等；宫格点击已开文档早退清 `suppress_sidebar_sync`。
- **Nice**：删休眠链接写回 API/枚举/i18n 键与死菜单「编辑图片…」；窄徽标按钮不左溢；源码卡静态排版/高亮缓存 + 窗口路径交互态增量重排；`debug_log` 惰性；启动同步运行时工作区归一；`pending_anchor` 切/清文档清理；`DirNode.dir_mtime_nanos` 纳秒精度 + `read_dir` 失败不持久化有效空节点；慢盘骨架；异常结束线程清在途允许重试；`bg_pool` 固定 4 worker 共享池；主窗口关闭后外部打开路由存活子窗口；删除 HTML `<img>` 清越界 `source_media`；选中链接文字可右键移除；子窗口转场位图层按窗口。
- **教训沉淀**：更新 `.agents/pitfalls/P-065-...md`（多窗口唯一注册表/`ui_inner`/waker/位图层/链接白名单）；新增 `P-066-utf8-byte-slicing-in-text-scanners.md`、`P-067-html-entity-display-length-vs-raw-length.md`。

## 下一步

1. **所有者实机验收 Q-217**（重点：`<`+中文段落不崩；子窗口再 Ctrl+点击独立会话/关窗确认；删目录同名重建侧栏有内容；HTML 表格 `&amp;` 后编辑不坏 raw；导出到自身被拦；恶意本地链接不执行；路径别名缓存命中；宽表横滚图片悬停；表格多图不重叠；注释/空 div HTML 块可见可改；只读卡收起光标不跳；远程图切换后正常加载；读失败页不进空编辑态）。验收通过后 `cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（0.1.0 不升）。
2. Phase-22 Block 4+ 示例继续（案例驱动）；既有 backlog：Q-201 统一浮层宿主、Q-205 动作注册表与 CLI 主命令、`settings-models.md` 草案收口等，见 roadmap §3。
3. 研究账本下一份 37（新的调研/审计按需立项）。

## 风险 / 待留意

- **后台化等待语义**：`DIR_LOAD_SYNC_WAIT`/`ROOTS_SYNC_WAIT`/`STORAGE_SYNC_WAIT` = 100ms（首帧短暂等待等效同步、超时骨架先行、后续帧收割回填）。
- **节点 v4 + nanos**：`DirNode.dir_mtime` 保留纳秒（`dir_mtime_nanos`，旧节点缺字段重读一次并落盘）；`read_dir` 失败的空节点无 mtime 不可命中/不可持久化。
- **路径归一唯一真源**：`aimio-translate::normalized_path_text`（剥 `\\?\`、`\\?\UNC\`→`\\`、`/`→`\`、折叠 `./..`、去尾分隔符、Windows Unicode 折叠）；`aimio-workspace` 的 `strip_path_prefix`/`same_path`/`workspace_root_for` 与 app `path_norm`（`path_eq`/`path_starts_with`/`relative_under`）同口径；译文域判定默认免费源回退 `FreeSource::ALL[0]`。
- **多窗口**：根 `App` 唯一 `sessions` + 共享 `DocWindowQueue`；子会话不自建窗口、不重入 trait `ui`（走 `ui_inner`）；子会话不写配置/最近打开；`paint_window` 决定位图层。
- **本地链接安全**：`LocalFile` 仅文档目录内 + 安全扩展名白名单（pdf/图片/纯文本等），`..`/UNC/绝对路径/百分号逃逸与可执行/脚本/快捷方式 `Ignored`；`open_in_default_app` 仅消费通过 `open_target` 的路径。
- **源码卡与缓存**：`SourceCardCache` 缓存静态排版/高亮，动画帧只裁剪/平移；`BlockUiState.source_reveal` 仍在 `BlockUiState`（进 `BlockCacheKey`）但窗口路径交互态变化只重排受影响块并更新骨架 `ui` 签名。
- **HTML 实体映射**：`SourcePiece/Span.raw_len` 全链使用；映射层不产生实体内部光标；源码编辑器直接逐字节编辑仍按字符边界（`source_insert` 未加实体拒绝）。
- **`bg_pool`**：固定 4 worker 共用目录读盘/文件夹摘要；挂起的 SMB `read_dir` 长时间阻塞会占住 worker 使其余任务排队（线程不可中断）。
- `InputAssistHit` enum（`Plan{Box<EditPlan>,…}`/`Selection(DocSelection)`）；`REMOTE_INFLIGHT_LIMIT=8`；宫格文件夹卡「N 项」= 当前层直接支持格式文件数（Q-216）。
- 历史风险簿条目仍然有效：`LayoutCache` 复用签名依赖 `Block::origin_hash` 不变量、动效守卫白名单 4 文件、check-size 的 briefs/tmp 提醒、并行 flake 三例（`gallery_breadcrumb_back_plays_exit_transition` 等）。
