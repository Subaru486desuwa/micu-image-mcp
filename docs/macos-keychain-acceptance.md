# macOS 原生钥匙串验收

原先的第一阶段使用仓库内的隔离 Keychain 探针，以临时 Keychain 和合成凭据验证锁定、拒绝与重新授权时不弹窗；该探针已于 2026-12 从仓库删除，仓库内不再有隔离 UI 验收入口。Linux mock 回归检查的是应用契约，不是 macOS 认证 UI；macOS 原生 CI 只覆盖构建与离线测试。

下面的实际产品验收不依赖仓库工具。先将最终候选变更提交，在 Mac 的干净源码 checkout 上构建，记录完整 commit revision。验收依赖原生 Mac 桌面会话；Osaka 不能替代这一步。

## 实际产品 binary 与客户端配置验证

全程不提交收费生图请求，不输出真实 Key、完整客户端配置或环境变量。

1. 从同一最终提交的干净 checkout 原生构建产品：`cargo build --locked --release --all-features`。记录完整 revision、架构、产品版本、构建产物路径和最终客户端启动路径，确认要安装的是本次原生构建的确切 binary。
2. 保留现有 binary 的可执行回滚副本及客户端配置备份。先断开该 MCP，再只替换其配置指向的产品 binary，不运行会重写配置的 `install`。保留原有客户端 env，尤其是 `MICU_KEYCHAIN_SERVICE`、`MICU_KEYCHAIN_ACCOUNT`；如果客户端通过 wrapper 启动，确认 wrapper 最终执行的就是这个 binary。失败时断开 MCP 后恢复旧 binary 与原配置。
3. 用**真实客户端配置**启动一个新的 stdio 连接，只调用 initialize、tools/list、server_info。核对版本、五工具和 `credentials.status`，不输出 Key；已有 Key 仅经正常产品 loader 读取。连续断开、重连至少三次，正常后台连接不得出现认证窗口，并留意原来每隔几分钟触发弹窗的重连场景。
4. 若状态是 `access_required`，由用户在终端中显式运行**同一已安装产品 binary** 的 `credentials authorize`，沿用客户端配置的相同 env 和自定义 service/account，不将真实 Key 放进 argv、日志或聊天。出现系统授权时只授权该程序。拒绝应一次失败退出，不自动重试；需要恢复时由用户重新发起一次显式操作。随后再次建立真实配置的新 stdio 连接，并重复至少三次重连，确认 `system_store` 且无后台弹窗。
5. 若状态是 `environment`，应继续使用原有环境 Key、不读取钥匙串；不要为验收删除环境 Key 强制触发授权。`missing` 或 `unavailable` 应保留该实际结果并排查配置/服务，不将其记为“已有钥匙串 Key 已恢复”。

实际阶段不得锁定 login Keychain、为制造拒绝反复修改真实条目 ACL，或要求永久允许所有 app。保留原有访问控制；预期授权窗口只能来自用户主动执行的凭据命令。发现任何后台弹窗、错误 binary/版本或无法恢复的凭据状态时停止替换并按保留副本回滚。

记录实际结果、版本/revision、执行主机及未完成项。目前尚无 Mac 执行入口：原生构建及最终产品身份的真实配置验收均未完成。

## 机制依据

现有 `apple-native-keyring-store` 的 macOS 后端使用 User-domain file Keychain 与 `SecKeychainFindGenericPassword`。本次保持同一 API、domain 和条目选择，只通过 `security-framework` 的安全 Rust API 在调用前建立 `SecKeychain::disable_user_interaction` guard；禁止 UI 失败则直接返回，不继续读取。进程内所有凭据读写串行；已被禁用的 UI 状态不会被 guard 恢复成启用。

- [security-framework 安全 API](https://docs.rs/security-framework/3.7.0/security_framework/os/macos/keychain/struct.SecKeychain.html#method.disable_user_interaction)
- [Apple：SecKeychainSetUserInteractionAllowed](https://developer.apple.com/documentation/security/seckeychainsetuserinteractionallowed(_:))

Linux 的既有 Secret Service 适配器仍可能调用 `ensure_unlocked`；本轮没有重写 Linux 后端，`macos_background_ui` 字段只描述 macOS。
