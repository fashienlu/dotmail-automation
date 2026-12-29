# 首次配置 Gmail 与 Dotmail（从零开始）

本指南使用 Windows x64 的 Rust 0.2.1 CLI。Linux x64 可以使用本地监测，但不能用当前版本发送 Gmail。Skill 是可选的工作流程说明；它不是邮箱，也不需要另接模型 API。

**费用：**项目使用 MIT 许可证，不收订阅费。Google Workspace API 的 [Standard Tier](https://developers.google.com/workspace/guides/quota-usage-tiers) 默认在公布额度内免费，不需要绑定 Cloud Billing 或信用卡。无需开启付费 Scaled Tier。Gmail 本身仍有账户和发送限制。本项目不提供 ChatGPT/Dotmail 订阅，能否使用邮件唤醒取决于你的 ChatGPT 账户是否具备该功能。

## 1. 安装 Rust CLI（无需编译）

进入 [v0.2.1 正式发布页](https://github.com/fashienlu/dotmail-automation/releases/tag/v0.2.1)。Windows x64 直接运行下面的 PowerShell 代码即可下载本人电脑上的二进制、核对 SHA-256、安装到当前用户目录。不需要管理员权限，不安装后台服务。此构建未签名；来源及哈希都核实后再运行。

```powershell
$release = 'https://github.com/fashienlu/dotmail-automation/releases/download/v0.2.1'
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

期望输出：`dotmail-automation 0.2.1`。不要覆盖运行中的任务或正在使用的可执行文件。其他平台可从发布页下载对应 x64 CLI，或从源码构建；Linux 的本地监测方法见 [运行指南](runtime.md)。

后续命令使用 `$cli` 和 `$root`，无需修改 PATH；若重新打开 PowerShell，先运行：

```powershell
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$cli = Join-Path $root 'bin\dotmail-automation.exe'
& $cli --help
```

### 可选：安装 Skill

在 [GitHub 主分支](https://github.com/fashienlu/dotmail-automation) 点击 Code → Download ZIP，解压后将里面名称为 `dotmail-automation`、含 `SKILL.md` 和 `references` 的完整技能子目录复制到支持 Agent Skills 的客户端中。Codex 默认位置为 `$HOME/.codex/skills/dotmail-automation`（若设有 CODEX_HOME，使用该目录下的 skills）。其他客户端按其技能导入说明操作；无需为 CLI 安装 Skill。已存在同名 Skill 时先备份并核对，不覆盖正在使用的旧任务。

## 2. 获取并验证自己的 Dotmail 地址

1. 打开本人 ChatGPT 中的 Dot/个人助理，在其邮件功能或相关设置中查找**自己的 Dotmail 收件地址**，完整复制。若当前产品界面未提供地址或邮件接入，本项目不能开通该功能；不要猜地址或使用别人的邮箱。
2. 从你自己的 Gmail 手工发送一封不含隐私内容的测试邮件到该地址，例如主题「Dotmail 手动测试」，正文「请只回复已收到」。确认 Dot 能收到并在相应 ChatGPT 会话中响应。这样先把邮件收件与 Gmail API 授权问题分开。
3. 如果 Agent 能识别自身已核验的 Dotmail 地址，让它直接预填；CLI 重新配置时也会尝试复用本机已确认的地址。如果无法识别，则准备手动输入一次。不要把 Gmail 密码、OAuth JSON、令牌或真实地址提交到仓库或日志。

邮件只用作通知和判断信号，不是任意命令执行入口。接收端应核对本人发送身份、任务 ID、版本、有效期及实际条件。

## 3. 在 Google Cloud 创建个人 Gmail API 应用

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

## 4. 首次授权（只需在本机正常执行）

回到 PowerShell（普通交互终端），运行：

```powershell
$root = Join-Path $env:LOCALAPPDATA 'DotAutomationSkill'
$cli = Join-Path $root 'bin\dotmail-automation.exe'
& $cli setup --client (Join-Path $root 'client.json')
```

1. Agent 已知并核验自己的 Dotmail 地址时，可用 `setup --client ... --dotmail-address <已核验地址>` 预填（将占位符替换成真实地址）；重新配置也可复用旧配置的收件地址。终端明文显示 `Your verified Dotmail address [默认地址]`，核对无误后按回车确认；没有默认值或需要修改时，直接输入自己的地址并按回车。不需要再输入第二遍。Agent 不替你确认。
2. CLI 自动打开浏览器（本机临时 IPv4 回环地址用于 OAuth 返回），请在 **180 秒**内选择步骤 3 加入测试用户的正确 Gmail 账号，核对刚创建的应用名称及仅 Gmail 发信的授权权限，再同意。不能核实应用/帐号，或被 Google/组织明确阻止时请停止，不要给予额外权限。
3. 浏览器回调成功后回到终端，应看到 `Send-only profile saved in Windows Credential Manager`。setup 不发送任何邮件。若浏览器超时，请重新运行命令并完成交互。
4. 本机刷新令牌及收件地址存储于当前 Windows 用户的 Credential Manager（独立条目 `dotmail-automation / rust-gmail-send-v1`），不是写到此仓库或明文文件。客户端 JSON 仍由你保存在私人目录。

OAuth 授权范围不包括读取 Gmail；程序不会代你核对被选择的 Gmail 账号，请本人确认。后台计划任务需要由同一个有权限访问该凭据库的 Windows 用户运行。Linux 发信功能暂不支持，没有明文回退。

## 5. 发送一次测试并在 ChatGPT 验收

只在已核验收件地址和授权后发送一封无私人信息的测试邮件：

```powershell
& $cli send --subject 'Dotmail 自动化连接测试' --body '这是我授权的测试，请只回复已收到。'
```

期望终端显示 `Gmail accepted: <消息 ID>; verify delivery separately`。这仅证明 Gmail API 接受了请求。请依次核对：

- 在被授权的 Gmail 网页确认「已发送」中的主题、目标地址一致。
- 在 ChatGPT 对应 Dot 会话核对是否收到邮件、是否产生验证回复。没有回复并不自动等于发信失败，先检查真实收件和产品功能。
- 确认链路可用后，再接入定时任务或事件监测，避免对测试邮件反复重发。附件可以用 `--attachment "完整文件路径"` 重复指定，总大小上限 8 MiB；仅发经本人授权的文件。

`send` 与监控的 `dispatch` 均使用 setup 时保存的收件地址，不需要在每条命令携带地址或密钥。新版本的本地状态机、发送构建和模拟接口已通过 CI；每个人的真实邮件收件与 ChatGPT 唤醒仍须本人验收。

## 6. 排障、持续授权与撤销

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

## 7. 接入已有触发器

查看 [运行指南](runtime.md)，让受控事件、定时器或短时监测运行实际已授权任务。持久化任务 ID、修订版本、实际条件及回收期限；不让 AI 高频空转。接收端必须核验本地事实与授权，不能猜测独立 ACK API。
