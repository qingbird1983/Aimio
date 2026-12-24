## Provider and configuration errors.

errors-provider-unconfigured = 未配置 provider：{ $where }，或用 --mock-translator 演示
errors-provider-where-config-file = 在 { $path } 填入 provider 的 base_url / model / api_key
errors-provider-where-env = 设置 AIMIO_MD_API_KEY / AIMIO_MD_BASE_URL / AIMIO_MD_MODEL
errors-config-dir-unavailable = 配置目录不可用（缺少 APPDATA / HOME 环境变量），已用内置默认值
errors-config-read-failed = 配置读取失败（已用内置默认值）：{ $error }
    坏文件已原样备份为配置目录下的 config.json.bad，排查或手工恢复后可改回 config.json。
errors-config-write-failed = 配置写入失败：{ $error }
errors-cancelled = 已中断
errors-load-interrupted = 文档加载中断（后台读取线程意外退出）；请重新打开该文档。
errors-not-configured = 未配置 provider：{ $detail }
errors-http = 网络错误：{ $detail }
errors-protocol = 响应格式错误：{ $detail }
errors-unsupported = 当前服务不支持该操作（没有 /models 接口）
errors-status-401 = API key 无效或已过期（HTTP { $code }）
errors-status-402 = 账户余额不足（HTTP { $code }）
errors-status-403 = 无权访问该模型（HTTP { $code }）
errors-status-404 = 接口地址或模型名不存在（HTTP { $code }），检查 base_url 与 model
errors-status-429 = 请求太频繁被限流，稍后重试（HTTP { $code }）
errors-status-5xx = 服务暂时不可用，稍后重试（HTTP { $code }）
errors-status-other = 请求失败（HTTP { $code }）
