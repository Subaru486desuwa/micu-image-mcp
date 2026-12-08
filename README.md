<div align="center">
  <h1>米醋画图 MCP</h1>
  <p><strong>把 <a href="https://www.micuapi.ai">米醋</a> 图像接口接入 MCP 客户端的 Rust 单文件服务</strong></p>
  <p>文生图、连续编辑、批量编辑、多图参考、GIF 动图、会话记忆、系统凭据存储，支持 Claude Code、Claude Desktop、Codex、Cursor</p>
  <p>
    <a href="https://github.com/Subaru486desuwa/micu-image-mcp/releases/latest"><img src="https://img.shields.io/github/v/release/Subaru486desuwa/micu-image-mcp?label=Release&color=2563eb" height="20" alt="Release" /></a>
    <a href="https://github.com/Subaru486desuwa/micu-image-mcp/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Subaru486desuwa/micu-image-mcp/ci.yml?branch=main&label=CI" height="20" alt="CI" /></a>
    <img src="https://img.shields.io/badge/Rust-1.88%2B-b7410e" height="20" alt="Rust 1.88+" />
    <img src="https://img.shields.io/badge/MCP-STDIO%20%C2%B7%205%20tools-0f172a" height="20" alt="MCP STDIO, 5 tools" />
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Linux%20%7C%20Windows-475569" height="20" alt="Platform" />
  </p>
  <p><strong>简体中文</strong> | <a href="README.en.md">English</a></p>
  <p>
    <a href="#效果预览">效果预览</a> |
    <a href="#主要功能">主要功能</a> |
    <a href="#安装与卸载">安装与卸载</a> |
    <a href="#使用方式">使用方式</a> |
    <a href="#模型与质量">模型与质量</a> |
    <a href="#尺寸与并发">尺寸与并发</a> |
    <a href="#配置说明">配置说明</a> |
    <a href="#更新日志">更新日志</a>
  </p>
</div>

<p align="center">
  <img src="docs/assets/memory/context-memory-poster.png" alt="Micu Image MCP v0.4.1 上下文记忆海报：沿用同一只小猫，继续细化图片" width="100%" />
</p>

> 无参数运行即启动 STDIO MCP 服务，不需要 Python。API key 从环境变量或系统安全凭据读取，不写入客户端配置；图片只保存到输出根目录，输入路径、下载域名、响应大小和图片格式都有校验。

---

## 效果预览

先生成一只小猫，再修改它的飞行装备。中途另开会话生成海景，之后回到小猫会话，把背景改成日落。
客户端传入对应的会话 ID，MCP 就会携带该版本的图片、成功编辑历史和有效约束。

![四次真实 MCP 调用：小猫会话 A 的 r1、r2，海景会话 B 的 r1，再返回 A 的 r3](docs/assets/memory/four-turn-demo.png)

| 你说的话 | 图片会话 | MCP 的处理 |
| --- | --- | --- |
| “生成一只小猫跳伞。” | A · r1 | 建立新会话，保存首张图和描述 |
| “给它换一种飞行装备。” | A · r2 | 上传 A 的上一版图片，携带主角要求和有效约束 |
| “另外生成一张独立海景人像。” | B · r1 | 新建 B，使用这个主题自己的图片与约束 |
| “回到刚才的小猫，把背景改成日落。” | A · r3 | 返回 A，从 A 的成功历史继续编辑 |

这四张图来自 2026-10-09 在 Osaka 上通过 OpenCode、DeepSeek Flash 和本项目调用米醋主站的验收。
海景请求失败一次，调整提示后重试成功，失败没有推进会话版本。第二张实际画出了硬质滑翔翼；
随后人工补充软翼形态约束，得到海报使用的 A · r4。海报与四步图分别标明版本，完整来源见[配图说明](docs/assets/memory/README.md)。

[下载海报 PNG](docs/assets/memory/context-memory-poster.png) · [可编辑 SVG](docs/assets/memory/context-memory-poster.svg) · [四步示例大图](docs/assets/memory/four-turn-demo.png)

---

## 主要功能

- **五个 MCP 工具**：生成、单图编辑、批量编辑、多图参考和 `server_info` 自检，覆盖从一句话出图到批量修图的常见流程。
- **连续编辑与会话记忆**：沿用同一个 `session_id` 即可在上一版图片上继续修改，不同主题互不干扰；会话保存在本机，重启后可续，`parent_revision` 可从旧版本分支。
- **GPT Image 2.6 默认模型**：文生图默认 2.6 Flare，编辑类默认 2.6 Sunburst；2.6 OpenAI 线路、2.5、`gpt-image-2` 与 Seedream 文生图可显式选择。
- **GIF 动图**：2.6 无后缀模型支持 `output_format=gif`，保存时按文件内容判定格式并校验全部帧。
- **按尺寸路由与限流**：1K 标准线路最多 5 并发；Sunburst 与 2K/4K 串行，并用跨进程锁保证整机同一时刻只有一张大图进入上游。
- **凭据与路径安全**：API key 存入 macOS Keychain、Windows Credential Manager 或 Linux Secret Service；输出根目录、可选输入白名单和可信下载域名限制文件读写与下载范围。
- **一键安装**：把提示词发给 Agent 代为安装，或自己运行安装脚本；程序用 Release 的 `SHA256SUMS` 校验，自动写入 Codex 和 Claude Code 配置。

### 工具一览

| 工具 | 说明 |
| --- | --- |
| `image_generate` | 根据文字生成图片，默认 Flare；传入已有会话 ID 时继续编辑 |
| `image_edit` | 根据一张参考图和指令编辑图片，默认 Sunburst，支持蒙版 |
| `image_batch_edit` | 对最多 20 张图片分别应用同一条指令，默认 Sunburst 串行处理 |
| `image_multi_reference` | 同时参考 2 到 10 张图片生成一张新图，默认 Sunburst |
| `server_info` | 查看当前版本、接口地址、模型、尺寸规则、重试策略和安全限制 |

---

## 安装与卸载

> 环境要求：需要米醋 API key（`sk-` 开头）。预编译程序覆盖 macOS（arm64 / x86_64）、Linux x86_64 和 Windows x86_64；Linux ARM64 等其他平台需从源码构建（Rust 1.88+）。
> 历史 Python 实现保留在 [`python-reference`](https://github.com/Subaru486desuwa/micu-image-mcp/tree/python-reference) 分支，不参与当前构建或发布。

### 方式一：发给 Agent 安装（推荐）

把下面这段话发给 Claude Code、Codex 或其他能执行本地命令的 Agent，首次安装和升级都适用：

```text
请帮我安装或升级米醋画图 MCP：https://github.com/Subaru486desuwa/micu-image-mcp
先阅读 https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/docs/INSTALL_AGENT.md 并按其中步骤操作。
使用项目提供的安装脚本，只更新 micu-image 的 MCP 配置，保留其他 MCP server 和已有设置。
不要向我索要 API key，也不要把 key 写进任何文件或命令；需要配置 key 时，告诉我在自己的终端运行哪条命令。
不要发起付费生图请求。安装后用 doctor 核对版本并告诉我结果；需要重启或重连客户端时，最后提醒我。
```

Agent 不会接触 API key。首次安装时，按 Agent 的提示在自己的终端运行一次 `credentials set` 输入 key 即可。
详细步骤见 [Agent 安装指南](docs/INSTALL_AGENT.md)。

### 方式二：一键脚本安装

macOS / Linux：

```bash
curl -fsSL https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.ps1 | iex
```

脚本识别当前平台，从最新 GitHub Release 下载程序，用该 Release 的 `SHA256SUMS` 校验后执行 `install --yes`。
安装器默认写入 Codex 和 Claude Code 的 `micu-image` 配置，Claude Code 使用 `~/.claude.json`。
Claude Desktop 普通 Chat 模式需要[单独配置](#claude-desktop)。

API key 不写入客户端配置文件：

- 安装器先检查 `MICU_API_KEY` 和系统安全凭据存储。
- 首次安装且都未配置时，在交互式终端中提示输入一次，输入内容不回显。
- 通过 `sk-` 前缀、20 到 512 字符长度和 ASCII 字符集校验后，存入 macOS Keychain、Windows Credential Manager 或 Linux Secret Service，供 MCP 启动时读取。

默认接口地址为 `https://www.micuapi.ai`；自定义地址使用 `--baseurl` 或 `MICU_BASEURL`。
macOS / Linux 上只配置 Codex 时，给安装器传入 `--no-claude`：

```bash
curl -fsSL https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.sh \
  | sh -s -- --no-claude
```

脚本源码在 [`scripts/install.sh`](scripts/install.sh) 和 [`scripts/install.ps1`](scripts/install.ps1)，可先审阅再执行。

### 方式三：手动下载程序

从 [最新 Release](https://github.com/Subaru486desuwa/micu-image-mcp/releases/latest) 下载平台对应文件并核对 `SHA256SUMS`：

```bash
chmod +x /absolute/path/micu-image-mcp   # macOS/Linux
MICU_SAVE_DIR="$HOME/Pictures/micu-out" \
/absolute/path/micu-image-mcp install --yes
```

`install` 将程序复制到当前用户的固定安装目录，并让 Codex 和 Claude Code 使用该副本。移动源码仓库或执行 `cargo clean` 不影响已安装的 MCP。

| 平台 | 安装位置 |
| --- | --- |
| macOS | `~/Library/Application Support/micu-image-mcp/bin/micu-image-mcp` |
| Linux | `~/.local/share/micu-image-mcp/bin/micu-image-mcp` |
| Windows | `%LOCALAPPDATA%\micu-image-mcp\bin\micu-image-mcp.exe` |

常用命令：

```bash
micu-image-mcp                 # 等同 serve，STDIO MCP
micu-image-mcp serve
micu-image-mcp install --yes --no-claude
micu-image-mcp install --yes --binary-path /path/to/downloaded/binary
micu-image-mcp install --yes --dev --binary-path "$PWD/target/release/micu-image-mcp"
micu-image-mcp reset --yes
micu-image-mcp doctor
micu-image-mcp version
```

### 方式四：从源码构建

需要 Rust 1.88 或更新版本。Linux ARM64 等没有预编译包的平台也使用此方式。源码开发时，可让客户端直接使用编译产物：

```bash
cargo build --release
MICU_SAVE_DIR="$HOME/Pictures/micu-out" \
target/release/micu-image-mcp install --yes --dev \
  --binary-path "$PWD/target/release/micu-image-mcp"
```

### 验证安装

安装后让客户端调用 `server_info`，确认版本、`available_models`、接口地址、输出根目录和 `api_key_configured`。
也可在终端检查配置，或从源码仓库运行离线 MCP 检查：

```bash
micu-image-mcp doctor
cargo xtask smoke --binary /absolute/path/micu-image-mcp
```

### 更新、回滚与卸载

- **更新**：已安装的 MCP 不会自动更新。把方式一的提示词再发给 Agent，或重新运行方式二的安装命令即可。已保存的 API key 不用重新输入，macOS 可能重新询问一次钥匙串授权。完成后重新连接 MCP，调用 `server_info` 确认 `version`。
- **回滚**：恢复可信程序和安装器生成的配置备份，保留图片和会话。完整说明见[迁移与回滚](docs/migration-from-python.md)。
- **卸载**：`micu-image-mcp reset --yes` 只从 Codex 和 Claude Code 配置中移除 `micu-image`，保留其他 MCP server；加 `--no-codex` 或 `--no-claude` 可只处理其中一个客户端。程序、系统凭据、图片和会话不会被删除，如需彻底清理，手动删除上表的安装目录，并在系统凭据管理器中删除 service 为 `micu-image-mcp` 的条目。

---

## 使用方式

第一次使用前，让客户端调用 `server_info`，确认当前配置和工具能力。
Cursor、Claude Code 和 Codex 的配置、工具选择，以及 Clash/Surge fake-ip 导致的图片下载问题，见 [MCP 使用教程](docs/MCP使用教程.md)。

### 连续编辑

1. 首次生成或编辑时，给 `image_generate` 或 `image_edit` 传入 `session_id="new"`，由客户端保存返回的 `session.id`。生成会话要求 `n=1`。
2. 继续修改时，传入原 ID 和本轮指令。省略 `model`、`size`、`quality` 时继承所选版本的参数；MCP 上传该版本图片并携带其编辑上下文。
3. 新主题使用 `"new"`，回到旧图使用原 ID。[效果预览](#效果预览)中的 `A`、`B` 是简称，实际 ID 形如 `edit_<32位十六进制>`。
4. 会话保存在运行 MCP 的电脑上。重启后保留原 ID、输出根目录和对应图片，即可继续。指定 `parent_revision` 可从旧版本创建分支。

客户端或模型负责选择会话，MCP 按传入的 ID 读取记录，不会自动接收完整聊天历史。
省略 `session_id` 时按单次调用处理，不保存会话。图片成功保存并提交会话记录后才推进版本；同一会话正在修改时，另一调用会返回忙。
支持范围和存储管理见[连续编辑指南](docs/multi-turn-editing.md)和[会话存储说明](docs/session-storage.md)。

---

## 模型与质量

| 模型 | 用途 |
| --- | --- |
| `gpt-image-2.6-flare` | 文生图默认模型 |
| `gpt-image-2.6-sunburst` | 编辑、批量编辑和多图参考的默认模型 |
| `gpt-image-2.6-flare-openai` | 2.6 Flare 的 OpenAI 线路，按 token 计费，需显式选择 |
| `gpt-image-2.6-sunburst-openai` | 2.6 Sunburst 的 OpenAI 线路，按 token 计费，需显式选择 |
| `gpt-image-2.5-flare` | 上一代 Flare，需显式选择 |
| `gpt-image-2.5-sunburst` | 上一代 Sunburst，需显式选择 |
| `gpt-image-2` | 标准线路；2K/4K 自动切换到 `gpt-image-2-openai` |
| `gpt-image-2-openai` | 历史质量线路 |
| `doubao-seedream-5-5-261028` | Seedream 文生图，需显式选择；仅用于 `image_generate` |

- **手动目录**：MCP 不请求 `/v1/models`。`server_info` 的 `available_models` 是受支持的模型列表，不保证当前凭据或上游线路可用。新增模型 ID 需要手动更新目录，默认选择不会随网络目录变化而切换。Grok 生图已永久移除。
- **2.6 OpenAI 线路**：`gpt-image-2.6-flare-openai`、`gpt-image-2.6-sunburst-openai` 是独立模型，不是 2.6 的别名，两边互不补试。米醋按 token 计费（无后缀 2.6 按次计费），`quality` 可选 `auto`、`low`、`medium`、`high`，`output_format` 不含 `gif`。并发策略随家族：Flare 线路 1K 可并发，Sunburst 线路串行。
- **Seedream**：只做文生图。请求固定关闭上游默认的「AI生成」水印；没有 `quality` 参数，传入会被忽略并在 `notes` 中说明；`output_format` 仅 `png` / `jpeg`；总像素须在 921,600 到 4,624,220 之间（最高约 2K，不支持 4K），任意尺寸 `n>1` 最多 5 并发。上游的编辑接口会忽略输入图，所以编辑、批量编辑和多图参考拒绝该模型；编辑由它开始的会话时，需显式传入可编辑的 `model`。
- **旧 ID 兼容**：带 `-openai` 后缀的 2.5 Flare/Sunburst 配置和图片会话继续可用，先请求无后缀 ID；只有上游明确返回模型不存在、不支持或无可用渠道时，才用带后缀 ID 补试一次。2.6 没有后缀别名，被上游拒绝时直接返回错误，不会改用 2.5。`gpt-image-2` 与 `gpt-image-2-openai` 不是别名，各自保留尺寸路由与显式选择。
- **不切换模型的情况**：网络异常、超时、认证、限流、余额、内容审核、普通服务错误以及图片下载/解析失败。`notes` 说明补试，结果及会话记录实际使用的 ID。
- **返回格式**：Flare、Sunburst 不发送 `response_format`，直接保存上游返回的 base64 或 URL 图片；下载或解析失败时，不会换格式重复提交生图请求。
- **输出格式**：`image_generate` 与 `image_edit` 可选 `output_format`（`png`、`jpeg`、`webp`；`gif` 仅 2.6），省略时不发送。`saved[].format` 与扩展名由文件内容决定，与请求不一致时 `notes` 会提示。
- **接口**：所有图像工具只走 `/v1/images/generations` 或 `/v1/images/edits`，不调用 Responses API。

<details>
<summary><strong>GIF 动图：触发方式、尺寸与会话限制</strong></summary>

- **触发**：动图由 prompt 触发。要 GIF 时必须在 prompt 中明确要求动画，只传 `output_format=gif` 可能返回静态图，省略该参数也可能返回 GIF。`output_format` 只是请求值，结果以 `saved[].format` 为准。
- **校验**：GIF 校验全部帧并返回 `saved[].frame_count`，`actual_size` 为画布尺寸，上限 1024 帧、2^30 合成像素，超出画布的帧会被拒绝。
- **尺寸与时序**：GIF 尺寸由上游决定，通常约 414×414，不保证遵循 `size`，个别结果比例可超过 3:1，以 `saved[].actual_size` 为准。`notes` 只说明实际尺寸，不会建议换用不支持 GIF 的线路；`size_honored` 仍如实返回。帧数、帧间隔和循环由上游决定：直接发送 `frame_count`、`frame_duration_ms` 时上游会接受但不按请求生效，因此 MCP 不提供这些参数。`size` 的本地校验与静态图相同：返回约 400 像素的 GIF，不代表可以请求 `400x400`。
- **会话**：GIF 不能作为编辑输入。会话可用 `parent_revision` 选择非 GIF 版本，或把图片转换为 PNG/JPEG/WebP 后用 `session_id="new"` 开始新会话。

</details>

<details>
<summary><strong>在线实测记录</strong></summary>

#### 2.6 线路

2026-11-05，MCP 与 HTML 在米醋主站共完成 15 次 2.6 图像调用，全部返回 HTTP 200，覆盖 Flare 和 Sunburst 的生成、PNG → GIF 编辑以及 HTML 批处理编辑。

| 调用 | 结果 |
| --- | --- |
| 13 次动画提示词（12 次带 `output_format=gif`） | 全部为无限循环的多帧 GIF：8、9 或 16 帧，周期 1.92–2.25 秒 |
| 动画提示词，省略 `output_format`（1 次，已含在上行） | GIF，411×412 |
| 静态提示词 + `output_format=gif`（1 次） | PNG，1254×1254 |
| 静态提示词，省略 `output_format`（1 次） | PNG，1254×1254 |

请求 `1024x1024` 的 GIF 实际尺寸从 215×882 到 444×395，最大比例约 4.1:1；请求 `1536x1024` 得到 384×267。两次触发对照各只有一次调用。

同日另一份 `quality=low` 批量报告共 18 次生成请求，17 次成功。静态 PNG 在 1536×1024、2048×2048、3840×2160 三个尺寸都按请求返回，这与上表 `1024x1024` 返回 1254×1254 不同。11 个 GIF 请求 512×512 或 1024×1024 时实际边长为 410–414 像素；`frame_count` 为 9–64、`frame_duration_ms` 为 200 或 500 时，实际都是 8–9 帧、每帧 180 ms。Flare 的 32 帧请求约 94 秒后连接中断，没有拿到文件，也无法确认是否计费。

GIF 输入、GIF 2K/4K 和 `low` 以外的 `quality` 档位未做验收。

2026-11-19，按米醋画图 HTML 的请求格式，`gpt-image-2.6-flare-openai` 生图与 `gpt-image-2.6-sunburst-openai` 单图编辑各调用一次，均返回 HTTP 200 和 1024×1024 PNG，请求为 `quality=low` 并省略 `response_format`。响应以 `b64_json` 返回图片，并带 `usage`（两次输出均为 824 个图像 token）。其他 `quality` 档位、`jpeg` / `webp`、2K/4K、mask 和多图参考未做验收。

#### 2.5 及更早线路

2026-10-16，v0.4.3 Release 候选在米醋主站完成默认 Flare 生图与重启后的会话编辑，两次 Images 请求均返回 HTTP 200 和 1024×1024 图片，均省略 `quality` 与 `response_format`。

2026-10-09 米醋主站的 1K 生成与单图编辑实测结果如下：

| 模型 | 实测可用的 `quality` | 限制 |
| --- | --- | --- |
| 2.5 Flare / Sunburst | `low`、`auto` 或省略 | `medium`、`high`、`xhigh`、`max` 返回 HTTP 400，上游提示只支持 `low` |
| `gpt-image-2` | `low`、`medium`、`high`、`auto` 或省略 | 2K/4K 会自动切换到 `gpt-image-2-openai`，需确认凭据支持该模型 |
| `gpt-image-2-openai` | 未验证 | 当次凭据的模型列表未包含该模型 |

这些结果对应当时的线路和凭据，2.5 Flare 使用改名前的 ID；完整记录见[在线质量档位验证](docs/session-storage.md#在线质量档位验证)。
工具保留完整参数选项（Flare/Sunburst 另接受 `xhigh`、`max`），以兼容其他线路或后续支持。

</details>

---

## 尺寸与并发

所有模型的 `size` 都先通过以下校验（Seedream 另有更窄的像素范围，见[模型与质量](#模型与质量)）：

- 宽和高必须是 16 的倍数。
- 每条边在 256 到 3840 之间，长宽比不超过 3:1。
- 总像素在 655,360 到 8,294,400 之间。

常用 `size` 值：

| 档位 | 推荐值 |
| --- | --- |
| 1K | `1024x1024`, `1280x720`, `720x1280`, `1024x1536`, `1536x1024` |
| 2K | `2048x2048`, `2048x1152`, `1152x2048` |
| 4K | `3840x2160`, `2160x3840` |

路由与并发：

| 场景 | 处理方式 |
| --- | --- |
| 1K 标准线路（Flare、`gpt-image-2`） | `image_generate` 的 `n>1` 与 `image_batch_edit` 最多 5 并发 |
| Sunburst、`gpt-image-2-openai`，或任意 2K/4K | 逐个串行；`image_batch_edit` 相邻图片间隔 1.5s |
| 2K/4K 生成 | 强制 `n=1` |
| 2K/4K 请求 | 通过进程内与跨进程锁排队，整机同一时刻只有一张进入上游 |
| `gpt-image-2` 的 2K/4K | 自动切换到 `gpt-image-2-openai`；Flare / Sunburst 保持所选模型 |

单图编辑、批量编辑和多图参考使用 `/v1/images/edits`。实际保存尺寸以每张图片的 `saved.actual_size` 为准，生成工具的 `saved` 是列表。

---

## 配置说明

### 环境变量

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MICU_API_KEY` | 空 | 米醋 Image2 通道的 API key |
| `MICU_BASEURL` | `https://www.micuapi.ai` | 图像接口地址 |
| `MICU_KEYCHAIN_SERVICE` | `micu-image-mcp` | 系统安全凭据的 service 名称 |
| `MICU_KEYCHAIN_ACCOUNT` | `image2-api-key` | 系统安全凭据的 account 名称 |
| `MICU_MODEL` | 空 | 可选全局覆盖；未设置时生成默认 2.6 Flare，编辑类默认 2.6 Sunburst |
| `MICU_SAVE_DIR` | `~/Pictures/micu-out` | 默认输出目录 |
| `MICU_SAVE_DIR_ROOT` | 同输出目录 | 输出安全根目录 |
| `MICU_INPUT_ROOT` | 空（不限制） | 可选输入图片白名单根；启用后阻止路径/符号链接逃逸 |
| `MICU_USE_SHELL_PROXY` | `0` | 设为 `1` 才读取进程环境中的代理设置 |
| `MICU_RESPONSE_FORMAT` | `auto` | 仅 `gpt-image-2` 与 `gpt-image-2-openai` 使用，可选 `auto`、`url`、`b64_json`；Flare、Sunburst 不发送此参数，按上游返回保存 |
| `MICU_TRUSTED_DOWNLOAD_HOSTS` | `oss.filenest.top,volces.com` | 可信下载域名，逗号分隔 |
| `MICU_ALLOW_FAKE_IP_DOWNLOAD` | `1` | 仅允许可信域名使用 198.18.0.0/15 fake-ip 下载 |

路径基准在 MCP 启动时确定。相对 `MICU_SAVE_DIR` 和工具的 `save_dir` 以输出根目录为基准；
设置 `MICU_INPUT_ROOT` 时，相对输入路径以该目录为基准，否则以启动时的工作目录为基准。
路径只展开 `~`、`~/...` 和 Windows 的 `~\...`，拒绝 `~someone`。

### 手动配置客户端

安装器已写入配置时无需手动操作。以下 JSON/TOML 不保存 API key，凭据由 MCP 进程环境、系统安全凭据存储或工具的 `api_key` 参数提供。

<details>
<summary><strong>Claude Code（JSON）</strong></summary>

```json
{
  "mcpServers": {
    "micu-image": {
      "command": "/absolute/path/micu-image-mcp",
      "args": [],
      "env": {
        "MICU_SAVE_DIR": "/Users/you/Pictures/micu-out",
        "MICU_SAVE_DIR_ROOT": "/Users/you/Pictures/micu-out"
      }
    }
  }
}
```

</details>

<details>
<summary><strong>Codex（TOML）</strong></summary>

```toml
[mcp_servers.micu-image]
command = "/absolute/path/micu-image-mcp"
args = []

[mcp_servers.micu-image.env]
MICU_SAVE_DIR = "/Users/you/Pictures/micu-out"
MICU_SAVE_DIR_ROOT = "/Users/you/Pictures/micu-out"
```

Codex 桌面、CLI 和 IDE 扩展共享 `~/.codex/config.toml`；修改后重启客户端。

</details>

将 `command` 替换为实际程序路径，并按需调整输出目录。Windows 路径建议用 TOML 单引号字符串，
例如 `'C:\Users\you\AppData\Local\micu-image-mcp\bin\micu-image-mcp.exe'`；使用双引号时必须转义反斜杠。
安装器会处理路径转义并校验配置。

### macOS Keychain

macOS 后台启动（包括 `serve`、`doctor`）只尝试无交互读取，钥匙串锁定或程序未获授权时不会弹密码窗口。MCP 仍能连接；`server_info.credentials.status` 会说明凭据状态，生图请求会提示恢复方法。

需要授权已有 Key 时，在终端运行 **客户端配置中同一个可执行文件**：

```bash
"$HOME/Library/Application Support/micu-image-mcp/bin/micu-image-mcp" credentials authorize
# 首次设置或更换 Key：隐藏输入并保存到系统安全凭据，不改客户端配置
"$HOME/Library/Application Support/micu-image-mcp/bin/micu-image-mcp" credentials set
```

- 只有这些显式操作和安装器可以发起授权；拒绝后立即退出，不自动重试。
- `authorize` 会再次验证无交互读取，验证成功后重连 MCP。
- 升级未稳定签名的程序可能使系统重新要求授权，但后台不会因此循环弹窗。
- `MICU_API_KEY` 非空时优先使用环境变量，不访问钥匙串。

<details>
<summary><strong>使用自定义凭据项</strong></summary>

默认凭据项为 service=`micu-image-mcp`、account=`image2-api-key`。已有自定义项可保留以下配置；执行上述命令时也要设置相同的 `MICU_KEYCHAIN_SERVICE` 和 `MICU_KEYCHAIN_ACCOUNT`：

```toml
[mcp_servers.micu-image]
command = "/Users/you/Library/Application Support/micu-image-mcp/bin/micu-image-mcp"
args = []

[mcp_servers.micu-image.env]
MICU_KEYCHAIN_SERVICE = "ai.micuapi.mcp"
MICU_KEYCHAIN_ACCOUNT = "your-macos-account"
MICU_SAVE_DIR = "/Users/you/Pictures/micu-out"
MICU_SAVE_DIR_ROOT = "/Users/you/Pictures/micu-out"
```

</details>

### Claude Desktop

v0.4.1 已修复 [issue #11](https://github.com/Subaru486desuwa/micu-image-mcp/issues/11) 的 `Connected · 0 tools`。
升级客户端实际启动的程序，重新连接 MCP，再调用 `server_info` 确认版本。

Desktop 的 Code 模式读取 `~/.claude.json`；普通 Chat 模式使用独立的 `claude_desktop_config.json`，
当前安装器不会自动写入后者。[兼容性指南](docs/claude-desktop-compatibility.md)包含根因、两种模式的配置和测试范围。

---

## 开发与验证

当前主线使用 Rust 离线测试，通过真实 MCP STDIO 和本地 HTTP 替身检查工具协议、请求参数、
图片下载、路径限制、会话恢复、失败处理和安装配置。离线测试不产生图像费用，不能代替实际图片的视觉验收。
仓库内不提供在线或付费验证入口；视觉验收需另行授权，在真实客户端中调用已安装的 MCP。
完整检查命令见 [Rust-only 开发与验收](docs/rust-only-development.md)，贡献流程见 [CONTRIBUTING.md](CONTRIBUTING.md)。

> MCP 使用 UTF-8 JSON 发送中文。自行编写 PowerShell 测试脚本时，先设置 `$OutputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()`，避免旧 PowerShell 在管道中把中文变成 `?`。

<details>
<summary><strong>工程文档与历史验收记录</strong></summary>

- [Rust-only 开发与验收](docs/rust-only-development.md)
- [Rust / Python 历史性能基准](docs/rust-benchmark.md)
- [v0.4.1 调试笔记](docs/v0.4.1-debugging-notes.md)
- [原生 harness 验收与耗时优化](docs/harness-validation.md)
- [Rust 兼容性矩阵](docs/rust-compatibility-matrix.md)
- [安全审计](docs/rust-security-review.md)
- [Python → Rust 迁移与回滚](docs/migration-from-python.md)
- [贡献与本地验证](CONTRIBUTING.md)

v0.4.1 的调试与验收另见[当时的完整 CI](https://github.com/Subaru486desuwa/micu-image-mcp/actions/runs/37884013213)和
[发布流程](https://github.com/Subaru486desuwa/micu-image-mcp/actions/runs/37884913631)。
这些记录包含迁移前的 Python 测试和性能数据，不代表当前主线的测试数量或最新平台验证结果；
当时 MacBook 的五工具、协议与 `server_info` 检查通过，Claude Desktop 窗口生图验收仍需由用户完成。

</details>

---

## 更新日志

升级方式见[更新、回滚与卸载](#更新回滚与卸载)。各版本完整说明在 [`docs/releases/`](docs/releases/) 和 [GitHub Releases](https://github.com/Subaru486desuwa/micu-image-mcp/releases)。

### [v0.7.1](docs/releases/v0.7.1.md) · 2026-11-20

- 新增 `gpt-image-2.6-flare-openai`、`gpt-image-2.6-sunburst-openai` 两条按 token 计费的独立线路，需显式选择，默认模型不变。

### [v0.7.0](docs/releases/v0.7.0.md) · 2026-11-17

- 新增 Seedream 文生图 `doubao-seedream-5-5-261028`，默认关闭「AI生成」水印，编辑类工具拒绝该模型。
- `MICU_TRUSTED_DOWNLOAD_HOSTS` 默认值增加 `volces.com`；会话续作失败时返回更完整的结果。

### [v0.6.0](docs/releases/v0.6.0.md) · 2026-11-05

- 默认模型升级到 GPT Image 2.6：文生图默认 Flare，编辑类默认 Sunburst。
- `image_generate` 与 `image_edit` 新增 `output_format`，支持 GIF 动图。

### [v0.5.3](docs/releases/v0.5.3.md) · 2026-11-02

- 2K/4K 批量编辑改为逐张串行；模型路由规则集中维护。

### [v0.5.2](docs/releases/v0.5.2.md) · 2026-10-23

- 模型目录改为手动维护，不再请求 `/v1/models`；上游明确拒绝时才用带 `-openai` 后缀的旧 ID 补试一次。
