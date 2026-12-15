# P-017 ureq 3 默认把非 2xx 当 Err，拿不到状态码

- 现象（Phase-3 W3，2026-12-15）：远程图片下载 mock 返回 `404 Not Found` 时，`agent.get(...).call()`
  返回 `Err(Transport/Status)` 而不是 `Ok(Response)`，无法走到 `response.status()` 分支判断
  `RemoteImageError::Status(404)`（单元测试 `non_2xx_returns_status_and_follows_redirect` 失败）。
- 根因：ureq 3 的默认配置 `http_status_as_error = true`，`call()` 会把 4xx/5xx 直接变成错误；
  `aimio-update::github::image_agent` 原先只设了超时、重定向和代理。
- 修复 / 预防：在 `github::image_agent` 的 `Agent::config_builder()` 加
  `.http_status_as_error(false)`（与 `aimio-translate` 的 openai/free 客户端一致）；需要按状态码
  分支的请求一律先关闭该选项再手动检查 `response.status()`。
- 复发记录：无。
