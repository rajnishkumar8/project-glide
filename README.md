# Glide

**A Windows desktop agent with local execution and a choice of AI providers.**

[![Rust checks](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml) · [MIT license](LICENSE) · [Architecture](docs/ARCHITECTURE.md) · [Test evidence](docs/ACCEPTANCE.md) · [Roadmap](docs/ROADMAP.md)

Glide can search a document that’s already open, check window titles, inspect the focused control and operate supported Windows apps. Routine commands run on your computer. For other requests, a model can propose one action at a time. Glide displays the action for review and checks its result locally.

## Start on Windows

Download **glide-windows-x64.zip** (and verify with `SHA256SUMS`) from the latest [GitHub Release](https://github.com/rajnishkumar8/project-glide/releases), or grab the latest **glide-Windows-X64** artifact from a successful [build](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml). Extract both executables to the same directory and open **glide.exe**. Builds are unsigned. No Python, Rust, API key or model download is needed for local commands.

### Try a document search

1. Open a document in a vertically scrollable editor. Put the cursor in the document.
2. In Glide, enable **Desktop agent** and enter `find on screen: invoice`. Replace invoice with your phrase.
3. Select **Run locally**. Switch back to the document within three seconds.
4. Glide uses Windows OCR to check the visible area. After a miss it scrolls one page through UI Automation and checks again. It stops on a match, a failed check or after four views. The document stays at its last position.

OCR needs a supported recognition language. The visible window rectangle may include overlapping content. Search requires a focused control that exposes measurable vertical scrolling. Use **Stop** or Escape to cancel.

| Type this in Desktop agent | Local behavior |
| --- | --- |
| `open notepad` or `open calculator` | Check the foreground process and request a launch if necessary |
| `read active window` | Read visible text with Windows OCR |
| `inspect focus` | Get the focused control’s role and label |
| `scroll down` or `scroll up` | Move one page and verify direction |
| `list windows` | List visible window titles |

## Connect a model

Open **Connections** to select a provider. Requests use the selected account’s quota. There is no automatic paid fallback.

| Connection | Setup |
| --- | --- |
| OpenCode | Default when the Windows npm CLI is detected. Choose a listed `opencode/*-free` or `opencode-go/*` model. The CLI owns authentication and may retain archived sessions. |
| Codex | Sign in through the official CLI with ChatGPT. Glide checks the login before starting an ephemeral read-only request. |
| Ollama | Enter a model ID for the local service at 127.0.0.1:11434. |
| OpenAI or Groq | Enter a model ID and API key (memory-only by default, or opt-in encrypted storage in Windows Credential Manager). Confirm potential charges per send. |
| Custom | Use an OpenAI-compatible chat completions URL with HTTPS or loopback HTTP. |

Set `GLIDE_OPENCODE` or `GLIDE_CODEX` to an absolute executable path for nonstandard installations. The CLI integrations start a new process per request. Response time and usage limits depend on the provider.

**Desktop agent** sends the goal and compact step history to one provider. Review predicates carefully. A check result reveals whether a phrase was found. Raw screenshots, OCR text and window lists stay local. **Chat** with Desktop agent unchecked can compare multiple selected services.

### Local offline voice (Handy & Parakeet TDT)

On Windows, Glide captures microphone audio natively via `winmm.dll` (16 kHz mono PCM) with a live level bar and transcribes offline using the bundled **transcribe.cpp** runtime (CPU/Vulkan, MIT license). No audio leaves your PC.

- **If you already use Handy:** Glide automatically detects your downloaded `.gguf` models (like **Parakeet TDT**) in `%APPDATA%\com.pais.handy\models\` with zero extra downloads.
- **If you don't use Handy:** Open **Connections → Local Voice → Open models folder** and drop any `transcribe.cpp` `.gguf` speech model (such as Parakeet TDT or Whisper) into `%APPDATA%\ProjectGlide\models\`, then click **Rescan models & mics**.

## Scope

This is a development build. The agent supports a bounded set of tools, including verified scrolling and reviewed Paint strokes on a fresh blank canvas. It cannot operate arbitrary applications, submit forms, or handle unrestricted file operations. Model completion is a proposal. A successful individual step does not prove a whole goal was achieved.

Windows has the native adapter. Linux and macOS builds support text and guidance. The 4 GB target, physical interruption latency, streaming voice, and cross-application workflow reliability remain [open verification gates](docs/ACCEPTANCE.md).

## Development

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets
cargo build --locked --release --workspace
cargo run --locked --bin glide
```

| Area | Responsibility |
| --- | --- |
| [Core](crates/glide-core/src) | Task history, typed decisions, validation, risk and cancellation |
| [Windows](crates/glide-platform-windows/src) | Native input, UI Automation, capture, overlays and verification |
| [Desktop and CLI](crates/glide-cli) | Review UI, local commands, provider connections and MCP |

Read the [agent guide](docs/AGENT.md) for opt-in integration tests and [contribution guide](CONTRIBUTING.md) for change requirements. Report sensitive issues using the [security policy](SECURITY.md).

## MCP review handoff

Glide provides a local Windows MCP server. Use the client's own authorized account and billing. Glide never reads its subscription credentials. The MCP server accepts inbound proposals only. It exposes one tool, `propose_desktop_plan`, which opens a separate review window without executing steps or returning desktop data. Keep glide.exe beside glide-cli.exe. Client interoperability still needs a live test.

For [Codex](https://developers.openai.com/codex/mcp/) register the local command with `codex mcp add glide -- C:/Glide/glide-cli.exe mcp`. For [OpenCode](https://opencode.ai/docs/mcp-servers/) merge this entry into your configuration, adjusting the installation path.

```json
{"mcp":{"glide":{"type":"local","command":["C:/Glide/glide-cli.exe","mcp"],"enabled":true}}}
```
