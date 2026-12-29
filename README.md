# Dotmail Automation Skill

**通过邮件调用 Dot，将日常任务变成可持续运行的自动化。**

## 为什么需要 Dotmail Automation？

Codex 可以通过 CLI 被程序调用，但模型调用会消耗额度或产生费用。Dot 拥有更全面的个人助理能力，却没有供本地脚本直接调用的通用 CLI。

Dotmail 提供了另一条路径：让本地程序发送邮件，按需唤醒 Dot。收到邮件后，Dot 可以结合自己的上下文，使用当前账号已启用的工具、连接器和电脑操作能力，也可以在获得授权时调用 Codex 处理开发任务。

**这个 Skill 不只是发邮件，而是让 Agent 主动创建自动化。** 当任务需要等待、监测、定时或重复执行时，Agent 应优先编写脚本、建立系统计划任务或注册事件触发器，让系统持续工作，而不是让 AI 一直在线等待。

[开始使用](#首次使用) · [版本发布](https://github.com/fashienlu/dotmail-automation/releases) · [更新记录](CHANGELOG.md)

## 工作架构

```mermaid
flowchart LR
    A["用户目标"] --> B["Agent + Dotmail Automation Skill"]
    B --> C["主动创建脚本 / 计划任务 / 事件监听"]
    C --> D{"触发条件满足"}
    D -->|本地即可处理| E["执行并验证"]
    D -->|需要 Dot| F["Gmail API → Dotmail"]
    F --> G["Dot"]
    G --> H["判断 · 连接器 · 电脑操作"]
    G --> I["按授权调用 Codex"]
    E --> J["结果验证与资源回收"]
    H --> J
    I --> J
```

| 层级 | 职责 |
| :--- | :--- |
| **Agent + Skill** | 理解目标，主动设计、编写和部署合适的自动化，并验证实际运行。 |
| **系统自动化** | 稳定、低模型成本地监测、定时及执行确定性任务，支持细粒度事件捕获。 |
| **Dotmail** | 将符合条件的事件转化为 Dot 可接收的邮件任务。 |
| **Dot** | 根据实际情况使用已授权的助理能力，判断、处理异常或继续任务。 |

例如，某项构建任务因内存提交率过高而暂停：Agent 主动建立本地监测，指标稳定恢复后才通过邮件唤醒 Dot，继续原任务；完成后自动停止监听。无需让模型每隔几秒检查一次内存。

## 自动化原则

- **能自动化就自动化**：优先系统事件与计划任务，其次有界采样；尽量将等待、检查、重试等确定性工作交给系统。
- **按需唤醒**：只有需要 AI 判断或进一步行动时才发送邮件；本地可完成的工作无需调用模型。
- **完整生命周期**：明确触发条件、状态、期限、去重、复核和回收。按实际任务建立并验证触发器，不默认安装无关常驻任务。
- **实际边界**：采样精度取决于系统、数据源与设备状态。邮件被 Gmail 接受不代表已送达或 Dot 已执行，须分别验证；Dot 能力及 Codex 调用仍受账号、额度和授权约束。

> 本项目与 OpenAI、Google 无官方关联。通过邮件调用 Dot 不等于获得无限模型额度或绕过任何权限。无 Dotmail 时亦可使用本地监测及经过授权的通知通道。

## 首次使用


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

```text
请根据以下项目的首次配置手册：
https://github.com/fashienlu/dotmail-automation

在我的电脑上安装并校验正式版 Dotmail Automation CLI、
安装 Skill，带我完成 Gmail 和 Dotmail 的首次配置。

需要我确认个人邮箱或 Google 授权时，
请告诉我在哪个窗口点击什么按钮；
不要代替我输入密码、批准授权或发送未确认的邮件。
```

助手可以完成软件下载、校验、安装和验证路径；你只需要完成下面的账号确认及正常授权。它不能替你获得额外的账号权限，也不会因为接入项目就自动获得发信授权。

如果没有可使用电脑的 Agent，也可以按[手动安装与详细配置手册](dotmail-automation/references/onboarding.md)操作。当前下载的是命令行工具，**双击可执行文件不会自动打开图形化安装或授权界面**；请不要把它当普通安装包。该发行版包含 Windows/Linux 可执行文件与校验和。

### 2. 确认自己的 Dotmail 地址

打开自己的 ChatGPT Dot 对话，查看它提供的邮件地址或邮箱连接功能；也可以直接问你的 Dot：“我的 Dotmail 收件地址是什么？如果我的账户没有这项功能，请告诉我。”

1. 如果 Agent 能识别自己的 Dotmail 地址，它会自动带入；不能识别时，再复制你已经确认属于自己的 **Dotmail 地址**。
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
| 终端提示 **Your verified Dotmail address** | 核对明文显示的默认地址，按回车确认；若没有默认值或地址不对，输入自己的地址再回车。 |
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
