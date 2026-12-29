# Runtime / 运行与回收

dotmail-automation Rust CLI，本地状态由 SQLite 保存。默认示例仅本地行为；不发信、不安装服务、不修改系统计划。控制参数通过 JSON 配置文件传入，禁止自由文本 shell 命令。

## CLI 运行边界

- 用 `dotmail-automation --version` 和本页的离线示例验证可执行文件。PATH 未配置时使用安装目录的绝对路径。
- 文件或系统事件触发 `dotmail-automation --db STATE event ID`（同 `tick ID`），只核验该任务当前事实；错过事件后用 `tick` 补查活动任务。CLI 本身不注册服务。
- `watch --interval 0.5 --duration 30`（别名 wait）的单位是秒，间隔 0.1–3600 秒，持续时间最长 86400 秒；无等待任务即退出。使用快速、可信的本机文件源，超出 max_gap_seconds 重新计算稳定窗口。
- `list` 与 `events` 输出逐行 JSON。dispatch 在同一事务中复核条件、领取事件，在事务提交后发送网络请求，仅在已配置 Gmail 的 Windows 上调用；取消不能撤回已领取的发送。
- 不读取、复制或删除别的凭据、数据库、共享任务。调整运行入口前先备份并验证副本，避免新旧进程同时使用相同任务库。

## 离线试运行（不需要 Gmail）

使用 [首次配置](onboarding.md) 中的安装方法；具备电脑执行权限的 Agent 可以代为执行。CLI 不在 PATH 时请使用所安装可执行文件的绝对路径。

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

新任务应为 ready：阻塞解除，准备恢复。演示只读取本地数值文件，不发送邮件、不创建后台任务。重复测试请使用新数据库名。Linux 使用对应平台可执行文件，选择等价终端命令。

如果选择源码构建，先安装 [Rust stable](https://rustup.rs/) 和平台 C 编译工具链，然后在仓库根目录执行 `cargo test --locked`、`cargo install --locked --path .`。此项目也提供已验收的发布二进制，无需自行编译。

## 例：等待内存恢复

`examples/windows-memory.json` 使用 Windows GetPerformanceInfo 的 CommitTotal / CommitLimit（不是物理 RAM 使用率），要求连续 60 秒低于 85%，观察间隔不应超过 15 秒，最长 24 小时。

```powershell
dotmail-automation --db tasks.sqlite add examples/windows-memory.json
dotmail-automation --db tasks.sqlite watch --interval 5 --duration 120
dotmail-automation --db tasks.sqlite list
```

watch 时间到自动退出；尚在等待的任务由 OS 再次调用或用 tick。原生事件触发可直接调用 tick，使用同一 DB 以协调多个触发源。一个成熟的本地服务也可以调用 tick，无需另起服务。tick 会在过期时结束任务，也会在后续采样推翻 ready 时恢复 waiting。

## 一次性任务 / 计划任务

Windows：任务计划程序新建仅本任务所有的任务；按需选择事件、开机、登录、时间触发器。新建任务指向 dotmail-automation.exe 的绝对路径，参数为 --db 绝对路径、tick 或 watch；起始目录为工作目录。使用当前普通用户。没有高频要求时仅需每分钟一次；若每 5 秒观察确有必要，用短生命周期 watch。避免 GUI 弹窗，设“如果任务已运行，不启动新实例”。日常轮询间隔不能大于配置的 max_gap_seconds；设置期限、运行超时、记录任务名。关机/睡眠窗口不能假装采样连续。Linux 采用 systemd user timer / path 或 cron；macOS 采用 launchd。需要真正瞬态采集则用对应事件源，不用 GUI 检测。

## 可选发送

首先按 [onboarding.md](onboarding.md) 配置邮箱，随后对已授权任务运行：

```powershell
dotmail-automation --db tasks.sqlite dispatch memory-ready
```

dispatch 在发送前重新检查当前观察、过期以及稳定窗口；不会发出其他任务；进入 sending 后不重复发。发送后若返回 accepted，等待用户或应用确认；如果状态为 unknown/sending，先人工核实实际送达情况。CLI 不自动重发、没有自动 ACK 服务、不自动启动 AI 或构建程序。需要自动恢复时，接收端只能根据已登记的本地任务 ID、版本、权限和当下条件恢复。

## 完成、取消与释放

```powershell
dotmail-automation --db tasks.sqlite complete memory-ready
dotmail-automation --db tasks.sqlite cancel memory-ready
```

complete 代表操作者已核实真实结果；cancel 阻止未来发送，若外部发送已经开始无法撤回。完成后在系统任务计划程序中停止并删除**本任务专有**计划；共享计划只在没有活跃任务时停止。任务仍可在数据库中查看，删除前确认无需保留审计或重启恢复。一次简单的原生任务可以不使用该执行器。不要删除别的任务或业务进程。

## 状态记录与采样
以 dotmail-automation --db STATE events 查看逐行 JSON。SQLite 事务同步记录任务 ID、状态和 UTC 写入时间，同一状态连续采样不增加事件。历史日志只记录实际事件，不补造。日志与数据库一起保留，使用非敏感 ID。watch 按单调时钟安排采样，跳过错过的时点，截止时刻不再开始新一轮。它不保证硬实时，也不会中断正在进行的读取。没有 waiting 任务时退出。中断后先检查 list 和 events，核对 sending 或 unknown 对应的实际投递情况，勿创建新 ID 重发。
