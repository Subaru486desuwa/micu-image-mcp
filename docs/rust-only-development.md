# Rust-only 开发与验收

2026-10-10 起，main 的产品入口、安装器、测试和工程工具均由 Rust 维护。Python 源码、包元数据与解释器依赖退出主线；必要 Shell/PowerShell 下载入口保留。Python 时代的静态 JSON 快照也已删除，需要时从 Git 历史查阅。五个 MCP 工具与现有会话、配置、凭据和安全边界保持兼容。

工程工具属于 workspace 的 `micu-devtools`，通过 `cargo xtask` 调用，不进入产品 Release 二进制。现有子命令只有 `smoke`、`stress`、`source-audit`、`release-check` 和 `maintain-branches`。Rust MSRV 为 1.88。

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo build --locked --workspace
cargo test --locked --workspace --all-targets --all-features
cargo build --locked --release --all-features
cargo xtask source-audit
cargo xtask smoke --binary target/release/micu-image-mcp
cargo xtask release-check --tag v0.4.3
```

Windows 的 binary 路径带 `.exe`。测试通过 Cargo 指定的真实产品 binary 发送 STDIO，缺少 binary 直接失败。离线驱动清空继承环境，使用临时 HOME、独立输出目录、本地 HTTP fixture、占位凭据；不读取个人 API 配置，不向付费服务发请求。新旧 MCP 目录、参数矩阵、HTTP JSON/multipart、重试、响应上限、SSRF、输入/输出路径、持久会话和安装配置都在 Rust suite 中运行。

## 工具迁移映射

| 旧工具/覆盖 | Rust 入口 |
| --- | --- |
| smoke、dry-run | `cargo xtask smoke` |
| 参数矩阵、协议与目录 | `tests/provider_contract.rs`、`tests/mcp_protocol.rs` |
| sessions、paths、installer | `tests/image_sessions.rs`、`tests/input_boundaries.rs`、`tests/installer_cli.rs` |
| 共享锁、STDIO 压力 | `tests/concurrency_stdio.rs`、`tests/rust_lock_multiprocess.rs`、`cargo xtask stress` |
| 独立会话隔离、同一会话竞争 | `tests/image_sessions.rs` |
| 新协议目录缓存字段 | `tests/mcp_protocol.rs` |
| release/branch 编排 | `cargo xtask release-check`、`cargo xtask maintain-branches` |
| runtime/RSS 与会话并发 benchmark、Claude 目录探针、MCP 审计代理、原生客户端 harness、质量矩阵、付费压力、`examples/` 下的在线与配置探针 | 已删除，仓库内无替代入口 |

旧差分与冻结 Python 私有实现测试退出；原先永久 skip 的 38-case 差分和路径 baseline 不计入新验收数量。有效场景改由现行 Rust 公共行为断言维护，不重新生成快照来代替正确性判断。旧 Python 包安装/PEP 668 测试随旧安装产品退出。

2026-12 起，为缩小工程面，需要真实客户端、个人配置或付费凭据的工程工具与全部 `examples/` 一并删除。它们的历史结果保留在相应文档中，按当时日期解读，不视为当前验证。

## 性能与客户端

```bash
cargo xtask stress --processes 4 --rounds 1 --output target/reports/stress.json
```

`stress` 只使用本地 HTTP fixture：标准线路验证每个进程 `n=5` 的并发上游请求，质量线路验证默认跨进程锁使多进程请求串行。报告记录 binary SHA-256、commit、工作树脏状态、主机架构、工具链和各阶段计数/耗时；没有自动性能阈值。

仓库不再提供 runtime/RSS benchmark，也不再提供驱动真实 Claude Code 或 OpenCode 的目录探针、审计代理与原生 harness。历史测量见 [Rust 重写基准](rust-benchmark.md)，真实客户端结论见 [原生 harness 验收](harness-validation.md) 和 [Claude Desktop 兼容性](claude-desktop-compatibility.md)。新协议目录缓存字段由 `tests/mcp_protocol.rs` 离线断言；真实客户端是否注册五个工具，须在原生主机上用实际客户端另行确认。

## 显式在线入口

仓库内没有在线或付费验证入口。单图在线验收、质量矩阵、付费压力、连续编辑验收和原生 harness 的真实图片模式均已删除；CI 与 `cargo test` 只运行离线测试。

付费图片请求仍需用户明确授权。授权后，在真实客户端中调用已安装的 MCP，并人工查看生成图片；不要把凭据写入仓库、命令行参数或报告。历史在线结果见 [会话存储管理](session-storage.md#在线质量档位验证) 和 [多轮编辑](multi-turn-editing.md)。

## 平台与历史

Osaka 是 Linux ARM64，源代码构建和离线验证在该主机执行。正式资产仍为 Linux x86_64、macOS ARM64/x86_64、Windows x86_64；原生 CI 各自 build/test/STDIO smoke，不使用 Linux 来冒充 macOS/Windows 行为。历史性能、客户体验和 live 报告保留其日期与当时工具来源，不视为本次 fresh 验证。当前证据另存 ignored `target/reports/`。

`source-audit` 扫描 Git 管理与未忽略的源文件，拒绝 Python/TS/JS 文件、Python 包元数据和可执行脚本/工作流中的解释器入口；不扫描 ignored 依赖目录或历史分支。独立无 Python 环境验收使用 `devtools/no-python.Dockerfile`，并明确检查 Python/Python3 不存在。

原生 Windows 的系统目录 API 不读取 HOME/LOCALAPPDATA 覆盖值。显式 `MICU_CONTRACT_TESTING=1` 时，测试驱动指定临时 HOME 和数据目录，安装与共享锁验收不会使用个人配置；正常启动继续使用系统目录 API。测试比较规范化路径，包含 macOS 的 /var → /private/var 和 Windows extended path 前缀。

## 实际配置的只读启动验收

仓库不再提供读取个人 Codex 配置的只读探针。需要核对实际安装时，运行已安装的 `micu-image-mcp doctor`，查看客户端配置、版本、接口地址、输出根目录与凭据状态；或在客户端重新连接 MCP 后调用 `server_info`，另外核对五个工具与可用模型目录。两者都不提交图像请求，也不输出 API key。
