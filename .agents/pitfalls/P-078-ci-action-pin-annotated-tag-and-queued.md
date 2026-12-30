# P-078-【GitHub Actions：annotated tag SHA 不能当 action pin；queued 要分诊】

## 现象

- push 后 CI 运行长时间停在 `queued`；取消并重跑、乃至重跑前一天成功的旧运行同样 `queued`。
- 审计 43 固定的 `Swatinem/rust-cache@2201cc58…` 是 v2.9.3 的 **annotated tag 对象 SHA**，不是 commit SHA（解引用后为 `d1527c8f…`）。

## 根因

- 工程侧：`git ls-remote` 对 annotated tag 给出两行（tag 对象行 + `^{}` 解引用行）；用 tag 对象 SHA 做 action pin 无法解析到 commit / `action.yml`，GitHub Actions 要求 pin 到 commit SHA。
- 平台侧：本次 `queued` 属于 GitHub-hosted runner 未被分配（旧成功运行 rerun 也 queued，工作流内容未变；当天 status 曾出现 "Delays in Actions runner group updates"），与代码/工作流内容无关。

## 修复 / 分诊

- 固定 action 用 `refs/tags/<tag>^{}` 的 commit SHA（或 `git ls-remote` 解引用值），并 `gh api repos/<owner>/<repo>/contents/action.yml?ref=<sha>` 验证。
- 校验合法后若仍 queued，取消并重跑旧成功运行做对照；旧运行也 queued 即判平台队列问题：本地门禁全绿后 `gh release create` 手动发布（`release.yml` 已幂等：存在 release 时 `upload --clobber` + `edit` 标题/说明），Actions 恢复后可重跑流水线。
- 发布记录按证据分级写清：本地门禁 passed / 远端 CI blocked(queued) / 手动 Release 已发布。

## 预防

- 审核或固定 SHA 时同时检查 ref 类型（annotated tag 要解引用到 commit）。
- 远端 CI 卡住先用旧成功运行 rerun 做对照，不要把平台排队误判为工作流配置错误而反复改 YAML。
