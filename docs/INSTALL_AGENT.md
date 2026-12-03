# Agent 安装指南

本文写给代替用户安装或升级米醋画图 MCP 的 Agent（Claude Code、Codex、Cursor 等能执行本地命令的助手）。
用户把 [README](../README.md#方式一发给-agent-安装推荐) 中的提示词发给你后，按以下步骤完成安装。

## 必须遵守

- **不接触 API key**：不要向用户索要 key，不要读取、打印或复述 key，也不要把 key 写进文件、命令参数、环境变量或客户端配置。需要配置 key 时，请用户在自己的终端运行 `credentials set`（见[第 4 步](#4-api-key)）。如果用户在对话中直接发出了 key，不要使用它，并提醒用户：这个 key 已经出现在聊天记录里，建议到米醋后台换一个新 key。
- **只用项目安装器**：用下文的安装命令完成下载、SHA-256 校验和配置写入。安装器只合并 `micu-image` 条目，修改前把原文件备份为 `<原文件名>.bak.<时间戳>.<序号>`，其他 MCP server 和设置保持不变。不要手动改写 `~/.claude.json` 或 `~/.codex/config.toml`。
- **不花钱验证**：只用 `version`、`doctor` 和 `server_info` 确认结果，不调用 `image_*` 工具，也不发起任何生图请求。
- **不打断用户**：不要强制退出或重启正在运行的客户端。需要重连或重启时，在最后提醒用户。
- **遇到阻碍就停下**：沙箱拦截网络或写入 home 目录时，向用户申请权限，不要绕过；安装命令失败时，报告原始错误，不要改用其他来源的程序。

## 1. 确认平台

在哪个系统里运行 MCP 客户端，就在哪个系统里安装：安装器写入的是当前用户 home 下的客户端配置。
WSL 中的 Claude Code / Codex 按 Linux 安装；直接运行在 Windows 上的客户端按 Windows 安装。

| 平台 | 安装方式 |
| --- | --- |
| macOS arm64 / x86_64 | `install.sh` |
| Linux x86_64（含 WSL） | `install.sh` |
| Windows x86_64 | `install.ps1` |
| 其他平台（如 Linux ARM64） | 从源码构建，需要 Rust 1.88+；本机没有 Rust 时，先征得用户同意再安装工具链 |

## 2. 运行安装器

首次安装和升级使用同一条命令。系统凭据中已保存的 key 会被复用。

macOS / Linux：

```bash
curl -fsSL https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.ps1 | iex
```

仅在用户提出要求时调整：

- 只配置 Codex：`| sh -s -- --no-claude`；只配置 Claude Code：`| sh -s -- --no-codex`。
- 自定义接口地址：`| sh -s -- --baseurl <地址>`。
- 自定义图片输出目录：在运行安装器的同一个 shell 中设置 `MICU_SAVE_DIR`，例如 `| MICU_SAVE_DIR="/absolute/path" sh`，或在 PowerShell 中先执行 `$env:MICU_SAVE_DIR = "D:\micu-out"`。

Windows 脚本不接受参数。需要 `--no-claude` 等选项时，按 README「手动下载程序」从最新 Release 下载 `micu-image-mcp-windows-x86_64.exe`，核对 `SHA256SUMS` 后运行 `install --yes <选项>`。

Agent 的命令环境通常没有交互终端。此时安装器跳过 key 输入并继续安装，输出「未检测到 API key，且当前为非交互输入」，这是正常情况，交给第 4 步处理。
如果命令停在 `Micu API Key（输入隐藏，格式 sk-...）` 提示，不要代为输入；结束该命令，请用户在自己的终端运行同一条安装命令。

从源码构建：

```bash
git clone https://github.com/Subaru486desuwa/micu-image-mcp.git
cd micu-image-mcp
cargo build --release --locked
target/release/micu-image-mcp install --yes
```

`install` 会把程序复制到下表的固定安装目录，之后移动或删除源码目录不影响 MCP。

## 3. 核对安装

运行固定安装目录中的程序，不要用临时下载目录或源码目录里的副本：

| 平台 | 命令 |
| --- | --- |
| macOS | `"$HOME/Library/Application Support/micu-image-mcp/bin/micu-image-mcp" doctor` |
| Linux | `"$HOME/.local/share/micu-image-mcp/bin/micu-image-mcp" doctor` |
| Windows | `& "$env:LOCALAPPDATA\micu-image-mcp\bin\micu-image-mcp.exe" doctor` |

成功时输出 `doctor: OK version=... clients=... api_key_configured=... credential_status=...`，记下 `version`、`clients` 和 `api_key_configured`。`doctor` 失败时报告原始错误。
`doctor` 只做无交互读取，在 macOS 上也不会弹出钥匙串授权窗口。

## 4. API key

- `api_key_configured=true`：无需操作。
- `api_key_configured=false`：请用户在自己的终端运行下面的命令，按提示输入 key（输入不回显）。该命令拒绝从参数或管道读取 key，只能由用户本人执行：

  ```bash
  "<第 3 步中的程序路径>" credentials set
  ```

  用户完成后，再运行一次 `doctor`，确认 `api_key_configured=true`。
- macOS 上 key 已保存但程序无权在后台读取时，`doctor` 会提示运行 `credentials authorize`，同样请用户在自己的终端执行。
- 系统没有可用的凭据存储时（如未运行 Secret Service 的 Linux / WSL），`credentials set` 会失败。此时请用户自行在启动客户端的环境中设置 `MICU_API_KEY`，例如写入自己的 shell 配置文件；你不要代写。

## 5. 向用户报告

最后用几句话告诉用户：

- 安装的版本号，以及这次是首次安装还是升级。
- 更新了哪些客户端配置文件，以及安装器输出中 `备份=` 后的备份路径。
- API key 状态，以及用户还需要执行的命令（如有）。
- 重启或重连 Codex / Claude Code 后，让客户端调用 `server_info`，确认 `version` 与 `doctor` 一致。

安装器不会配置以下客户端，用户需要时再告诉他们对应文档：

- Cursor：按 [MCP 使用教程](MCP使用教程.md#22-cursor-手动配置) 写入 `~/.cursor/mcp.json`。
- Claude Desktop 普通 Chat 模式：按[兼容性指南](claude-desktop-compatibility.md)配置。

## 卸载

用户要求卸载时，运行固定安装目录中程序的 `reset --yes`。它只移除 Codex 和 Claude Code 配置中的 `micu-image` 条目；程序、系统凭据、图片和会话都会保留，是否删除由用户决定。
