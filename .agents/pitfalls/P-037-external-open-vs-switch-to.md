# P-037 启动/文件关联专属行为不要放进通用切文档入口

## 现象

设置「打开文档时收起侧栏」开启后，从应用内侧栏、宫格、主页最近打开或文件对话框打开文档，
侧栏也被收起。所有者要的是：只有从外部（双击、右键文件关联、命令行）打开单个 `.md` 时
才收起侧栏安心阅读；应用内打开保持侧栏。

## 原因

原 Aimio 在 `App::new` 里用命令行路径判定 `launch_file = !path.is_dir()`，只在该场景把
`sidebar_open` 初始化为 `!hide_sidebar`。复刻迁移时把「打开文档时收起侧栏」放进了通用
`App::switch_to`，于是所有打开路径（包括侧栏/宫格）都会执行。

另外，文件关联双击在应用已运行时是启动第二个进程：只弹「已在运行」会把文件挡在门外，
需要把路径转交给已运行实例。

## 修复/做法

- 通用 `switch_to` / `open_document` 不碰侧栏；外部入口单独走 `App::open_external_file`
  （仅 `boot::apply_startup` 的启动文件分支与单实例管道转交使用）：按配置收起侧栏后打开，
  不写入 `workspaces`（资料库），只由 `remember_document` 记入 `recent`（主页最近打开）。
- `single_instance.rs` 增加本机命名管道 `\\.\pipe\Aimio-MD-single-instance`：主实例监听
  线程把路径发回 UI（`waker` 唤醒、每帧 `poll_incoming` 收割），第二实例带存在的路径时
  绝对化后发送并退出；无路径仍弹提示。管道带 `PIPE_REJECT_REMOTE_CLIENTS`。
- 从含 wordmark 的 SVG 生成图标时先确认图层：`briefs/aimio-logo-ink.svg` 上半部分是图标
  图形，下方另有独立路径的 `Aimio` 英文；需删掉英文路径并把 viewBox 裁到图标外框。

## 预防

- 「启动时 / 外部事件才生效」的偏好不要挂在通用操作函数上：由入口传场景或提供专用方法。
- 文件关联 / 单实例改动至少验收四种入口：未运行时双击、已运行时双击、右键打开方式、
  应用内打开；并确认外部文档不进入资料库。
