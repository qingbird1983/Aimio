# P-046-首帧与UI线程热路径禁止隐式文件系统调用

## 触发

2026-12-18 审计 23·6/7：`normalize_config_paths` 首帧对每个工作区与 recent 做 `canonicalize`，映射网络盘/离线 UNC 每条可阻塞数秒；宫格 `dir_tasks` 在 UI 线程逐文件 `metadata`，SMB 下一次进目录上百次 RTT 冻结帧。

## 根因

文件系统调用在网络/离线盘上不是常数时间；首帧和每帧热路径里只要有一次阻塞 IO 就会拖住整个窗口/帧。`canonicalize`/`metadata` 看似纯函数容易混入 UI 线程。

## 修复（机制）

- 配置路径规范化改纯字符串（统一分隔符、去 `\\?\`、相对路径接当前目录、Windows ASCII 大小写折叠去重），首帧零文件 IO；网络不可达路径原样保留。
- 宫格 `dir_tasks` 去掉逐文件 `metadata`，按 `PREFIX_BYTES*2 + DOC_FIXED_BYTES` 固定最坏估算做预算；真实大小由后台解析线程读取。
- 回归：`normalize_config_paths_is_pure_and_folds_network_spellings`、`dir_tasks_budget_uses_fixed_worst_case_without_stat`。

## 预防

- UI 帧内/首帧代码新增任何 `canonicalize`/`metadata`/`read_dir` 前先问：路径是否可能在网络盘/离线盘？能纯字符串或后台线程就下沉。
- 预算/去重测试用不可达/大小写/混合拼写路径和固定预算断言，避免本机快速 SSD 掩盖阻塞。

## 再次发生记录

- 无
