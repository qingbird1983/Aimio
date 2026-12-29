# 42-PDF 内容查看渲染方案评估（Phase-28 拆出的下一轮独立评估）

- 状态：定稿（2026-12-29 所有者已阅，裁决「先记录着，向后缓一缓」——立项按所有者安排启动；本轮不动任何代码）
- 日期：2026-12-29
- 关联：[ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)（首轮仅文本类 + 图片类，PDF 拆下一轮）·
  [roadmap](../roadmap/00-roadmap.md) §3.1 PDF 条目 · Phase-28 [方案](../plans/phase-28-multi-format-viewing.md) /
  [设计稿](../specs/phase-28/00-multi-format-viewing.md) · [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md)（自建优先最小依赖）·
  [ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md)（resvg 后台光栅先例）· ADR-0016（UI 零纯逻辑）
- 何时读：PDF 查看立项（若批）写 Phase 方案/设计稿时；或所有者看完本报告做立项裁决时。
- 方法：只读调研。参照实现：Winc `winc-preview/src/pdf/`（GPL-3.0，**只读思路禁抄代码**）——
  Windows 线 `win.rs`（Windows.Data.Pdf）+ macOS 线（CoreGraphics）+ Linux 线（poppler，可选编译）；
  本仓现状：`aimio-workspace::viewer`（document_kind / 图片·文本只读加载）、`aimio-platform`
  （手写 kernel32 FFI、零外部依赖）、Cargo.toml 依赖表。

## 1. 背景

Phase-28（2026-12-29 验收）只开放文本类 + 图片类，PDF 明确拆出：「下一轮独立评估系统 PDF 渲染器与依赖
（Winc/plinth 参照：`Windows.Data.Pdf` 需引入 `windows` 依赖）」。本报告补齐该评估。

Aimio 现状对 PDF 的能力：目录/宫格不显示（未开放格式不扫描不显示，ADR-0025）；编辑页 Ctrl+点击 PDF
走「其它本地文件 → 系统默认程序」打开（Phase-22 十一轮）。PDF 内嵌查看是纯增量能力。

## 2. 候选方案对比

| 方案 | 渲染质量/性能 | 分发成本 | 依赖与许可 | 结论 |
|---|---|---|---|---|
| **A. `Windows.Data.Pdf`**（Winc Windows 线） | 系统级渲染引擎；实测 1075px 宽页 110~150ms/页（Winc 实测，Ryzen 5900X，BMP 中转） | **零**（系统组件，Win10 起自带，无 DLL 分发） | `windows` crate 0.62（Microsoft 官方第一方，MIT/Apache-2.0），features 只开 `Data_Pdf` + `Graphics_Imaging` + `Storage` + `Storage_Streams` + `Foundation` + `std` | **推荐**。目标平台即 Windows，零分发、第一方维护 |
| B. PDFium（`pdfium-render` 绑定） | 业界级（Chrome 同款），快且稳 | **需分发 `pdfium.dll` ~4-7MB**（当前安装包 8.5MB，近乎翻倍）；静态链接构建复杂 | pdfium-render（Apache-2.0/MIT）+ PDFium 本体 BSD-3 | 不推荐：体积成本与本仓轻量哲学冲突；跨平台优势对本仓无意义 |
| C. MuPDF | 好 | 需分发 C 库 | **AGPL——传染，不可用** | 排除 |
| D. poppler | 好 | 需分发 C 库 | **GPL——传染，不可用** | 排除 |
| E. 纯 Rust 渲染器 | 无成熟可用的纯 Rust PDF **渲染**器（`pdf` crate 只解析不渲染） | — | — | 不可行（ADR-0020 的自建边界到此为止：PDF 渲染复杂度远超自建合理范围） |
| F. 维持外部打开（现状） | — | 零 | 零 | 已有兜底；不满足「内嵌查看」诉求，作为 PDF 渲染失败/未开放时的既有路径保留 |

## 3. 推荐方案 A 的机制要点（Winc 实证，只读思路）

- **打开**：`StorageFile::GetFileFromPathAsync` → `PdfDocument::LoadFromFileAsync`；密码 PDF 用
  `IsPasswordProtected` 前置检测（拒绝打开并给专属文案）；`PageCount` + 逐页 `GetPage(n).Size()`
  读各页 DIP 尺寸（已按裁切框与旋转换算成显示方向）。
- **渲染**：`PdfPageRenderOptions` 设目标宽高 + **BMP 编码器**（默认 PNG 要压缩再解压，Winc 实测慢
  ~40%）→ `RenderToStreamAsync` 输出编码图片流 → WIC `BitmapDecoder` + `BitmapTransform`（Fant）
  缩回请求尺寸 → 不预乘 RGBA 像素。**系统输出尺寸可能与请求差一两个像素**，必须解码后缩放归一。
- **线程模型**：WinRT 异步接口在**渲染线程上阻塞 `join`**，首次调用时 `windows-core` 为该线程初始化
  MTA——与本仓「`std::thread` + `mpsc` + `ui.waker()`」后台模式（cpui 官方后台模式）**直接兼容**，
  与 resvg SVG 光栅（ADR-0021）同一管线形态：后台线程光栅成位图 → 交官方 `ui.image` 显示。
- **懒渲染策略**（Winc preview 行为，立项后按需取用）：只请求视口内 ± 半屏的页，离视口中线近的先渲染；
  未渲染页先显示缩略图/白底占位；缩放/换文件后旧位图缩放显示到新位图就绪。
- **位图像素对齐**：绘制位置/大小取整到物理像素，避免插值模糊（Winc `snap` 做法）。

## 4. 依赖成本评估

- `windows = { version = "0.62", default-features = false, features = ["std", "Data_Pdf",
  "Foundation", "Graphics_Imaging", "Storage", "Storage_Streams"] }`（对齐 Winc features 口径）。
- 第一方官方维护、MIT/Apache-2.0 双许可，无分发负担；仅 `cfg(windows)` target 引入（本仓产物只有
  Windows 安装包，CI 亦 Windows）。
- 与 ADR-0020（自建优先最小依赖）的关系：WinRT API 无法像 kernel32 那样少量手写 FFI 解决
  （activation factory / metadata 机制复杂），`windows` crate 是官方唯一正解；features 关闭 default
  控制编译增量。代价可接受，属「官方现成机制优先」而非引第三方实现。
- 本仓现状零 windows 依赖（`aimio-platform` 手写 FFI）——引入后该 crate 依赖登记须入
  `THIRD-PARTY-NOTICES.md` 与依赖文档。

## 5. 架构对接（按红线预判）

- **后端归属（ADR-0016）**：PDF 打开/渲染/页模型纯逻辑归后端——体量小先入 `aimio-workspace::viewer`
  域（与 `document_kind`/图片·文本加载同域），新增 `load_pdf_*` 入口；`windows` 依赖挂
  `[target.'cfg(windows)'.dependencies]`。若立项后实现体量超预期再评估独立 `aimio-pdf` crate。
- **格式分类**：`DocumentKind` 增 PDF 类（配置值沿用 Phase-28 类别建模口径或新增 `pdf` 值——立项后
  设计稿定）；设置 › 显示弹窗文档类列表加 PDF 勾选项；**默认不勾选**（全新与旧配置同 Phase-28 口径）。
- **查看形态（MVP 建议）**：复用 Phase-28 只读查看器骨架——PDF 只读查看页：多页连续滚动（按页尺寸
  布局）+ 视口懒渲染 + 占位底色；Ctrl+点击既有外部打开路径保留。缩略图栏 / 缩放 / 深色重着色
  （Winc 高级能力）**不进 MVP**，按需另立。
- **红线核对**：零 UI（viewer 域）；网络不涉入；HTTP 不涉入；分层不破坏（`aimio-markdown` 不动）。

## 6. 风险与边界

| 风险 | 等级 | 对策 |
|---|---|---|
| `Windows.Data.Pdf` 仅 Win10+ 自带 | 低 | 本仓定位 Windows 桌面应用（installer/CI 均 Windows）；Win10 2015 起即有该组件 |
| 每页渲染 110~150ms（Winc 实测量级） | 中 | 后台线程 + 视口懒渲染 + 占位兜底（骨架先行，规范 12）；不进 UI 帧 |
| 输出尺寸与请求差一两个像素 | 低 | 解码后按请求尺寸缩放归一（Winc 做法），调用方按归一尺寸布局 |
| 密码/损坏 PDF | 低 | 密码前置检测专属文案；打开/渲染失败原因归一 i18n（两个 key 量级） |
| 加密文档字节路径（剪贴板/内存打开） | — | MVP 只支持路径打开；内存流打开机制存在（Winc 有），按需再加 |
| 大文档页数多 | 中 | 页尺寸列表一次读出（轻量）；位图按视口请求，不整文档预渲染 |

## 7. 立项建议

- **双轨判定**：引入新依赖（`windows` crate）→ 满足 Phase 轨判定（架构级/新依赖引入）——若所有者
  批准立项，按 Phase 轨走：phase 合同 + 设计稿（含 DocumentKind 扩展与查看器形态定稿）+ 实现 +
  阶段报告；依赖引入本身在方案中显式登记（ADR-0020 口径）。
- **待所有者裁决点**：
  1. 是否立项 PDF 内嵌查看（本报告推荐方案 A）；
  2. MVP 范围确认：多页连续滚动 + 懒渲染 + 占位（推荐），缩放/缩略图栏/深色重着色顺延；
  3. 格式默认不勾选（与 Phase-28 口径一致，推荐）。
