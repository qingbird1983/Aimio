# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-12（会话主题：**Q-074 缩放链路 → 像素对账打脸 → Q-075 预览快照管线（ADR-0013）落地**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。最新发布仍为 `v0.1.3`（2026-12-09）。
- **看板**：§1.1 完成 Q-074 ✅（缩放链路）+ Q-075 ✅（快照管线，ADR-0013）；Backlog +1 条
  （快照生成期主窗最小化露出）、轻量决策 +1（2026-12-12）、风险簿 9 条。**全部已提交**。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、v0.1.3 三项不变；新增：暗色主题下的
  快照观感（快照亮暗分键，切主题后需重开目录触发重生成）。
- **安装包**：`dist/aimio-0.1.3-setup.exe` 已随 Q-075 重出（本地构建未发布）。

## 本轮主线（为什么从「缩放链路」转向「快照管线」）

- **Q-074（文本微缩链路）**：停剥图、挂预览同源图片插件链、`RenderEnv`/`document_style`/
  `document_extensions` 三处单源、SVG 按内容嗅探——全部仍有效，但现在**降级为快照未生成时的
  兜底**（visual-baseline §6 保留）。
- 所有者两轮复测抓出比例问题（SVG 尺寸嗅探缺失、贴图比例仍不对），并指出根本问题：
  「渲染出的任何内容都必须经过链路，不逐语法打补丁」；随后提出**栅格化快照方案**
  （宫格卡片贴文档第一页的照片，内容变动后台静默重生成）→ ADR-0013 定案落地。
- 所有者明确要求**像素对账验收**（不许目测）→ 本轮建立了 `tmp/measure.ps1` 像素测量脚手架
  （PowerShell LockBits 扫指定色 bbox），对账数字见 roadmap Q-075 行。

## Q-075 快照管线（本轮核心交付）

- **原理**：辅助渲染窗（卡片 2× 尺寸、无 chrome、与预览同一条 TextView 管线）装载文档前缀，
  双帧稳定后 `PrintWindow(PW_RENDERFULLCONTENT)` 抓客户区存 PNG（`cache/thumbs/<fnv64>-{l|d}.png`）；
  宫格扫描按内容哈希比对贴图，缺失入队后台静默生成（保存文档也会重新入队）；
  快照窗 `HWND_BOTTOM` 置底 + 对齐主窗中心被完全遮挡（用户无感）。
- **关键坑**：快照窗必须 `set_window_title("Aimio Snapshot")`——EnumWindows 按 pid+标题定位
  HWND，没标题就找不到窗（首轮真机抓瞎的原因）；`img()` 贴图必须传
  `ImageSource::from(PathBuf)`，传字符串会走资产 URI 加载失败显示空白；
  `PrintWindow` 在 windows-sys 0.59 里归在 `Win32_Storage_Xps` feature。
- **像素对账**（CUA 截图 factor 0.904，全 1× 渲染环境）：预览↔快照 404 徽章 101.8↔101px、
  H2 字形 19.9↔20px、绿段 48.7↔51px（≤4% 边界差）= 同源渲染验证；贴图缩放 0.416 ≈ 预期
  0.431（卡片内容区 224 / 快照 520）。三环闭环。

## 下一步

1. v0.2.0 立项空位；「文档渲染细节补完」可并入（快照方案下大部分文本微缩细节不再紧迫）。
2. **快照缓存总量控制**（LRU/上限）与「主窗最小化暂停泵」在 backlog，出现实际困扰再做。
3. 文档债：`pages.md`、README 滞后；`briefs/` 89>30（check-size 阻断项，待所有者清理）；
   `tmp/` 的测量脚本（measure.ps1 / spike-printwindow.ps1）与截图样本留在本地供复用。

## 坑与注意（新增标 ◆）

- ◆ **像素对账是验收标准，不是可选动作**（所有者明令）：UI 尺寸类交付必须「预览截图 → 按系数
  计算预期像素 → 实测比对」，目测一律不算数。脚手架：`tmp/measure.ps1 <png> <x0 y0 x1 y1 R G B tol>`。
- ◆ **gpui（本环境）全按 1× 渲染**：px 即物理像素；CUA 截图 factor ≈0.904（1416 物理→1280 截图），
  CUA bounds 是逻辑（物理/2.016）。测量前先校准 factor（用已知 pt 的元素反推）。
- ◆ **gpui 离屏渲染不可用**：Windows `render_to_image` 被 test-support 锁死且 pub(crate)；
  headless 无文本系统；隐藏窗口无 DWM 表面抓不到——快照只能走「可见窗 + 遮挡 + PrintWindow」。
- ◆ **PrintWindow 归属**：windows-sys 0.59 里在 `Win32_Storage_Xps`（不是 Gdi/WAM）。
- ◆ **gpui img 的源类型**：`ImageSource::from(PathBuf)` = 文件系统；字符串 = 资产 URI（加载失败
  显示空白）。贴本地文件一律 PathBuf。
- ◆ **后台泵类模块的定位锚点要先建**：快照窗标题、refresh weak、队列代数——窗没标题时
  EnumWindows 找不到，整个管线静默失败（错误被吞）。后台失败要留诊断口子。
- 旧坑仍有效：gpui 默认 NullHttpClient、图片缓存记住失败态、渲染链禁 `entity.read(cx)`、
  flush 挂全局入口（P-032）、SVG 按内容嗅探（P-031 追加）、TextView `with_*` 整体替换、
  compat/base 两个 TextView 的 `.style()` 类型不同、闭包 move、release 构建与 CUA 按 pid 绑定。
