# Dotmail Automation Skill

[版本发布](https://github.com/l623174818/dotmail-automation/releases) · [持续集成](https://github.com/l623174818/dotmail-automation/actions)

升级时将原技能目录改名为 `dotmail-automation`，再更新内容。先检查计划任务中的脚本路径，保留原数据库、虚拟环境和凭据标识。历史版本 v0.1.0 的压缩包仍使用旧目录结构。Gmail 发信仅支持 Windows Credential Manager，权限限于 `gmail.send`。

**让系统等待，让脚本执行，让 AI 只在真正需要判断时介入。**

An event-first Agent Skill for inexpensive, durable automation and task resumption. Windows-first examples, portable Rust CLI, optional Gmail → Dotmail wake-up. No always-on AI, public listener, dashboard or heavyweight workflow server.

> 本项目与 OpenAI、Google 无官方关联。Dotmail 是否支持邮件唤醒取决于你的账号和产品能力。没有 Dotmail 也可以使用本地监测、事件记录和其他经过授权的通知通道。

## 设计

```mermaid
flowchart LR
  A[任务暂停 / 重复工作] --> B{规则能确定吗}
  B -->|能| C[系统事件 / 定时器 / 本地脚本]
  B -->|不能| D[AI]
  C --> E[验证条件 + 保存状态]
  E -->|条件未满足| C
  E -->|确定性操作| F[本地执行与验证]
  E -->|需 AI 判断| G[单次通知 / Gmail API]
  G --> H[Dotmail / 用户]
  H --> D
  D --> I[确认完成]
  F --> I
  I --> J[回收监听 / 任务 / 日志]
```

默认优先：原生事件 → 系统定时任务 → 有界本地轮询 → 云端轮询。依据事件是否可靠、所需精度和设备在线情况取舍；不是强制的固定排序。高频采样、记录、通知分别设置，只有有价值的状态变化才唤醒 AI。

## 首次使用（无需邮箱即可体验）

1. 新用户以 Rust CLI 为主。源码构建需要 [Rust stable](https://rustup.rs/) 和平台 C 编译工具链。已有 Python 计划任务保持原入口，等本机验证通过再切换。
2. 克隆此仓库并进入根目录。
3. 在 PowerShell 执行下面的离线示例；它只读一个演示数值文件，不发邮件、不注册后台任务。

```powershell
git clone https://github.com/l623174818/dotmail-automation.git
cd dotmail-automation
cargo test --locked
cargo install --locked --path .
Set-Content -Path demo-value.txt -Value 90
dotmail-automation --db demo.sqlite add examples/file-gate.json
dotmail-automation --db demo.sqlite tick
Set-Content -Path demo-value.txt -Value 70
dotmail-automation --db demo.sqlite tick
dotmail-automation --db demo.sqlite list
```

此时任务应为 ready：阻塞已解除，准备恢复。邮件不是必需的。若演示数据库已存在，改用新的文件名。

## 作为 Skill 使用

将整个 `dotmail-automation/` 目录放进你的 Agent 的 skills 目录。Codex 可放在 `$HOME/.codex/skills/dotmail-automation`（如果配置了 CODEX_HOME，则使用其 skills 目录）。启动新的会话后，提示：

> 使用 dotmail-automation skill：当这个构建任务因为内存提交率超过阈值而等待时，建立可回收的观察任务，只在稳定恢复后通知我或恢复已授权的工作。

Skill 不会自动获得任何授权。当前客户端若不支持自定义 Skill，可直接阅读 [SKILL.md](dotmail-automation/SKILL.md) 并按相同步骤使用脚本。

## 需要邮件唤醒？

- [首次配置 Gmail / Dotmail：完整步骤](dotmail-automation/references/onboarding.md)
- [本地监测、计划任务和清理](dotmail-automation/references/runtime.md)
- [设计取舍、参考项目与可靠性](dotmail-automation/references/design.md)

代码提供可运行的本地状态机、Windows 提交内存采样、文件数值采样、限定时长轮询、持久化单次通知状态，以及可选 Gmail API 适配器。真实邮件需你自己正常完成 OAuth 授权并验证接收；本项目不能替你创建 Dotmail 地址。邮箱、令牌、私人任务状态和采样证据均留在使用者自己的设备和凭据库。

## Rust 验收与兼容性

每个平台分别构建一个可执行文件，内置 SQLite。Linux 支持本地监测，Windows 另有提交率采样和 Gmail。旧版发布包没有 Rust CLI。执行 `dotmail-automation --help` 查看命令，详见[选型与迁移](dotmail-automation/references/rust.md)。

## 项目结构

| 路径 | 用途 |
|---|---|
| `dotmail-automation/SKILL.md` | Agent 工作流程 |
| `src/` | Rust CLI、数据库和合成测试 |
| `dotmail-automation/scripts/monitor.py` | Python 兼容实现 |
| `dotmail-automation/scripts/gmail_sender.py` | Python 兼容发信入口 |
| `dotmail-automation/references/` | 首用、部署与设计指南 |
| `examples/` | 无个人数据的任务模板 |
| `tests/` | 状态、重启、去重、失败验收 |

MIT License. 贡献时请勿提交真实凭据、邮箱、Cookie、日志、私人设备或任务数据。
