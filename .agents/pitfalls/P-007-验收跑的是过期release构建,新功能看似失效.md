# P-007 · 验收跑的是过期 release 构建,新功能"看似失效";且入口包名是 aimio 不是 aimio-md

- 发现:2026-12-13(Q-085~Q-089 实机验收反馈三症状,当日 22:29 才提交的代码"没生效")
- 环境:`target/release/aimio-md.exe` + 顶层薄壳包 `aimio`(crate 名与解析库重名错位)

## 坑

所有者实机验收报三症状:悬停粘滞 / 偶发不触发悬停 / 转场完全没有。而 harness 全绿
(悬停开合像素级往返、按住序列转场都过)。排查半小时后发现:**实机跑的是当天 10:43
构建的 release exe,而宫格精修 22:29 才提交**——旧版指纹与症状逐项吻合:
旧版收回是 `ui.animate` 时长插值(无弹簧物理)、旧版宫格根本没有卡片转场(点击
直接 push 硬切)。三个"bug"全是旧版行为。

排查中还连续撞了两个歧途,根源都是包名:仓库里 `aimio-md` 有两个,
`crates/aimio-md` = Markdown 解析库(lib),**可执行入口是顶层 `aimio-md/` 目录下的
包 `aimio`**(bin 名 aimio-md)。`cargo build --release -p aimio-md` 构建的是解析库,
不产 exe,还能"全绿 Finished",极具迷惑性。

## 修法与口径

1. **"实机行为与 harness 结论矛盾"时,第一步查构建新鲜度**,不是读代码:
   - 二进制字符串指纹:`grep -ac 'gallery-spring' target/release/aimio-md.exe`,
     0 = 旧构建,1 = 新代码(挑新代码独有的字面量即可);
   - 或直接对比 exe mtime 与最后提交时间。
2. **构建入口的固定口径**:`cargo build --release -p aimio`(顶层薄壳)或
   `cargo run -p aimio`;验收一律先重建再跑。
3. 新鲜度存疑时的兜底:`rm -rf target/release` 全量重建(纯缓存,无损)。

## 锁

无代码锁。行为锁在 tests/layout.rs 的两个回归测试:
`gallery_hover_opens_and_recovers`(悬停开合像素往返)、
`gallery_transition_survives_a_held_press`(按住序列转场)。
