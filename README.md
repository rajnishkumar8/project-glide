# Project Glide

Windows-first Rust assistant, MIT licensed. **Development preview.** The 4 GB target, physical stop latency and real-device workflows are [open acceptance gates](docs/ACCEPTANCE.md).

## Try the desktop

Download **glide-Windows-X64** from a successful [Rust checks](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml) run for this revision. Extract both executables together and open glide.exe. Preview builds are unsigned. Linux and macOS support text and guidance only. Tag pushes matching `v*` build three archives with checksums and create a draft after all runners pass. No release is published automatically.

## Connections

Choose a primary service and enter its exact model ID. No model download is required.

- OpenAI and Groq use session API keys. Ollama is optional and expects a server on 127.0.0.1:11434.
- Custom accepts a full OpenAI-compatible chat completions HTTPS URL or loopback HTTP URL, with an optional key. Check the destination before sending. Changing the URL clears its key.
- Select **Include when using other services** to compare concurrent replies. Every listed service receives the same prompt. Confirm possible charges per send. Desktop planning uses one provider and includes the tool contract and task history.
- Keys remain in memory across provider changes. Clear or Reset all removes the configuration. Submitted requests can still complete and incur charges. No automatic retry, screen attachment, transcript upload or conversation history. Dictated text becomes part of the prompt when you send.

## Windows controls

**Plan a desktop task** asks a selected model for one action at a time. Review the purpose, operation and checks. Switch to the intended window within three seconds of approval. Each subsequent request includes the goal, prior proposals and outcome labels. Local Ollama follow-up is optional. Hosted requests require a fresh send. See [agent operation and limitations](docs/AGENT.md).

The agent can check window titles, focused UI Automation metadata and local OCR, scroll a focused accessible container, verify Notepad or Calculator launches, and execute reviewed paths on a fresh blank Paint canvas. OCR reads the visible foreground rectangle including overlaps, requires an installed language and accepts up to 4096 pixels per side. Review sensitive predicates carefully. The model can learn whether a phrase was found.

**Dictate** uses one Windows speech utterance. **Live dictation** restarts recognition after each successful utterance until stopped or timed out. It can miss speech during restarts. Both need Windows PowerShell, installed speech support and microphone access. Read aloud speaks up to 3,000 characters.

**Stop** or Escape drops queued actions and pending results, dismisses the guide and terminates speech. Scoped pointer and scrolling sessions also cancel on physical input or foreground change. Legacy operations poll Escape and dispatched work can finish. Closing the guide dismisses only the guide.

## Codex and OpenCode

Glide provides a local Windows MCP server. Use the client's own authorized account and billing. Glide never reads its subscription credentials. The integration is inbound only. It exposes one tool, `propose_desktop_plan`, which opens a separate review window without executing steps or returning desktop data. Keep glide.exe beside glide-cli.exe. Client interoperability still needs a live test.

For [Codex](https://developers.openai.com/codex/mcp/) register the local command with `codex mcp add glide -- C:/Glide/glide-cli.exe mcp`. For [OpenCode](https://opencode.ai/docs/mcp-servers/) merge this entry into your configuration, adjusting the installation path.

```json
{"mcp":{"glide":{"type":"local","command":["C:/Glide/glide-cli.exe","mcp"],"enabled":true}}}
```

## Development

The [architecture](docs/ARCHITECTURE.md) separates portable session and pricing rules in glide-core from the Win32 adapter in glide-platform-windows. The glide-cli package provides the desktop and terminal entry points. GitHub Actions checks Windows, macOS and Linux. Local development requires stable Rust and the platform build tools.

```sh
cargo test --workspace
cargo run --bin glide
cargo run --bin glide-cli -- watch
cargo run --bin glide-cli -- inspect
cargo run --bin glide-cli -- windows
cargo run --bin glide-cli -- open notepad
```

The watch command prints foreground window titles locally until you press Enter. Avoid recording sensitive titles.
