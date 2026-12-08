<div align="center">
  <h1>Micu Image MCP</h1>
  <p><strong>A single-executable Rust server that brings <a href="https://www.micuapi.ai">Micu's</a> image API to MCP clients</strong></p>
  <p>Text-to-image, multi-turn editing, batch editing, multi-reference generation, GIF output, session memory, and system credential storage for Claude Code, Claude Desktop, Codex, and Cursor</p>
  <p>
    <a href="https://github.com/Subaru486desuwa/micu-image-mcp/releases/latest"><img src="https://img.shields.io/github/v/release/Subaru486desuwa/micu-image-mcp?label=Release&color=2563eb" height="20" alt="Release" /></a>
    <a href="https://github.com/Subaru486desuwa/micu-image-mcp/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Subaru486desuwa/micu-image-mcp/ci.yml?branch=main&label=CI" height="20" alt="CI" /></a>
    <img src="https://img.shields.io/badge/Rust-1.88%2B-b7410e" height="20" alt="Rust 1.88+" />
    <img src="https://img.shields.io/badge/MCP-STDIO%20%C2%B7%205%20tools-0f172a" height="20" alt="MCP STDIO, 5 tools" />
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Linux%20%7C%20Windows-475569" height="20" alt="Platform" />
  </p>
  <p><a href="README.md">简体中文</a> | <strong>English</strong></p>
  <p>
    <a href="#preview">Preview</a> |
    <a href="#features">Features</a> |
    <a href="#installation">Installation</a> |
    <a href="#usage">Usage</a> |
    <a href="#models-and-quality">Models</a> |
    <a href="#sizes-and-concurrency">Sizes</a> |
    <a href="#configuration">Configuration</a> |
    <a href="#changelog">Changelog</a>
  </p>
</div>

<p align="center">
  <img src="docs/assets/memory/context-memory-poster.png" alt="Micu Image MCP v0.4.1 session memory poster: continuing to edit the same kitten" width="100%" />
</p>

> Running the executable without arguments starts the STDIO MCP service; Python is not required. API keys come from the environment or the system credential store and are never written to client configuration. Images are saved only under the output root, and input paths, download hosts, response size, and image formats are all validated.

Linked guides and the text in the example images are in Chinese unless otherwise indicated.

---

## Preview

Generate a kitten, then change its flight equipment. Start a separate session for a seaside portrait, then return to the kitten and change the background to a sunset. The client passes the matching session ID, and the server includes that revision's image, successful editing history, and current constraints.

![Four real MCP calls: kitten session A at r1 and r2, seaside session B at r1, then back to A at r3](docs/assets/memory/four-turn-demo.png)

| Your request | Image session | What the server does |
| --- | --- | --- |
| "Generate a kitten parachuting." | A · r1 | Creates a session and saves the first image and description |
| "Give it different flight equipment." | A · r2 | Uploads A's previous image with the subject requirements and current constraints |
| "Create a separate seaside portrait." | B · r1 | Creates B with its own image and constraints |
| "Back to the kitten. Change the background to a sunset." | A · r3 | Continues editing from A's successful history |

These images came from live validation on 2026-10-09 in Osaka, using OpenCode, DeepSeek Flash, and this server to call Micu's main endpoint. The seaside request failed once and succeeded after a prompt adjustment; the failure did not advance the session revision. The second image depicted a rigid hang glider. A later manual instruction specified a soft wing, producing A · r4, the image used in the poster. The poster and four-turn demo identify their revisions separately. See the [image provenance notes](docs/assets/memory/README.md).

[Download the poster PNG](docs/assets/memory/context-memory-poster.png) · [Editable SVG](docs/assets/memory/context-memory-poster.svg) · [Full-size four-turn demo](docs/assets/memory/four-turn-demo.png)

---

## Features

- **Five MCP tools**: generation, single-image editing, batch editing, multi-reference generation, and a `server_info` self-check, covering everything from one-line prompts to batch retouching.
- **Multi-turn editing with session memory**: reuse a `session_id` to keep editing the previous image while separate tasks stay isolated. Sessions live on the local machine, survive restarts, and can branch from older revisions with `parent_revision`.
- **GPT Image 2.6 by default**: text-to-image defaults to 2.6 Flare and editing tools to 2.6 Sunburst. The 2.6 OpenAI routes, 2.5, `gpt-image-2`, and Seedream text-to-image are available on request.
- **GIF output**: unsuffixed 2.6 models accept `output_format=gif`; saved files are classified by content and every frame is validated.
- **Size-aware routing and throttling**: 1K standard routes run up to 5 requests at once. Sunburst and 2K/4K run serially, and a cross-process lock lets only one large image reach the backend at a time per machine.
- **Credential and path safety**: API keys live in macOS Keychain, Windows Credential Manager, or Linux Secret Service. The output root, optional input root, and trusted download hosts bound what the server reads, writes, and downloads.
- **One-step installation**: hand a prompt to your agent or run the install script yourself; the executable is verified against the release's `SHA256SUMS`, and Codex and Claude Code are configured automatically.

### Tools

| Tool | Description |
| --- | --- |
| `image_generate` | Generates images from text using Flare by default; continues editing when given an existing session ID |
| `image_edit` | Edits an image using one reference and an instruction; defaults to Sunburst and supports a mask |
| `image_batch_edit` | Applies the same instruction to each of up to 20 images separately; defaults to serial processing with Sunburst |
| `image_multi_reference` | Creates one image using 2 to 10 reference images together; defaults to Sunburst |
| `server_info` | Reports the running version, API endpoint, models, size rules, retry policy, and safety limits |

---

## Installation

> Requirements: a Micu API key (starting with `sk-`). Prebuilt executables cover macOS (arm64 / x86_64), Linux x86_64, and Windows x86_64; build from source (Rust 1.88+) on other platforms such as Linux ARM64.
> The historical Python implementation remains on the [`python-reference`](https://github.com/Subaru486desuwa/micu-image-mcp/tree/python-reference) branch and is excluded from current builds and releases.

### Option 1: Ask an agent to install it (recommended)

Send the following to Claude Code, Codex, or another agent that can run local commands. It works for both first installs and upgrades:

```text
Please install or upgrade Micu Image MCP for me: https://github.com/Subaru486desuwa/micu-image-mcp
First read https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/docs/INSTALL_AGENT.md and follow its steps.
Use the project's install script, update only the micu-image MCP configuration, and keep other MCP servers and existing settings.
Do not ask me for the API key or put it in any file or command; if a key is needed, tell me which command to run in my own terminal.
Do not make paid image requests. Afterward, check the version with doctor and report the result; remind me at the end if I need to restart or reconnect my client.
```

The agent never handles your API key. On a first install, run `credentials set` once in your own terminal when the agent asks, and enter the key there.
See the [agent installation guide](docs/INSTALL_AGENT.md) for the detailed steps.

### Option 2: Install with a script

macOS / Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.ps1 | iex
```

The script detects your platform, downloads the executable from the latest GitHub Release, verifies it against that release's `SHA256SUMS`, and runs `install --yes`. By default, the installer adds the `micu-image` configuration to Codex and Claude Code. Claude Code uses `~/.claude.json`. Claude Desktop's regular Chat mode needs [separate configuration](#claude-desktop).

The installer never writes API keys to client configuration files:

- It checks `MICU_API_KEY` and the system credential store first.
- If neither has a key on first installation, it prompts once in an interactive terminal without echoing your input.
- After validating the `sk-` prefix, a length of 20 to 512 characters, and the ASCII character set, it saves the key in macOS Keychain, Windows Credential Manager, or Linux Secret Service. The MCP server reads the stored key at startup.

The default API endpoint is `https://www.micuapi.ai`. Use `--baseurl` or `MICU_BASEURL` to configure another endpoint. To configure only Codex on macOS / Linux, pass `--no-claude` to the installer:

```bash
curl -fsSL https://raw.githubusercontent.com/Subaru486desuwa/micu-image-mcp/main/scripts/install.sh \
  | sh -s -- --no-claude
```

You can review [`scripts/install.sh`](scripts/install.sh) and [`scripts/install.ps1`](scripts/install.ps1) before running them.

### Option 3: Download the executable manually

Download the asset for your platform from the [latest release](https://github.com/Subaru486desuwa/micu-image-mcp/releases/latest) and verify `SHA256SUMS`:

```bash
chmod +x /absolute/path/micu-image-mcp   # macOS/Linux
MICU_SAVE_DIR="$HOME/Pictures/micu-out" \
/absolute/path/micu-image-mcp install --yes
```

`install` copies the executable to a fixed directory for your user account and configures Codex and Claude Code to use that copy. Moving the source repository or running `cargo clean` does not affect the installed server.

| Platform | Install location |
| --- | --- |
| macOS | `~/Library/Application Support/micu-image-mcp/bin/micu-image-mcp` |
| Linux | `~/.local/share/micu-image-mcp/bin/micu-image-mcp` |
| Windows | `%LOCALAPPDATA%\micu-image-mcp\bin\micu-image-mcp.exe` |

Common commands:

```bash
micu-image-mcp                 # Same as serve: STDIO MCP
micu-image-mcp serve
micu-image-mcp install --yes --no-claude
micu-image-mcp install --yes --binary-path /path/to/downloaded/binary
micu-image-mcp install --yes --dev --binary-path "$PWD/target/release/micu-image-mcp"
micu-image-mcp reset --yes
micu-image-mcp doctor
micu-image-mcp version
```

### Option 4: Build from source

Rust 1.88 or newer is required. Use this method on platforms without a prebuilt asset, including Linux ARM64. For development, you can configure clients to use the build output directly:

```bash
cargo build --release
MICU_SAVE_DIR="$HOME/Pictures/micu-out" \
target/release/micu-image-mcp install --yes --dev \
  --binary-path "$PWD/target/release/micu-image-mcp"
```

### Verify the installation

After installation, ask your client to call `server_info`. Check the version, `available_models`, API endpoint, output root, and `api_key_configured`. You can also check configuration in a terminal or run an offline MCP check from the source repository:

```bash
micu-image-mcp doctor
cargo xtask smoke --binary /absolute/path/micu-image-mcp
```

### Update, roll back, and uninstall

- **Update**: an installed server does not update itself. Send the Option 1 prompt to your agent again, or rerun the Option 2 install command. A saved API key does not need to be entered again, though macOS may ask once more for Keychain authorization. Reconnect MCP afterward and call `server_info` to confirm `version`.
- **Roll back**: restore a trusted executable and the configuration backups created by the installer. Keep your images and sessions. See the [migration and rollback guide](docs/migration-from-python.md) for details.
- **Uninstall**: `micu-image-mcp reset --yes` removes only the `micu-image` entry from the Codex and Claude Code configurations and keeps other MCP servers; add `--no-codex` or `--no-claude` to handle only one client. It does not delete the executable, stored credentials, images, or sessions. For a full cleanup, delete the install directory listed above and remove the `micu-image-mcp` service entry from your system credential store.

---

## Usage

Before the first image call, ask your client to call `server_info` to check the configuration and tool capabilities.
The [MCP usage guide](docs/MCP使用教程.md) covers setup for Cursor, Claude Code, and Codex, tool selection, and image download problems caused by Clash or Surge fake-ip settings.

### Continue an editing session

1. Pass `session_id="new"` to `image_generate` or `image_edit` on the first call. The client saves the returned `session.id`. Generation with a session requires `n=1`.
2. Pass the same ID and your next instruction to continue. Omitted `model`, `size`, and `quality` values inherit the selected revision's settings. The server uploads that revision's image with its editing context.
3. Use `"new"` for another image task and the original ID to return to an earlier one. `A` and `B` in the [preview](#preview) are short labels; actual IDs have the form `edit_<32 hexadecimal characters>`.
4. Sessions live on the computer running the MCP server. Keep the ID, output root, and corresponding images to resume after a restart. Set `parent_revision` to branch from an older revision.

The client or model chooses the session. The server reads the supplied ID; it does not receive the client's complete chat history. Omitting `session_id` makes a one-shot call without saving a session. A revision advances only after the image is saved and the session record is committed. A second call to a session already being edited returns a busy error.

See the [multi-turn editing guide](docs/multi-turn-editing.md) and [session storage guide](docs/session-storage.md) for supported behavior and storage management.

---

## Models and quality

| Model | Use |
| --- | --- |
| `gpt-image-2.6-flare` | Default for text-to-image generation |
| `gpt-image-2.6-sunburst` | Default for editing, batch editing, and multi-reference generation |
| `gpt-image-2.6-flare-openai` | OpenAI route of 2.6 Flare, billed per token; select it explicitly |
| `gpt-image-2.6-sunburst-openai` | OpenAI route of 2.6 Sunburst, billed per token; select it explicitly |
| `gpt-image-2.5-flare` | Previous Flare; select it explicitly |
| `gpt-image-2.5-sunburst` | Previous Sunburst; select it explicitly |
| `gpt-image-2` | Standard route; 2K/4K requests switch to `gpt-image-2-openai` |
| `gpt-image-2-openai` | Historical quality route |
| `doubao-seedream-5-5-261028` | Seedream text-to-image; select it explicitly; `image_generate` only |

- **Manual directory**: the server never requests `/v1/models`. `server_info.available_models` lists supported IDs, not verified upstream or credential availability. Adding a model ID requires a manual directory update, and network directory changes never change the selected default. Grok image generation has been removed.
- **2.6 OpenAI routes**: `gpt-image-2.6-flare-openai` and `gpt-image-2.6-sunburst-openai` are separate models, not aliases of 2.6, and neither falls back to the other. Micu bills them per token (unsuffixed 2.6 is billed per call). `quality` accepts `auto`, `low`, `medium`, or `high`, and `output_format` excludes `gif`. Scheduling follows the family: the Flare route runs 1K requests in parallel, and the Sunburst route runs one request at a time.
- **Seedream**: text-to-image only. Requests always turn off the upstream default "AI生成" watermark. It has no `quality` parameter: a supplied value is ignored and reported in `notes`. `output_format` is `png` or `jpeg`. The total pixel count must be between 921,600 and 4,624,220 (about 2K at most; no 4K), and `n>1` runs up to 5 requests in parallel at any size. The upstream edits endpoint ignores input images, so editing, batch editing, and multi-reference reject this model; to edit a session it started, pass an edit-capable `model` explicitly.
- **Legacy IDs**: 2.5 Flare/Sunburst settings and sessions with an `-openai` suffix remain accepted and try the unsuffixed ID first. Only an explicit model-not-found, unsupported-model, or model-specific no-channel response triggers one attempt with the suffixed ID. 2.6 has no suffixed alias: an upstream rejection returns an error and never falls back to 2.5. `gpt-image-2` and `gpt-image-2-openai` are not aliases; each keeps its size routing and explicit selection.
- **No model switch**: network errors, timeouts, authentication, rate limits, balance, content moderation, ordinary service errors, and image download/parsing failures. Notes describe any fallback; results and sessions record the actual ID used.
- **Response format**: Flare and Sunburst omit `response_format` and save the base64 image or URL returned by the backend. A download or parsing failure never resubmits the generation with a different format.
- **Output format**: `image_generate` and `image_edit` accept an optional `output_format` (`png`, `jpeg`, `webp`; `gif` on 2.6 only) and omit the field when unset. `saved[].format` and the file extension follow the file content, and `notes` report a mismatch with the request.
- **Endpoints**: all image tools use `/v1/images/generations` or `/v1/images/edits`, never the Responses API.

<details>
<summary><strong>GIF output: triggering, size, and session limits</strong></summary>

- **Trigger**: the prompt triggers animation. Ask for an animation in the prompt when you want a GIF: `output_format=gif` alone may return a static image, and omitting it may still return a GIF. `output_format` is only a request value; rely on `saved[].format`.
- **Validation**: GIFs are validated frame by frame and return `saved[].frame_count`; `actual_size` is the canvas size, limited to 1024 frames and 2^30 composited pixels, and frames outside the canvas are rejected.
- **Size and timing**: the upstream service picks the GIF size, usually about 414×414, which may not follow `size`, and some results exceed a 3:1 ratio; rely on `saved[].actual_size`. `notes` only states the actual size and never suggests a route without GIF output; `size_honored` is still reported as is. The upstream service decides frame count, frame delay, and looping: it accepts direct `frame_count` and `frame_duration_ms` fields without applying them as requested, so MCP does not expose them. `size` validation is the same as for static images: receiving a GIF of about 400 pixels does not mean `400x400` is a valid request.
- **Sessions**: a GIF is not a valid edit input. Select a non-GIF version with `parent_revision`, or convert the image to PNG/JPEG/WebP and start over with `session_id="new"`.

</details>

<details>
<summary><strong>Live results</strong></summary>

#### 2.6 routes

On 2026-11-05, MCP and the HTML tool completed 15 image calls on 2.6 against Micu's main endpoint. All returned HTTP 200, covering Flare and Sunburst generation, PNG → GIF edits, and HTML batch edits.

| Calls | Result |
| --- | --- |
| 13 with an animation prompt (12 with `output_format=gif`) | All were infinitely looping multi-frame GIFs: 8, 9, or 16 frames, 1.92–2.25 seconds per cycle |
| Animation prompt, `output_format` omitted (1 call, included above) | GIF, 411×412 |
| Static prompt with `output_format=gif` (1 call) | PNG, 1254×1254 |
| Static prompt, `output_format` omitted (1 call) | PNG, 1254×1254 |

GIFs requested at `1024x1024` ranged from 215×882 to 444×395, with a ratio of up to about 4.1:1; `1536x1024` returned 384×267. Each trigger control was a single call.

A separate `quality=low` batch report from the same day made 18 generation requests, 17 of which succeeded. Static PNGs matched the request at 1536×1024, 2048×2048, and 3840×2160, unlike the 1254×1254 returned for `1024x1024` above. Its 11 GIFs, requested at 512×512 or 1024×1024, had edges of 410–414 pixels. With `frame_count` from 9 to 64 and `frame_duration_ms` of 200 or 500, they all came back with 8–9 frames at 180 ms per frame. A 32-frame Flare request lost its connection after about 94 seconds with no file, and billing for it is unknown.

GIF input, GIF 2K/4K, and `quality` values other than `low` were not validated.

On 2026-11-19, one `gpt-image-2.6-flare-openai` generation and one `gpt-image-2.6-sunburst-openai` single-image edit, sent in the request format of Micu's HTML image tool, both returned HTTP 200 and a 1024×1024 PNG. The requests used `quality=low` and omitted `response_format`. Responses carried the image as `b64_json` together with `usage` (824 output image tokens each). Other `quality` values, `jpeg`/`webp`, 2K/4K, masks, and multi-reference were not validated.

#### 2.5 and older routes

On 2026-10-16, the v0.4.3 release candidate completed default Flare generation and a session edit after restarting MCP against Micu's main endpoint. Both Images requests returned HTTP 200 and 1024×1024 images, with `quality` and `response_format` omitted.

Live tests of 1K generation and single-image editing on Micu's main endpoint on 2026-10-09 produced these results:

| Model | Accepted `quality` values in those tests | Limits |
| --- | --- | --- |
| 2.5 Flare / Sunburst | `low`, `auto`, or omitted | `medium`, `high`, `xhigh`, and `max` returned HTTP 400; the upstream service reported support for `low` only |
| `gpt-image-2` | `low`, `medium`, `high`, `auto`, or omitted | 2K/4K requests switch to `gpt-image-2-openai`; confirm that your credentials support it |
| `gpt-image-2-openai` | Not tested | The model was absent from the model list for those credentials |

These results describe the endpoint and credentials used at that time, with Flare using its old ID; see the [quality validation record](docs/session-storage.md#在线质量档位验证). The tools retain their full parameter options (Flare/Sunburst also accept `xhigh` and `max`) for other endpoints or future support.

</details>

---

## Sizes and concurrency

Every model's `size` must first pass these checks (Seedream also has a narrower pixel range; see [Models and quality](#models-and-quality)):

- Width and height must be multiples of 16.
- Each edge must be between 256 and 3840 pixels, with an aspect ratio no greater than 3:1.
- Total pixel count must be between 655,360 and 8,294,400.

Common `size` values:

| Tier | Suggested values |
| --- | --- |
| 1K | `1024x1024`, `1280x720`, `720x1280`, `1024x1536`, `1536x1024` |
| 2K | `2048x2048`, `2048x1152`, `1152x2048` |
| 4K | `3840x2160`, `2160x3840` |

Routing and concurrency:

| Case | Behavior |
| --- | --- |
| 1K standard routes (Flare, `gpt-image-2`) | `image_generate` with `n>1` and `image_batch_edit` run up to 5 requests at once |
| Sunburst, `gpt-image-2-openai`, or any 2K/4K size | One request at a time; `image_batch_edit` waits 1.5s between images |
| 2K/4K generation | Forces `n=1` |
| 2K/4K requests | Queue behind in-process and cross-process locks, so only one reaches the backend at a time per machine |
| `gpt-image-2` at 2K/4K | Switches to `gpt-image-2-openai`; Flare and Sunburst keep the selected model |

Single-image editing, batch editing, and multi-reference generation use `/v1/images/edits`. Read each image's `saved.actual_size` for the dimensions actually saved. The generation tool returns `saved` as a list.

---

## Configuration

### Environment variables

| Variable | Default | Description |
| --- | --- | --- |
| `MICU_API_KEY` | Empty | API key for Micu's Image2 channel |
| `MICU_BASEURL` | `https://www.micuapi.ai` | Image API endpoint |
| `MICU_KEYCHAIN_SERVICE` | `micu-image-mcp` | Service name in the system credential store |
| `MICU_KEYCHAIN_ACCOUNT` | `image2-api-key` | Account name in the system credential store |
| `MICU_MODEL` | Empty | Optional global override; otherwise generation defaults to 2.6 Flare and editing tools to 2.6 Sunburst |
| `MICU_SAVE_DIR` | `~/Pictures/micu-out` | Default output directory |
| `MICU_SAVE_DIR_ROOT` | Same as output directory | Root directory restricting all output paths |
| `MICU_INPUT_ROOT` | Empty, unrestricted | Optional root for input images; prevents path and symlink escapes when set |
| `MICU_USE_SHELL_PROXY` | `0` | Set to `1` to read proxy settings from the process environment |
| `MICU_RESPONSE_FORMAT` | `auto` | Used only by `gpt-image-2` and `gpt-image-2-openai`: `auto`, `url`, or `b64_json`; Flare and Sunburst omit this parameter and save the backend response |
| `MICU_TRUSTED_DOWNLOAD_HOSTS` | `oss.filenest.top,volces.com` | Trusted download hosts, separated by commas |
| `MICU_ALLOW_FAKE_IP_DOWNLOAD` | `1` | Allows fake-ip downloads in 198.18.0.0/15 only for trusted hosts |

Path bases are fixed at server startup. Relative `MICU_SAVE_DIR` and tool `save_dir` paths resolve against the output root. When `MICU_INPUT_ROOT` is set, relative input paths resolve against it; otherwise they resolve against the startup working directory. Paths expand only `~`, `~/...`, and Windows `~\...`. The server rejects `~someone`.

### Configure clients manually

No manual changes are needed when the installer has already written the configuration. These JSON/TOML examples do not store API keys; credentials come from the MCP process environment, the system credential store, or the tool's `api_key` parameter.

<details>
<summary><strong>Claude Code (JSON)</strong></summary>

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
<summary><strong>Codex (TOML)</strong></summary>

```toml
[mcp_servers.micu-image]
command = "/absolute/path/micu-image-mcp"
args = []

[mcp_servers.micu-image.env]
MICU_SAVE_DIR = "/Users/you/Pictures/micu-out"
MICU_SAVE_DIR_ROOT = "/Users/you/Pictures/micu-out"
```

Codex desktop, CLI, and IDE extensions share `~/.codex/config.toml`. Restart your client after changing it.

</details>

Replace `command` with the actual executable path and adjust the output directories. For Windows paths in TOML, use single-quoted strings, such as `'C:\Users\you\AppData\Local\micu-image-mcp\bin\micu-image-mcp.exe'`. Double-quoted strings require escaped backslashes. The installer handles escaping and validates the configuration.

### macOS Keychain

macOS background startup (`serve` and `doctor`) only attempts noninteractive reads. A locked keychain or missing application authorization never opens a password dialog. MCP can still connect; `server_info.credentials.status` reports the credential state and image requests explain how to recover.

To authorize an existing key, run the **same executable used by your client configuration** in a terminal:

```bash
"$HOME/Library/Application Support/micu-image-mcp/bin/micu-image-mcp" credentials authorize
# First setup or replacement: hidden input, system store, no client config changes
"$HOME/Library/Application Support/micu-image-mcp/bin/micu-image-mcp" credentials set
```

- Only these explicit operations and the installer may request authorization. Denial exits once without retrying.
- `authorize` verifies noninteractive access before reporting success; reconnect MCP afterward.
- Updating a binary without a stable signing identity may require renewed authorization, but background startup will not repeatedly prompt.
- A nonempty `MICU_API_KEY` takes priority and bypasses Keychain entirely.

<details>
<summary><strong>Use a custom credential item</strong></summary>

The default item is service=`micu-image-mcp`, account=`image2-api-key`. Existing custom items can keep the configuration below; set the same `MICU_KEYCHAIN_SERVICE` and `MICU_KEYCHAIN_ACCOUNT` when running the commands above:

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

v0.4.1 fixed the `Connected · 0 tools` problem reported in [issue #11](https://github.com/Subaru486desuwa/micu-image-mcp/issues/11). Upgrade the executable your client actually starts, reconnect the MCP server, and call `server_info` to confirm the version.

Desktop's Code mode reads `~/.claude.json`. Regular Chat mode uses a separate `claude_desktop_config.json`, which the installer does not currently update. The [compatibility guide](docs/claude-desktop-compatibility.md) explains the cause, configuration for both modes, and test coverage.

---

## Development and validation

The current Rust test suite uses real MCP STDIO calls and local HTTP fixtures to check tool protocols, request parameters, image downloads, path limits, session recovery, failure handling, and installer configuration. Offline tests do not incur image fees. They cannot replace visual inspection of actual generated images. The repository ships no live or paid validation entry point; visual acceptance requires separate authorization and runs through a real client calling the installed server. See [Rust-only development and validation](docs/rust-only-development.md) for the full check commands and [CONTRIBUTING.md](CONTRIBUTING.md) for the contribution workflow.

> The MCP server sends Chinese text as UTF-8 JSON. If you write your own PowerShell test scripts, set `$OutputEncoding = [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()` first so older PowerShell versions do not replace Chinese characters with `?` in pipelines.

<details>
<summary><strong>Engineering documentation and historical validation records</strong></summary>

- [Rust-only development and validation](docs/rust-only-development.md)
- [Historical Rust / Python benchmarks](docs/rust-benchmark.md)
- [v0.4.1 debugging notes](docs/v0.4.1-debugging-notes.md)
- [Native client validation and timing](docs/harness-validation.md)
- [Rust compatibility matrix](docs/rust-compatibility-matrix.md)
- [Security review](docs/rust-security-review.md)
- [Python to Rust migration and rollback](docs/migration-from-python.md)
- [Contributing and local validation](CONTRIBUTING.md)

Records from the v0.4.1 release also include the [CI run at that time](https://github.com/Subaru486desuwa/micu-image-mcp/actions/runs/37884013213) and the [release workflow](https://github.com/Subaru486desuwa/micu-image-mcp/actions/runs/37884913631). They include Python tests and performance data from before the Rust-only migration and do not describe current test counts or the latest platform validation. That round of MacBook validation passed checks for the five tools, protocols, and `server_info`; image generation through the Claude Desktop window still requires user acceptance.

</details>

---

## Changelog

See [Update, roll back, and uninstall](#update-roll-back-and-uninstall) for upgrade steps. Full notes for each version are in [`docs/releases/`](docs/releases/) (in Chinese) and on [GitHub Releases](https://github.com/Subaru486desuwa/micu-image-mcp/releases).

### [v0.7.1](docs/releases/v0.7.1.md) · 2026-11-20

- Added `gpt-image-2.6-flare-openai` and `gpt-image-2.6-sunburst-openai`, two separate per-token routes that must be selected explicitly; defaults are unchanged.

### [v0.7.0](docs/releases/v0.7.0.md) · 2026-11-17

- Added Seedream text-to-image `doubao-seedream-5-5-261028` with the "AI生成" watermark turned off; editing tools reject this model.
- `MICU_TRUSTED_DOWNLOAD_HOSTS` now includes `volces.com` by default, and failed session continuations return more complete results.

### [v0.6.0](docs/releases/v0.6.0.md) · 2026-11-05

- Defaults moved to GPT Image 2.6: Flare for text-to-image and Sunburst for editing tools.
- `image_generate` and `image_edit` gained `output_format`, including GIF output.

### [v0.5.3](docs/releases/v0.5.3.md) · 2026-11-02

- 2K/4K batch edits now run one image at a time; model routing rules are maintained in one place.

### [v0.5.2](docs/releases/v0.5.2.md) · 2026-10-23

- The model directory is maintained manually and no longer requests `/v1/models`; the legacy `-openai` suffixed ID is tried once only after an explicit upstream rejection.
