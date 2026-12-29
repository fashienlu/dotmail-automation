# Dotmail Automation Skill

Dotmail Automation 是一个面向 AI 助手的事件驱动自动化技能。它将任务等待、条件监测和重复检查交给系统事件、定时器与本地脚本；当已授权的任务满足条件时，通过 Gmail → Dotmail 通知并唤醒 Dot，让它恢复任务或进行必要判断。无需让 AI 高频轮询和持续等待，也可以独立用于本地监测。

**让系统等待，让脚本执行，让 AI 只在真正需要判断时介入。**

Dotmail Automation is an event-driven automation skill for AI agents. It delegates waiting, condition monitoring and repetitive checks to local automation, then sends a Gmail → Dotmail wake-up signal when an authorized task is ready to resume. This avoids frequent AI polling and also works for standalone local monitoring.

[版本发布](https://github.com/fashienlu/dotmail-automation/releases) · [持续集成](https://github.com/fashienlu/dotmail-automation/actions) · [更新记录](CHANGELOG.md)

> 本项目与 OpenAI、Google 无官方关联。Dotmail 是否支持邮件唤醒取决于你的账号和产品能力。没有 Dotmail 也可以使用本地监测、事件记录和其他经过授权的通知通道。

## 首次使用：从零安装并接通 Gmail → Dotmail

本指南使用 Windows x64 的 Rust 0.2.0 CLI。完整操作说明也可单独阅读[首次配置手册](dotmail-automation/references/onboarding.md)。Linux x64 可以使用本地监测，但不能用当前版本发送 Gmail。Skill 是可选的工作流程说明；它不是邮箱，也不需要另接模型 API。

**费用：**项目使用 MIT 许可证，不收订阅费。Google Workspace API 的 [Standard Tier](https://developers.google.com/workspace/guides/quota-usage-tiers) 默认在公布额度内免费，不需要绑定 Cloud Billing 或信用卡。无需开启付费 Scaled Tier。Gmail 本身仍有账户和发送限制。本项目不提供 ChatGPT/Dotmail 订阅，能否使用邮件唤醒取决于你的 ChatGPT 账户是否具备该功能。

### 1. 安装 Rust CLI（无需编译）

进入 [v0.2.0 正式发布页](https://github.com/fashienlu/dotmail-automation/releases/tag/v0.2.0)。Windows x64 直接运行下面的 PowerShell 代码即可下载本人电脑上的二进制、核对 SHA-256、安装到当前用户目录。不需要管理员权限，不安装后台服务。此构建未签名；来源及哈希都核实后再运行。

```powershell
$release = 'https://github.com/fashienlu/dotmail-automation/releases/download/v0.2.0'
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$bin = Join-Path $root 'bin'
New-Item -ItemType Directory -Path $bin -Force | Out-Null
$download = Join-Path $root 'dotmail-automation-windows-x64.exe'
$checksums = Join-Path $root 'SHA256SUMS.txt'
Invoke-WebRequest "$release/dotmail-automation-windows-x64.exe" -OutFile $download
Invoke-WebRequest "$release/SHA256SUMS.txt" -OutFile $checksums
$line = Get-Content -LiteralPath $checksums | Where-Object { $_ -match '^[0-9a-f]{64}\s+dotmail-automation-windows-x64\.exe$' }
if (@($line).Count -ne 1) { throw '找不到正确的校验值' }
$expected = ($line -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash
if ($actual -ne $expected) { throw 'SHA-256 不匹配，停止安装' }
$cli = Join-Path $bin 'dotmail-automation.exe'
if (Test-Path -LiteralPath $cli) {
    if ((Get-FileHash -LiteralPath $cli -Algorithm SHA256).Hash -ne $expected) {
        throw '此目录已有其他版本，请先备份并停止相关任务，不直接覆盖'
    }
} else {
    Copy-Item -LiteralPath $download -Destination $cli
}
& $cli --version
```

期望输出：`dotmail-automation 0.2.0`。不要覆盖运行中的任务或正在使用的可执行文件。其他平台可从发布页下载对应 x64 CLI，或从源码构建；Linux 的本地监测方法见 [运行指南](dotmail-automation/references/runtime.md)。

后续命令使用 `$cli` 和 `$root`，无需修改 PATH；若重新打开 PowerShell，先运行：

```powershell
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$cli = Join-Path $root 'bin\dotmail-automation.exe'
& $cli --help
```

#### 可选：安装 Skill

在 [GitHub 主分支](https://github.com/fashienlu/dotmail-automation) 点击 Code → Download ZIP，解压后将里面名称为 `dotmail-automation`、含 `SKILL.md` 和 `references` 的完整技能子目录复制到支持 Agent Skills 的客户端中。Codex 默认位置为 `$HOME/.codex/skills/dotmail-automation`（若设有 CODEX_HOME，使用该目录下的 skills）。其他客户端按其技能导入说明操作；无需为 CLI 安装 Skill。已存在同名 Skill 时先备份并核对，不覆盖正在使用的旧任务。

### 2. 获取并验证自己的 Dotmail 地址

1. 打开本人 ChatGPT 中的 Dot/个人助理，在其邮件功能或相关设置中查找**自己的 Dotmail 收件地址**，完整复制。若当前产品界面未提供地址或邮件接入，本项目不能开通该功能；不要猜地址或使用别人的邮箱。
2. 从你自己的 Gmail 手工发送一封不含隐私内容的测试邮件到该地址，例如主题「Dotmail 手动测试」，正文「请只回复已收到」。确认 Dot 能收到并在相应 ChatGPT 会话中响应。这样先把邮件收件与 Gmail API 授权问题分开。
3. 记下已核验的 Dotmail 地址，稍后在本机 setup 的隐藏输入中填写两遍。不要把 Gmail 密码、OAuth JSON、令牌或真实地址提交到仓库、聊天室、日志。

邮件只用作通知和判断信号，不是任意命令执行入口。接收端应核对本人发送身份、任务 ID、版本、有效期及实际条件。

### 3. 在 Google Cloud 创建个人 Gmail API 应用

这不是申请 OpenAI API Key，也不是 ChatGPT Gmail 插件：每位用户创建并授权自己的 Google OAuth Desktop Client。

1. 登录自己的 [Google Cloud Console](https://console.cloud.google.com/)。在顶部项目选择器点「新建项目」，命名例如 `Dotmail Automation` 后创建；个人账号无需选择组织。也可打开 [新建项目](https://console.cloud.google.com/projectcreate)。创建后确保选中该项目。
2. 在 [Gmail API 服务页面](https://console.cloud.google.com/apis/library/gmail.googleapis.com) 点击「启用（Enable）」。保留默认的 Standard Tier；本工具不需要开通 Billing 或付费 API 档位。
3. 打开 Google Cloud 的 [Google Auth Platform](https://console.cloud.google.com/auth/overview)，如出现 Get Started，启动配置。
   - **Branding（品牌）**：应用名填自己可识别的名字，如 Dotmail Automation；用户支持邮箱、开发者联系邮箱均选择自己的 Gmail；保存。
   - **Audience（受众）**：个人 Gmail 选择 External（外部），保留 Testing（测试）状态。到 Test users（测试用户）→ Add users，加入你稍后用来授权的 Gmail 地址并保存。个人自用无需为此把应用正式对外发布。
   - **Data Access（数据访问）**：点击 Add or remove scopes，选中或手工添加 `https://www.googleapis.com/auth/gmail.send`，保存。只需要发信权限，不添加读取邮件、修改邮件、完整邮箱访问等范围。
   - 官方参考：[配置 OAuth 同意屏幕](https://developers.google.com/workspace/guides/configure-oauth-consent)、[Gmail OAuth 权限](https://developers.google.com/workspace/gmail/api/auth/scopes)。
4. 打开 Google Auth Platform 的 **Clients（客户端）** → Create client（创建客户端），应用类型选择 **Desktop app（桌面应用）**，名称可以是 `Dotmail Automation Desktop`，创建。点击下载 JSON。注意不是 Web application、Android 类型、API Key 或 Service account；客户端 JSON 的顶层应为 `installed`。不要上传文件内容来求助。
5. 将下载的 JSON 保存到仓库外的私人目录。可使用下列命令将你刚下载的文件复制为 `client.json`；命令不会显示文件内容，不需要预先有此文件。

```powershell
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$cli = Join-Path $root 'bin\dotmail-automation.exe'
New-Item -ItemType Directory -Path $root -Force | Out-Null
$downloadedJson = (Read-Host '输入刚下载的 Desktop OAuth JSON 完整路径（不要包含引号）').Trim('"')
if (-not (Test-Path -LiteralPath $downloadedJson -PathType Leaf)) { throw '找不到下载的 JSON' }
$client = Join-Path $root 'client.json'
if (Test-Path -LiteralPath $client) { throw '已存在 client.json，请确认是否复用，不要直接覆盖' }
Copy-Item -LiteralPath $downloadedJson -Destination $client
Test-Path -LiteralPath $client
```

期望输出 `True`。若你选择自己的其他私人保存位置，在后续 setup 的 `--client` 后使用你真实保存的完整路径（不要用本文示例地址代替）。已确认的 Desktop 客户端可以复用。

外部测试应用使用 Gmail 敏感范围时，Google 通常在 **7 天**后使刷新令牌失效，届时需重新授权。这是测试模式规则，不需要为解除它购买 API。只有确实需要更广泛生产使用时才评估 Google 的发布、验证与管理要求。详见 [OAuth 令牌过期规则](https://developers.google.com/identity/protocols/oauth2#expiration)。

### 4. 首次授权（只需在本机正常执行）

回到 PowerShell（普通交互终端），运行：

```powershell
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$cli = Join-Path $root 'bin\dotmail-automation.exe'
& $cli setup --client (Join-Path $root 'client.json')
```

1. 终端提示 `Your verified Dotmail address:`，输入步骤 2 已验证的**自己的 Dotmail 地址**，回车；`Repeat address:` 再输入同一地址。输入是不回显的，属正常行为。
2. CLI 自动打开浏览器（本机临时 IPv4 回环地址用于 OAuth 返回），请在 **180 秒**内选择步骤 3 加入测试用户的正确 Gmail 账号，核对刚创建的应用名称及仅 Gmail 发信的授权权限，再同意。不能核实应用/帐号，或被 Google/组织明确阻止时请停止，不要给予额外权限。
3. 浏览器回调成功后回到终端，应看到 `Send-only profile saved in Windows Credential Manager`。setup 不发送任何邮件。若浏览器超时，请重新运行命令并完成交互。
4. 本机刷新令牌及收件地址存储于当前 Windows 用户的 Credential Manager（独立条目 `dotmail-automation / rust-gmail-send-v1`），不是写到此仓库或明文文件。客户端 JSON 仍由你保存在私人目录。

OAuth 授权范围不包括读取 Gmail；程序不会代你核对被选择的 Gmail 账号，请本人确认。后台计划任务需要由同一个有权限访问该凭据库的 Windows 用户运行。Linux 发信功能暂不支持，没有明文回退。

### 5. 发送一次测试并在 ChatGPT 验收

只在已核验收件地址和授权后发送一封无私人信息的测试邮件：

```powershell
& $cli send --subject 'Dotmail 自动化连接测试' --body '这是我授权的测试，请只回复已收到。'
```

期望终端显示 `Gmail accepted: <消息 ID>; verify delivery separately`。这仅证明 Gmail API 接受了请求。请依次核对：

- 在被授权的 Gmail 网页确认「已发送」中的主题、目标地址一致。
- 在 ChatGPT 对应 Dot 会话核对是否收到邮件、是否产生验证回复。没有回复并不自动等于发信失败，先检查真实收件和产品功能。
- 确认链路可用后，再接入定时任务或事件监测，避免对测试邮件反复重发。附件可以用 `--attachment "完整文件路径"` 重复指定，总大小上限 8 MiB；仅发经本人授权的文件。

`send` 与监控的 `dispatch` 均使用 setup 时保存的收件地址，不需要在每条命令携带地址或密钥。新版本的本地状态机、发送构建和模拟接口已通过 CI；每个人的真实邮件收件与 ChatGPT 唤醒仍须本人验收。

### 6. 排障、持续授权与撤销

| 现象 | 怎么检查 |
|---|---|
| 找不到 CLI | 重新设置上面的 `$root`、`$cli`，用 `& $cli --version` 验证路径；不要仅依赖 PATH。 |
| 找不到 JSON/客户端格式错误 | 用 `Test-Path -LiteralPath $client` 检查刚保存的文件；从正确 Google Cloud 项目下载 Desktop app JSON，不用 Web JSON。 |
| Google 显示 access_denied / 应用被阻止 | 确认当前项目和 Gmail API、Audience 为 External/Testing、所选 Gmail 在 Test users 中、权限仅 gmail.send；如仍受组织或平台限制，联系管理员，不绕过。 |
| 浏览器没有返回终端 | 在本人 Windows 桌面交互运行 setup，180 秒内授权；检查浏览器是否能访问 Google 和本地回环。不要关闭系统防护来强行完成。 |
| 一周后发送失效 / 授权过期 | 外部 Testing 刷新令牌通常 7 天失效；用同一 Desktop 客户端 JSON 重新运行 setup。 |
| 发送失败或回执不明确 | 先确认网络、Google API 已启用、账号授权有效，检查 Gmail「已发送」与 ChatGPT 收件；不要为了重试改任务 ID 或反复发送。 |
| Gmail 接受但 ChatGPT 没回应 | 用步骤 2 手动邮件测试分离收件和 OAuth 问题，确认账号具有 Dotmail 邮件能力，不把 API 接受当作 AI 唤醒成功。 |
| 计划任务后台失败 | 检查任务是否使用实际授权的 Windows 用户、CLI 和数据库绝对路径、是否能读当前用户 Credential Manager。 |

不再需要发信时，先停止专属于此任务的邮件触发器，再执行：

```powershell
& $cli revoke-local
```

这仅清除本机凭据，不等于撤销服务端权限。要彻底撤销，前往 [Google 账号第三方连接](https://myaccount.google.com/connections) 取消对此应用的授权。请不要误撤销仍在使用同一个 OAuth 客户端的其他任务。

### 7. 接入已有触发器

查看 [运行指南](dotmail-automation/references/runtime.md)，让受控事件、定时器或短时监测运行实际已授权任务。持久化任务 ID、修订版本、实际条件及回收期限；不让 AI 高频空转。接收端必须核验本地事实与授权，不能猜测独立 ACK API。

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

## 离线试运行（无需邮箱）

1. 克隆此仓库并进入根目录（也可解压网页下载的源码 ZIP）。
2. Windows 已安装 release CLI 的用户可以直接运行下面的离线示例；它只读演示数值文件，不发邮件、不注册后台任务。

```powershell
git clone https://github.com/fashienlu/dotmail-automation.git
cd dotmail-automation
$cli = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill\bin\dotmail-automation.exe'
Set-Content -Path demo-value.txt -Value 90
& $cli --db demo.sqlite add examples/file-gate.json
& $cli --db demo.sqlite tick
Set-Content -Path demo-value.txt -Value 70
& $cli --db demo.sqlite tick
& $cli --db demo.sqlite list
```

此时任务应为 ready：阻塞已解除，准备恢复。邮件不是必需的。若演示数据库已存在，改用新的文件名。

## 作为 Skill 使用

将整个 `dotmail-automation/` 目录放进你的 Agent 的 skills 目录。Codex 可放在 `$HOME/.codex/skills/dotmail-automation`（如果配置了 CODEX_HOME，则使用其 skills 目录）。启动新的会话后，提示：

> 使用 dotmail-automation skill：当这个构建任务因为内存提交率超过阈值而等待时，建立可回收的观察任务，只在稳定恢复后通知我或恢复已授权的工作。

Skill 不会自动获得任何授权。当前客户端若不支持自定义 Skill，可直接阅读 [SKILL.md](dotmail-automation/SKILL.md) 并按相同步骤使用 CLI。

## 进阶与参考

- [首次配置 Gmail / Dotmail：完整步骤](dotmail-automation/references/onboarding.md)
- [本地监测、计划任务和清理](dotmail-automation/references/runtime.md)
- [设计取舍、参考项目与可靠性](dotmail-automation/references/design.md)

代码提供可运行的本地状态机、Windows 提交内存采样、文件数值采样、限定时长轮询、持久化单次通知状态，以及可选 Gmail API 适配器。真实邮件需你自己正常完成 OAuth 授权并验证接收；本项目不能替你创建 Dotmail 地址。邮箱、令牌、私人任务状态和采样证据均留在使用者自己的设备和凭据库。

## Rust 验收与兼容性

每个平台分别构建一个可执行文件，内置 SQLite。Linux 支持本地监测，Windows 另有提交率采样和 Gmail。需要从源码构建时安装 [Rust stable](https://rustup.rs/) 与平台 C 编译工具链，再在仓库根目录运行 `cargo test --locked`、`cargo install --locked --path .`。执行 `dotmail-automation --help` 查看命令，详见[运行指南](dotmail-automation/references/runtime.md)和[设计说明](dotmail-automation/references/design.md)。

## 项目结构

| 路径 | 用途 |
|---|---|
| `dotmail-automation/SKILL.md` | Agent 工作流程 |
| `src/` | Rust CLI、数据库和合成测试 |
| `dotmail-automation/references/` | 首用、部署与设计指南 |
| `examples/` | 无个人数据的任务模板 |
| `src/tests.rs` | 状态、重启、兼容性、去重、失败验收 |

MIT License. 贡献时请勿提交真实凭据、邮箱、Cookie、日志、私人设备或任务数据。
