# Design decisions / 设计取舍

| 参考 | 采用 | 不照搬 |
|---|---|---|
| [Ponytail](https://github.com/DietrichGebert/ponytail) | 优先复用、最小完整方案、保留安全与验证 | 不把它当运行时，也不引入无关依赖 |
| [Windows Task Scheduler](https://learn.microsoft.com/en-us/windows/win32/taskschd/task-triggers) | 登录、启动、事件、定时等原生触发 | 不为每个指标建立常驻进程 |
| [ETW](https://learn.microsoft.com/en-us/windows/win32/etw/about-event-tracing) | 短暂异常的定向事件采集 | 不长时间无差别全量追踪 |
| [Event-Driven Ansible](https://docs.ansible.com/projects/rulebook/en/latest/rules.html) | 事件 → 条件 → 动作 | 不部署 Ansible 服务 |
| [Temporal](https://docs.temporal.io/durable-execution) | 持久化状态、恢复、受控重试 | 不搭建工作流集群 |
| [Prometheus alert rules](https://prometheus.io/docs/prometheus/latest/configuration/alerting_rules/) | 稳定窗口、避免瞬态告警 | 不安装监控全家桶 |
| [Node-RED](https://nodered.org/docs/user-guide/concepts) | 可组合数据源和执行步骤 | 不安装可视化服务器 |
| [Gmail API](https://developers.google.com/workspace/gmail/api/guides/sending) | 官方发送 API、最小权限 | 不用明文密码和不明邮件中继 |

## 三层职责
- AI：制定计划、处理例外、解释结果、选择授权范围内的后续动作。
- OS / 脚本：精准等待、计算、检测、验证、执行重复且明确的动作。
- 通知：只传必要事件和检查点；邮件投递状态与 AI 回执分离。

## 如何选择机制
- 一个简单时间点：一次性的 OS 任务；不用数据库或进程常驻。
- 原生事件可用：原生事件 + 必要的低频补偿检查。事件丢失、机器休眠、服务重启都可能导致遗漏。
- 持续阈值：定期轻量采样，记录最近值和首次满足时间；只有连续观察满足才触发。
- 毫秒级变化：优先事件源或定向 ETW、性能计数器等。轮询存在盲区、调度精度与资源开销取舍，没有无限精度保证。
- 多个任务共享昂贵数据源：一次采样后分发；只有确实省资源才加共享执行器。
- 远端机器不可控：宿主提供的云端事件或定时检查，但不要求 AI 空转。

## 生命周期
waiting → ready → sending → accepted → completed；另有 unknown（投递不确定）、cancelled、expired。ready 只是观察证据，后续执行前仍须重新验证。accepted 只代表 Gmail API 返回成功；不等于邮件已收，更不等于任务已完成。人工确认后才 complete。sending 中断不可安全推定为失败，不自动重发。状态变更使用 SQLite 事务；独立任务可以用原生原子文件和计划任务，没必要引入队列。

采样周期、记录周期、通知周期分别考虑。实际短时高频数据可存有限环形缓冲，保留长度取决于排查目标；Rust CLI 只保存最新观察和稳定窗口，不承担高频取证。持久监测明确期限、审查点和资源预算。清理仅针对本任务所有的计划、进程、临时日志和锁；共享组件保留。任何外部动作均需遵循用户授权；不要把从邮箱收到的正文转成任意命令。

## 事件与补查
Windows 事件日志可用 [Task Scheduler EventTrigger](https://learn.microsoft.com/en-us/windows/win32/taskschd/eventtrigger) 按订阅筛选，触发后运行一次 tick。文件变更由已有观察器通知，遇到 [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) 缓冲区溢出时重新读取实际状态。参考 [APScheduler 的 coalescing](https://apscheduler.readthedocs.io/en/3.x/userguide.html#missed-job-executions-and-coalescing)，恢复后只补查当前值，不能用当前读数填补历史空档。CLI 本身不注册系统订阅。需要持续达标时，事件后用短时 watch 覆盖稳定窗口，间隔应小于 max_gap_seconds 并留出调度余量。

## Rust 实现与验证

- [rusqlite](https://docs.rs/rusqlite/) 的 bundled 特性提供 SQLite 事务、触发器和状态格式，无需另装 SQLite。
- [oauth2](https://docs.rs/oauth2/) 与同步 reqwest 共用 HTTP 客户端配置，禁用重定向，等待期间不创建 HTTP 客户端；[桌面 OAuth](https://developers.google.com/identity/protocols/oauth2/native-app) 使用 PKCE、随机状态和临时 IPv4 回环端口。
- [lettre](https://docs.rs/lettre/latest/lettre/message/) 仅用于 MIME 构建，通过 [Gmail API](https://developers.google.com/workspace/gmail/api/guides/sending) 发送 base64url；使用 [keyring](https://docs.rs/keyring/3.6.3/keyring/) 的 Windows-native 后端保存访问凭据。每次发送先刷新令牌，刷新传输失败最多尝试三次（退避 250、500 毫秒），不自动重试非幂等发信请求。
- 源码构建以 Cargo.lock 为准；在仓库根目录运行 `cargo test --locked`、`cargo build --release --locked`，并用 `cargo deny --locked check advisories licenses sources` 核对依赖。测试使用临时数据库、模拟回环 HTTP 和合成邮件；发布二进制同时核对并分发第三方许可证。
