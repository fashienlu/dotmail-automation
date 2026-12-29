# 更新记录 / Changelog

项目历史统一记录在此。各版本附件、完整提交记录见 [GitHub Releases](https://github.com/fashienlu/dotmail-automation/releases) 和 [GitHub 历史](https://github.com/fashienlu/dotmail-automation/commits/main/)。

## v0.2.1 – 2026-12-29

- 首次配置支持 Agent 预填已核验的 Dotmail 地址，或复用本机已有收件地址；明文展示、一次回车确认，未识别时手动输入一次。
- 首页的 Agent 安装提示改为可复制的文本代码块；首次使用说明同步。
- Gmail OAuth 仍由本人授权，仅发信，不自动发送测试邮件。

## v0.2.0 – 2026-12-29

- 正式发布单一 Rust CLI 和技能；主分支移除旧 Python 运行时、发信脚本、测试和依赖文件，不再需要安装 Python。
- 保留 SQLite 任务状态、系统事件、限定时长轮询、稳定窗口、可回收计划、领取与去重机制；独立发信输出 Gmail API 回执 ID。
- Windows x64 和 Linux x64 二进制发布，提供 SHA-256 与平台第三方许可包。Windows 另支持提交率采样与 Gmail OAuth 发信，Linux 仅支持本地监测。
- 双平台 CI、离线烟雾测试和依赖审计均通过。首次真实 Gmail OAuth 同意、收件与 ChatGPT 唤醒需使用者验证。
- 首页与首次配置手册改为面向新用户的当前版本操作说明，旧版本切换信息集中到更新记录。

### 从 v0.1.x / 兼容预览版切换（历史记录）

1. 下载并验证对应平台二进制，在临时目录执行 README 的离线测试，用 `--version` 核对实际所用程序；需要时使用完整路径。
2. 清点任务计划、事件监听器、数据库、配置；仅暂停自己拥有的观察器，确认无正在执行的外部请求。关闭数据库连接后备份数据库、旧版本和旧凭据标识，不能删除历史凭据。
3. 在数据库副本上执行 `list`、`events` 与 `tick ID`，核对状态、时间和去重行为。旧版使用相同表结构，不要让新旧观察器并发访问正式状态库；旧 list 输出解析器需适配当前逐行 JSON。
4. 核验后将计划任务入口改为 Rust 可执行文件的绝对路径，保留原数据库、ID 和触发条件。重新启用，实际确认一次触发和资源回收。
5. Rust 采用独立 Windows Credential Manager 凭据条目，不读写旧版的条目；按[首次配置](dotmail-automation/references/onboarding.md)正常重新 OAuth 同意并测试。未验收前不要切换依赖真实发信的任务。回退须先暂停新入口、使用保存的旧版本，勿覆盖当前状态，勿盲目重发。撤销同一 Google OAuth 客户端的服务端授权可能影响旧任务。

## v0.2.0-dev – 2026-12-29

- Rust 运行时双平台预览，新增 Windows/Linux CI，同时暂时保留旧 Python 兼容实现。
- 此预览版及附件留在历史发布记录，供验证和回退。

## v0.1.0 – 2026-12-28

- 初始 event-first automation skill，包含旧 Python 本地观察与邮件发信适配器。
- 之后完善事件日志、任务重启恢复和 Windows Credential Manager 授权。初版发布保留在历史记录中。
