# P-074: GitHub API 匿名限流按出口 IP，共享代理出口常 403

- 日期: 2026-12-28
- 环境: Aimio v0.1.1 应用内更新检测（`GET https://api.github.com/repos/qingbird1983/Aimio/releases?per_page=10`）；本机代理 `http://127.0.0.1:7897`

## 现象

- 设置内开启代理：手动检查更新失败 `HTTP 403`。
- 关闭代理：可检测到更新，但安装包下载不动。
- 关代理检测 → 开代理点更新：秒下载。

## 根因

- 走代理请求 `api.github.com` 返回 `403 rate limit exceeded`（`API rate limit exceeded for 140.235.141.193`）：GitHub 匿名 API 限流按出口 IP（60 次/时），共享代理出口早被用尽；直连出口返回 200。
- 发布资产地址在 `github.com`（302 → `release-assets.githubusercontent.com`），不经过 API、不受该限流，走代理下载正常。

## 修复

- `aimio-update::fetch_latest_resilient(proxy)`：先 4s 连接 / 8s 响应短超时直连；失败且配置代理时回退代理（直连被墙网络仍可用）。下载继续按调用方配置的代理（`effective_proxy`）。
- `aimio-app` `settings_update::start_check` 改用 resilient 入口；随手把启动自动检查发现新版本改为 toast 提示（此前只更新设置页状态，叠加 403 静默失败让用户以为没有自动检测）。

## 预防

- 不要把 `api.github.com` 当作唯一可达路径来设计更新检测；匿名 API 限流按出口 IP，代理/共享 NAT 出口会被 403。
- 更新检测与下载的网络条件不同（API vs 资产 CDN），不要让用户靠手工切换代理绕过；检测可直连优先回退代理，下载按配置代理。
- 启动自动检测即使成功也要有用户可见反馈（发现新版本提示），否则等于静默。
