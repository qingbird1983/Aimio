# aimio-update

应用内更新通道（Q-062，ADR-0012）：GitHub Releases 查询、语义版本比较、安装包下载与校验、静默启动升级。

## 用途

- 查询 `GET /releases?per_page=10`（匿名、带 UA；跳过 draft，含 prerelease，按版本号取最高——`/releases/latest` 会排除 prerelease 导致测试版渠道不可用），支持可选 HTTP / SOCKS 代理。
- 检测更新稳健入口 `fetch_latest_resilient(proxy)`：先短超时（4s 连接 / 8s 响应）直连探测，失败且配置代理时回退代理（共享代理出口的 GitHub API 匿名限流 403 常见；直连不通时仍走代理）；`fetch_latest(proxy)` 保留显式代理语义。
- 本地代理自动识别（`detect_local_proxy`）：按「Windows 系统代理 → 环境变量 → 常见本地代理端口并行探测」返回可用代理地址与来源。
- 版本比较：tag `vX.Y.Z` 三段整数 + 可选 `-prerelease`，手写实现（不引 semver crate）。
- 下载 `aimio-{version}-setup.exe` 到 `%TEMP%\Aimio-update`：流式写盘 + 进度回调 + 取消令牌，
  完成后按 assets `digest`（sha256）校验，不一致即删。
- 一键升级：spawn 安装器 `/VERYSILENT /SUPPRESSMSGBOXES /RESTARTAPPLICATIONS /NORESTART`
  并由调用方退出应用；静默升级后由安装脚本 `[Run]` 按原用户权限重新拉起新版。
- 远程图片磁盘缓存（Phase-3 W3，`remote_image`）：仅 http(s)，`image_agent` 20s 全局超时 +
  最多 5 次重定向 + 可选代理；流式限量 20MB；`<cache>/remote-images/<sha256(url)>.img` 原子写；
  `prune_remote_image_cache` 清 `.tmp` 残片、30 天未用与 200MB LRU（按 mtime，命中刷新）。

## 安装 / 用法

workspace 内依赖：`aimio-update = { workspace = true }`；单独构建 `cargo build -p aimio-update`。

```rust
use aimio_update::{fetch_latest_resilient, current_version, detect_local_proxy, download, CancelToken};

let proxy = detect_local_proxy().map(|item| item.url);
if let Ok(release) = fetch_latest_resilient(proxy.as_deref()) {
    if release.is_newer_than(current_version()) {
        let cancel = CancelToken::new();
        let path = download(&release.asset, &aimio_update::default_download_dir(),
            proxy.as_deref(), &cancel, |(received, total)| { /* 进度条 */ });
        // aimio_update::run_installer(&path?) 后退出应用
    }
}
```

阻塞调用（ureq），由 `aimio-app` 用 `background_executor().spawn` 放后台跑。

## 测试

```bash
cargo test -p aimio-update
```

测试全部离线：解析用内置 fixture，下载用内存 reader 的 `pump` 泛型函数。

## 依赖边界

只依赖 `ureq` / `serde_json` / `sha2`（均在 workspace，准入理由见 standards/02 附录 A）；
零 UI、零 tokio；更新网络只在本 crate（standards/01 §2，ADR-0012）。
