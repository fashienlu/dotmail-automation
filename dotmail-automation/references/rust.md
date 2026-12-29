# Rust CLI 与迁移

从仓库根目录运行 `cargo test --locked`、`cargo build --release --locked`。复制 target/release 下当前平台的 dotmail-automation 可执行文件即可使用，数据库和 Google 客户端文件由本机用户单独管理。请先用 README 的离线示例验收，确认 CI 与下载来源，勿将旧版 v0.1.0 当作 Rust 版本。

## 运行边界

- 文件或系统事件由现有调度器触发 `dotmail-automation --db STATE event ID`。该命令等同于 tick ID，只检查本次事实。错过事件后用 tick 补查所有活动任务。CLI 不自行注册服务。
- `watch --interval 0.5 --duration 30`（别名 wait）按秒计，最小间隔 0.1 秒，最长 86400 秒。无等待任务即退出。仅使用快速、可信的本机普通文件。睡眠、阻塞读取与系统调度可影响精度，超出 max_gap_seconds 重算稳定窗口。Windows 提交率使用 GetPerformanceInfo。
- list 和 events 输出逐行 JSON。与 Python 共用表结构，旧 list 解析器需要适配。切换前先暂停自己拥有的触发器，关闭数据库连接并备份，使用副本核对状态。不要同时启动新旧观察器。旧脚本和计划任务路径保留，回退时先停新入口。
- dispatch 在同一事务中复核并领取事件，网络请求在提交后执行。只在已配置 Gmail 的 Windows 上调用。发送请求不自动重试。发送中断留下 sending，其他不确定结果记 unknown。核实后再 complete 或 cancel，切勿更换 ID 盲发。取消不能撤回已领取的请求。

## Gmail

按[首次配置](onboarding.md)使用本人现有 Desktop 客户端，执行 setup 重新同意。Rust 使用独立的 Windows Credential Manager 条目，不读取、复制或删除 Python 条目。旧计划任务继续用原条目。revoke-local 仅删除当前 Rust 条目，撤销同一 Google 客户端的授权可能同时影响旧任务。Linux 发信入口拒绝运行，无明文回退。

[Google 桌面 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app) 使用 PKCE、随机状态与临时 IPv4 回环端口。令牌仅申请 gmail.send，刷新令牌存入凭据库，每次独立发送先刷新，传输失败最多尝试三次，退避 250 和 500 毫秒。不要把私密内容写入命令行、事件 ID 或 checkpoint。附件总计最多 8 MiB，重复使用 --attachment。Gmail 返回 ID 只证明 API 接受，最终收件需另行确认。

## 选型与检查

- [rusqlite](https://docs.rs/rusqlite/) 的 bundled 特性保留现有事务、触发器和状态格式，避免另装 SQLite。单文件覆盖写无法直接复用这些语义。
- [oauth2](https://docs.rs/oauth2/) 和阻塞式 reqwest 共用 HTTP 客户端配置，禁用重定向。ureq 也是同步方案，采用前者可复用 OAuth 适配器。等待期间不创建 HTTP 客户端。
- [lettre](https://docs.rs/lettre/latest/lettre/message/) 仅启用 MIME 构建器，按 [Gmail API](https://developers.google.com/workspace/gmail/api/guides/sending) 生成 base64url。使用 [keyring](https://docs.rs/keyring/3.6.3/keyring/) 的 windows-native 后端。
- 提交 Cargo.lock，升级时运行 `cargo deny --locked check advisories licenses sources`。许可清单只用于筛查，发布二进制前还须核对第三方声明和分发义务。测试只用临时数据库、模拟回环 HTTP 和合成邮件。
