# 首次配置 Gmail 与 Dotmail

## 1. 验证你的账号具备 Dotmail

在你使用的 ChatGPT Dot 界面查找邮件功能或个人 Dot 邮箱。若界面没有提供该功能，不要猜测地址，也不要使用其他人的邮箱。用你自己的 Gmail 手动发一封无敏感内容的测试邮件给自己的 Dot 地址，主题“连接测试”，正文“请回复已收到，记录接收时间，不执行任何操作”。确认邮件或聊天端真的出现回复；产品配置可能不同。

邮件是通信通道，不是任意执行入口。建议只允许自己验证过的发送身份；任务消息包含任务 ID、修订版本和过期时间。不能根据伪造主题或未知发件人自动执行任务。

## 2. 配置 Gmail API（仅在需要脚本发信时）
1. 登录 [Google Cloud Console](https://console.cloud.google.com/)，创建自己的项目。
2. 在 API Library 启用 Gmail API。
3. Google Auth Platform 配置应用品牌、受众及授权范围。外部应用测试模式需把你自己的 Google 帐号添加为测试用户；测试模式刷新令牌可能只有效七天，参考 [官方 OAuth 文档](https://developers.google.com/identity/protocols/oauth2/native-app)。不要申请读取邮件或完整邮箱权限；本工具仅需 `https://www.googleapis.com/auth/gmail.send`。
4. 创建 Desktop app OAuth Client ID，下载客户端 JSON 到仓库外私有目录。不能用 ChatGPT Gmail 插件凭据代替你自己的 OAuth 客户端。
5. 安装可选依赖并正常授权（会打开浏览器；选择你刚验证的 Gmail）。示例路径和地址必须替换成自己的。凭据保存在当前用户的 OS keyring，禁止明文后端；如果安全凭据库不可用，脚本拒绝使用。

```powershell
uv venv --python 3.12
uv pip install -r requirements-gmail.txt
.\.venv\Scripts\python.exe dot-automation/scripts/gmail_sender.py setup --client "C:\private\client.json" --recipient "your-dot@example.com"
```

确认 OAuth 范围和页面上的 Google 帐号。脚本不通过读取 Gmail 邮件确定身份，选择正确帐号由用户负责；只有拥有者确认过收件地址后才授权保存。Linux 需要可访问的 Secret Service/KWallet；Windows 使用 Credential Manager，macOS 使用 Keychain。后台计划任务须同一用户上下文且能访问其凭据库。

## 3. 发信验收
```powershell
.\.venv\Scripts\python.exe dot-automation/scripts/gmail_sender.py send --subject "连接测试" --body "请只回复已收到"
```
可重复指定 `--attachment path` 发送经授权的本地文件（总附件大小限制 8 MiB）。拒绝未经核实的真实地址。发送前脚本显示收件人和主题，只有显式调用 send 才发出。邮件到达不保证 AI 唤醒；对比自己收到的回复/聊天记录。先验证一次完整链路再进行自动通知。

发送已接受：记录 Gmail 返回的消息 ID。若网络异常或进程中断，不要盲目再发；先检查 Gmail 已发送与目标收件情况。自动监测的 dispatch 使用持久化状态阻止重复尝试。OAuth 过期时重新 setup；如不使用了，执行 revoke-local 清除本机凭据，并到 [Google 帐号第三方访问](https://myaccount.google.com/connections) 撤销授权（本地删除不等于服务端撤销）。

## 4. 接入已有触发器
见 [runtime.md](runtime.md)。尽量让单次系统触发调用脚本。多个任务只需重复传不同任务 ID/条件；没有必要发每条采样。若 Dot 只提供聊天回复，人工确认收件和执行状态；不要假设有独立 ACK API。
