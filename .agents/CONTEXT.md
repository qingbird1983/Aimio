# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-024 宫格缩略图探针**；看板除 Q-018 待实装外全绿）

## 当前状态（对照 roadmap 看板）

- **Q-024 ✅**：探针完成，路线裁决——`TextView` + 0.28 字号 + 8KB 前缀，**每行 4 卡必须包成独立实体
  用 `AnyView::cached`**。不缓存时 8KB P95 44ms（超预算），缓存后 8.5ms。
- **Q-018 进行中（待实装）**：文档库宫格。设计、实测数据、导航与实装拆分全在
  `docs/design/plans/phase-2-gallery.md`（视觉重做原 §4 已改为指针）。
- Q-023 代码与门禁已收口，**真机三项待所有者验证**：stall 段超时进失败列表、
  设置页滑块一次手势只写一次盘、关窗重开译文缓存仍在。
- 视觉等级：本轮是性能探针 + 0.28 缩略截图，无正式视觉实现。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **Q-024 探针**（可复验，`crates/loommd-app/examples/gallery_probe.rs`，不入发布产物）：
  - 20 卡 × 4 列、卡 260×312、0.28 字号、程序化滚动 180 帧，release 实测：
    - 不缓存（每帧重建元素）：2/4/8KB 前缀 P95 = 17.0 / 31.8 / 44.1 ms，全部超 16.7ms；
    - 行级 `AnyView::cached`：P95 = 5.1 / 5.9 / 8.5 ms，0~1 帧超预算。
  - 结论：**「TextView 实时排版」只有在行实体缓存下才成立**；8KB 是填满 260×312 卡片的最小量级
    （4KB 只到 2/3）。`AnyView::cached` 只在实体 `notify` 时重渲染，滚动直接复用上一帧。
- **`xtask gallery-bench`** 入库：前缀解析成本 4/8/16KB = 2.8 / 5.3 / 12.6 ms（`cargo xtask` 走 release）。
  20 卡后台解析 ≈ 106ms 首屏，不占 UI 帧。
- **0.28 视觉截图确认**（`tmp/gallery-probe.png`，不入库）：标题 / 正文 / 表格 / 代码块均可辨，
  与 quiet-md 缩略观感一致；四列铺开正常。
- **设计文档拆篇**：Q-018 全部设计移入 `phase-2-gallery.md`（探针数据、几何公式、导航、实装清单），
  视觉重做 §4 留指针——两篇都在 300 行预算内。
- 看板：Q-024 结单、Q-018 交付形态更新；决策日志 Q-024 结论 1 行（难逆转 = 是）。

## 验收证据（分级，不混用）

- **passed（真机 release 实测）**：探针帧耗（见上表）、构造 20 卡 0.4ms、0.28 截图。
- **passed（门禁四连）**：fmt、clippy `--all-targets -D warnings`、test 126 个全过（新增 take_chars 单测 1）、
  `cargo check --workspace --all-targets` 隐含在 clippy 里。
- **not run**：Q-023 真机三项仍待所有者；Q-018 实装后的真实工作区滚动（40+ 卡）未测——探针样本 20 卡。
- 注意：`cargo xtask` alias 固定 release；直接 `cargo run -p xtask` 是 dev（数字会偏高）。
  Windows 上 bash 不在 PATH，`check-size` / `check-secrets` 用 `C:\Program Files\Git\bin\bash.exe`。

## 下一步（按优先级，注明阻塞项）

1. **Q-018 实装**（无阻塞）：
   - 先写 `gallery_geometry.rs` 纯函数 + 单测（1440/1180 列数分层、卡高 1.2、`avail` 公式）；
   - `gallery_thumb.rs`：读 8KB 前缀（UTF-8 边界）+ 每行 `Entity` + `AnyView::cached`，
     列宽变化 notify 行实体；
   - `gallery.rs`：`MainView::Gallery`、面包屑、文档卡 / 文件夹卡；侧栏名称区进宫格、箭头管折叠；
     顶栏 `layout-grid` / `file-text` 切换；
   - 自验：公式单测 + 真实工作区点进 / 返回 + HUD 滚动 P95 + 窗口缩放列数。
2. **所有者真机验证 Q-023 三项**（无阻塞，可顺带做）。
3. 可选（均有触发条件，不主动做）：缓存淘汰、流式进度、DPAPI、导出确认、列表视图。

## 坑与注意（本轮新增）

- **`AnyView::cached` 是宫格滚动达标的必要条件**，不是优化项：不缓存时 4 张可见卡每帧全量重排。
  凡滚动中内容不变的行都该包成实体缓存；窗口宽度变化要 `notify` 让缓存失效。
- 缩略前缀按**字节**截 8KB 时必须回退到 UTF-8 字符边界（中文 3 字节会被切开，探针第一版就 panic）。
- 探针的 `v_virtual_list` 每行必须显式 `.w(px(4 × 260 + 3 × 16))`；默认交叉轴按 min-content 测量，
  只渲染第一列（第一版截图只有一列）。
