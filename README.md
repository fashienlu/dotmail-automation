# Dotmail Automation Skill

Dot 擅长理解复杂的自然语言任务、制定计划、处理例外并给出判断；但持续等待资源释放、反复查询一个数值或监测系统事件，并不需要模型每隔几秒重新推理。

**Dotmail Automation** 将这部分工作交给低成本的系统自动化，为 Dot 提供一个按需唤醒机制：脚本持续检查已授权的条件，真正满足后才通过 Gmail → Dotmail 发送通知，由 Dot 复核、判断或继续任务。

> 让系统等待，让脚本执行，让 AI 只在真正需要判断时介入。

**[开始使用｜无需编程](#首次使用无需编程)** · [版本发布](https://github.com/fashienlu/dotmail-automation/releases) · [持续集成](https://github.com/fashienlu/dotmail-automation/actions) · [更新记录](CHANGELOG.md)

## Dot 与本地自动化，各司其职

| Dot / AI 助手 | 系统事件、定时器与本地脚本 |
| :--- | :--- |
| **擅长理解与判断**：拆解复杂目标，理解上下文，制定规则，解决例外。 | **擅长等待与执行**：稳定开展重复检查，按明确规则核验条件，记录状态。 |
| **不必持续空转**：长时间等待和高频重复查询会消耗模型额度与交互时间。 | **低模型成本运行**：在本地使用事件或受控采样，可在不唤醒 AI 的情况下持续观察。 |
| **只在需要时介入**：收到有效通知后核实事实、决定下一步。 | **一次有效触发**：持久化任务状态、去重并发出通知；任务完成、过期或取消后收回专属资源。 |

例如，Dot 发现某项工作被内存提交率阻塞，可以让本地监测等待指标连续达标，而不必反复询问系统。条件真正满足时才通知 Dot 继续判断和处理。

## 工作原理

```mermaid
flowchart TB
    A["Dot：理解任务、定义条件与期限"] --> B["系统事件 / 定时器 / 有界本地监测"]
    B --> C{"真实条件已满足？"}
    C -->|未满足| B
    C -->|已满足| D["复核条件 · 持久化状态 · 去重"]
    D --> E{"需要 AI 判断？"}
    E -->|不需要| F["本地执行与验证"]
    E -->|需要| G["Gmail API 发送一次通知"]
    G --> H["Dotmail 接收信号"]
    H --> I["Dot 复核事实、判断和处理"]
    F --> J["确认实际结果"]
    I --> J
    J --> K["关闭专属任务、释放监听和锁"]
    B -->|过期 / 取消| K
```

- **条件优先**：原生事件 → 系统定时任务 → 有界本地轮询 → 云端轮询。按事件可靠性、所需精度和设备在线状况选择，避免无意义的模型查询。
- **可靠且可终止**：持久化任务 ID、状态与期限，发信前重新核验；防重复发送，完成、过期或取消后释放专属资源。发送由已授权的调度器调用 CLI 的 dispatch，实现需先配置触发器，而不是自动注册常驻任务。
- **实际边界**：采样精度受数据源、调度和设备状态影响，不承诺捕获每次瞬间变化；Gmail API 接受不等于邮件立即送达，也不等于 Dot 已唤醒。真实收件及任务结果必须分别验证。

*Dotmail Automation separates AI reasoning from repetitive local monitoring. Verified conditions trigger one authorized notification when AI judgment is needed, with persistent state, deduplication and explicit task cleanup.*

> 本项目与 OpenAI、Google 无官方关联。Dotmail 邮件唤醒取决于你的账号和产品能力；没有 Dotmail，也可以使用本地监测、事件记录和其他经过授权的通知通道。

## 首次使用（无需编程）

```mermaid
flowchart LR
    A["Agent<br/>安装"] --> B["本人<br/>确认 Dotmail"]
    B --> C["本人<br/>Google Cloud 配置"]
    C --> D["本人<br/>正常授权"]
    D --> E["Agent + 本人<br/>测试收件"]
```

### 先确认三个条件

| 需要 | 说明 |
| :--- | :--- |
| 一台 Windows x64 电脑 | Gmail 唤醒目前只支持 Windows。Linux x64 可使用本地监测。 |
| Gmail 和 Dotmail | 拥有可正常收发邮件的 Gmail，并且个人 ChatGPT Dot 已提供邮件接入。 |
| 可操作电脑的 AI 助手 | 例如连接了本机执行能力的 Dot，或支持 Agent Skills 的客户端。仅能聊天、不能访问本机的 AI 需要先连接电脑。 |

本项目开源免费，不需要另购模型 API、OpenAI API Key 或本工具订阅。Google Workspace API 的 [Standard Tier](https://developers.google.com/workspace/guides/quota-usage-tiers) 在公布的限额内免费，无需绑定 Cloud Billing 或信用卡。Dotmail 邮件接入能否使用则取决于你的 ChatGPT 账号。

### 1. 让 AI 助手完成安装

把下面这段话发给你**已经连接电脑、可执行本地任务的 AI 助手**。如果是 Dot，可直接在与它的对话中发送：

> 请根据 https://github.com/fashienlu/dotmail-automation 的首次配置手册，在我的电脑上安装并校验正式版 Dotmail Automation CLI、安装 Skill，带我完成 Gmail 和 Dotmail 的首次配置。需要我确认个人邮箱或 Google 授权时，请告诉我在哪个窗口点击什么按钮；不要代替我输入密码、批准授权或发送未确认的邮件。

助手可以完成软件下载、校验、安装和验证路径；你只需要完成下面的账号确认及正常授权。它不能替你获得额外的账号权限，也不会因为接入项目就自动获得发信授权。

如果没有可使用电脑的 Agent，也可以按[手动安装与详细配置手册](dotmail-automation/references/onboarding.md)操作。当前下载的是命令行工具，**双击可执行文件不会自动打开图形化安装或授权界面**；请不要把它当普通安装包。该发行版包含 Windows/Linux 可执行文件与校验和。

### 2. 确认自己的 Dotmail 地址

打开自己的 ChatGPT Dot 对话，查看它提供的邮件地址或邮箱连接功能；也可以直接问你的 Dot：“我的 Dotmail 收件地址是什么？如果我的账户没有这项功能，请告诉我。”

1. 复制已经确认属于自己的 **Dotmail 地址**。
2. 在自己的 Gmail 点击撰写，收件人填写该地址，主题「连接测试」，正文「请只回复已收到」。
3. 发送后回到对应 ChatGPT Dot 会话，确认能收到测试邮件并回应。

如果没有 Dotmail 地址或无法收到邮件，先不要设置邮件自动化。你仍可以使用本地监测。不要猜地址，也不要使用他人的邮箱。

### 3. 在 Google Cloud 创建免费发信应用

下面是一份菜单导航。界面语言可能随你的 Google 设置略有不同；英文和中文菜单名对应，链接指向 Google 官方页面，而不是模拟截图。

| 操作顺序 | 进入页面 | 完成后应见到 |
| :---: | :--- | :--- |
| **①** | [Google Cloud 新建项目](https://console.cloud.google.com/projectcreate) | 创建并选中自己的项目 |
| **②** | [Gmail API](https://console.cloud.google.com/apis/library/gmail.googleapis.com) | API 已启用 |
| **③** | [Google Auth Platform](https://console.cloud.google.com/auth/overview) | 应用品牌、测试用户及仅发信权限已配置 |
| **④** | 同一 Google Auth Platform 的 Clients | 下载 Desktop app 的 OAuth JSON |

#### ① 创建项目

- 登录 [Google Cloud Console](https://console.cloud.google.com/)，使用自己的 Gmail 账号。
- 点顶部项目菜单 → **新建项目（New Project）**。
- 项目名称填 `Dotmail Automation`，个人账号选无组织（如有该选项），点 **创建（Create）**。
- 创建完毕，在顶部选择刚创建的项目。

#### ② 启用 Gmail API

- 打开 [Gmail API 服务页](https://console.cloud.google.com/apis/library/gmail.googleapis.com)，确认顶栏仍显示刚创建的项目。
- 点 **启用（Enable）**。
- 保留默认 Standard Tier，无需开通付费档位或绑卡。

#### ③ 配置 Google Auth Platform

打开 [Google Auth Platform](https://console.cloud.google.com/auth/overview)，第一次进入如看到 **Get Started**（开始），按提示开始配置。

| 左侧菜单 | 你需要填写 |
| :--- | :--- |
| **Branding（品牌）** | 应用名称：Dotmail Automation；用户支持邮箱、开发者联系邮箱：本人的 Gmail；保存。 |
| **Audience（受众）** | 个人 Gmail 选择 External（外部）；保持 Testing（测试）；进入 Test users → Add users，将你的 Gmail 加入并保存。 |
| **Data Access（数据访问）** | Add or remove scopes，搜索并只添加下面这一项发信权限，保存。 |

唯一需要的 Google API 权限（可复制）：

**https://www.googleapis.com/auth/gmail.send**

它用于发送邮件，不需要读取、修改或完整邮箱访问。这里不是 API Key，也不是现成的 ChatGPT Gmail 插件。

#### ④ 创建 Desktop 客户端并下载 JSON

- Google Auth Platform 左侧进入 **Clients（客户端）**。
- 点 **Create client（创建客户端）**。
- Application type 选择 **Desktop app（桌面应用）**，名称填写 Dotmail Automation Desktop，点创建。
- 点 **Download JSON（下载 JSON）**，保留下载的文件。
- 告诉帮助你安装的本地 Agent：“我已下载 Desktop OAuth 客户端 JSON，请从下载文件夹找到它，保存在项目外的私人目录，并继续首次授权。”

不要打开 JSON 后把内容粘贴给别人，也不要上传到公开仓库。若你自行选择保存路径，Agent 应使用该实际文件。外部 Testing 模式使用 Gmail 权限的刷新令牌通常 **7 天**后失效，届时重新授权即可，并不需要购买 API。

需要官方帮助时： [Google OAuth 配置说明](https://developers.google.com/workspace/guides/configure-oauth-consent) · [权限范围](https://developers.google.com/workspace/gmail/api/auth/scopes) · [令牌有效期](https://developers.google.com/identity/protocols/oauth2#expiration)

### 4. 由助手启动首次授权，你亲自确认

请告诉 Agent：“已创建并下载 Desktop OAuth JSON，使用我已核验的 Dotmail 地址进入首次授权。”

接下来电脑上的操作是：

| 你看到的内容 | 应该怎么做 |
| :--- | :--- |
| 终端提示 **Your verified Dotmail address** | 填自己的 Dotmail 地址并回车。 |
| 终端提示 **Repeat address** | 再次填写同一地址。输入不回显是正常现象。 |
| 浏览器中的 Google 授权页面 | 在 180 秒内选自己已添加到 Test users 的 Gmail，核对自己创建的应用，检查只有发信权限，再亲自同意。 |
| 终端显示 **Send-only profile saved in Windows Credential Manager** | 本机授权已存储；此步骤本身不会发送邮件。 |

如果身份或权限不符，或者 Google/组织明确阻止授权，请停下并检查配置，不绕过限制。以后由同一 Windows 用户运行任务，凭据保存在 Windows Credential Manager；不要在命令或日志中附带秘密。

### 5. 验证完整链路

让助手在你确认后发送**一封无私人信息的测试邮件**。按以下顺序核查：

1. 终端返回 **Gmail accepted** 和消息 ID。
2. 打开本人 Gmail 的 **已发送**，确认主题与收件地址正确。
3. 回到 ChatGPT 中的 Dot 会话，检查是否收到相同邮件并作出回应。

三个环节均验证通过以后，才启用自动化触发。Gmail API 接受只表示邮件请求被接受，不代表已送达或 Dot 已唤醒；回执不清楚时不要重复发送。

### 6. 开始使用

告诉 Dot 一个你希望观察或等待的任务，例如：

> 当这个任务因内存提交率过高而暂停时，用本地自动化等待指标稳定恢复，再唤醒你核实是否可以继续。

Agent 将创建有明确条件、期限、状态记录、去重及回收机制的本地任务。在真实任务结束后停止专属于该任务的监听，不需要你自己长期盯着数据。

如果授权过期、Google 拒绝、邮件发出后没有收到回复，或需要撤销授权，请查看[完整配置与排障手册](dotmail-automation/references/onboarding.md)。该手册也提供全部可复制的 CLI 安装、授权及发信命令。暂时没有 Dotmail 的用户可按[本地试运行指南](dotmail-automation/references/runtime.md)独立体验监测功能。

## 技术与进阶

- **运行时：**Rust CLI + 内置 SQLite；Windows x64 支持系统提交率监测及 Gmail OAuth，Linux x64 支持本地监测。无需 Python 或常驻模型。
- **授权：**Windows Credential Manager 保存本人 Gmail 发信授权，只申请 Gmail Send 权限；发信后需单独验证收件与任务结果。
- **运行机制：**系统事件、定时器、有界采样、持久状态、条件复核、原子领取及受控回收。具体实现与边界详见对应文档。

| 文档 | 用途 |
| :--- | :--- |
| [首次配置与排障](dotmail-automation/references/onboarding.md) | CLI 手动安装、OAuth 完整命令、邮件测试及错误处理 |
| [本地监测与运行指南](dotmail-automation/references/runtime.md) | 离线任务试运行、计划任务、触发器、取消及回收 |
| [SKILL.md](dotmail-automation/SKILL.md) | Agent 在实际工作中调用此技能的流程 |
| [设计说明](dotmail-automation/references/design.md) | 技术选型、分工、事件与可靠性取舍 |
| [更新记录](CHANGELOG.md) | 历史版本更新与兼容说明 |

## 项目结构

| 路径 | 用途 |
|---|---|
| `dotmail-automation/SKILL.md` | Agent 工作流程 |
| `src/` | Rust CLI、数据库和合成测试 |
| `dotmail-automation/references/` | 使用与部署指南 |
| `examples/` | 无个人数据的任务模板 |
| `src/tests.rs` | 状态、重启、兼容性、去重、失败验收 |

MIT License. 贡献时请勿提交真实凭据、邮箱、Cookie、日志、私人设备或任务数据。
