# P-030 gpui 远程图全灭（NullHttpClient）与图片无约束裁切

> 模板文件：复制本文件为 `P-NNN-短slug.md`（NNN 三位递增编号）后删除本行；单篇 ≤ 80 行。
> 新增前先检索既有条目去重——同类坑更新原文件，禁止平行开新文件。

## 现象

（2026-12-11，Q-071/073，lobe-mygo README 对照验收）三类图片问题一次暴露：

1. **远程图（http/https）全部显示不出来**，时好时坏——Clash 开 TUN 时直连被接管能出，
   关掉就全灭。GitHub README 的 shields.io 徽章、contrib.rocks 头像、`?raw=true` 图全军覆没。
2. **宽图左右被裁**：2000px 级 banner 在窄窗口下溢出容器被切，比例也不对。
3. 排查中最先怀疑的「SVG 复杂特性渲染丢失」（contrib.rocks 头像只剩描边圆圈）**是错的**——
   同一份 SVG 用同版本 resvg 离线渲染完全正常，本地文件在 Aimio 里也完整渲染。

## 根因

- **gpui 默认没有 HTTP 客户端**：`Application::with_platform` 注入的是 `NullHttpClient`
  （`app.rs`，`send()` 直接 `bail!("No HttpClient available")`）。`gpui_kit::application()`
  → `platform::application()` 全链不调用 `with_http_client()`，img 元素对
  `ImageSource::from(String)`（→ `Resource::Uri`）的下载 100% 失败。gpui 的 reqwest
  **不读 Windows 注册表系统代理**（WinInet），环境变量又是空的——能不能出图全看 TUN。
- **img 默认无宽度约束**：`img(source)` 按图片原始像素渲染，容器窄于图宽时溢出被裁。
- 诊断教训：**离线对照实验优先于源码推断**。先用同版本 resvg 渲染同一份 SVG、再把本地
  文件喂给 Aimio 对照，一步就把「渲染器不行」的假设排除了；如果顺着最初假设去换渲染
  管线，方向就全错了。

## 修复

- 远程图收归本仓通道（Q-073）：`remote_image.rs` 按文档目录哈希落盘缓存
  （`cache/remote-images/`），`aimio_update::image_agent`（20s 全局超时 + 5 次重定向 +
  Q-064 代理）在后台执行器下载，完成后 `cx.notify()` 刷新；块级插件 render 时直接
  `ensure`，行内 `image_source` 闭包（`Send + Sync`，拿不到 App）只入队、渲染入口每帧
  `flush` 补发。gpui 自带的下载通道保持弃用。
- 块级与行内图统一 `.max_w_full().object_fit(ObjectFit::ScaleDown)`（Q-071）：只缩小
  不放大、比例不变、不裁切。

## 延伸

- 验证 gpui 渲染管线本身没问题的对照法：把远程图 URL 改成本地相对路径再开同一文档
  （`image_source` 走 `PathBuf` → 本地加载），能显示即渲染链路无恙，问题在下载通道。
- `MarkdownImagePlugin` 只接管「段落顶层是 Image」的块；`[![x][ref]][link]` 引用式图
  顶层是 Link，走 gpui-base 内置行内渲染（`TextView::image_source` 闭包管所有内置行内图）。
