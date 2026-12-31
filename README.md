# Project Glide

A Windows-first desktop assistant written in Rust. Early preview under the MIT license.

## Try the Windows preview

1. Sign in to GitHub and open [Rust checks](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml). Choose a successful main build from the desktop packaging change onward.
2. Download **glide-windows-x64** under Artifacts within seven days. Extract the ZIP and open **glide.exe**. The preview is unsigned. The separate **glide-cli.exe** is for terminal use.
3. Choose a provider and enter its exact model ID. Each request contains only the current prompt, without chat history or automatic desktop context.

| Provider | Setup |
| --- | --- |
| Ollama | Run Ollama on 127.0.0.1:11434 and select an installed local text model. Glide does not install models. |
| OpenAI or Groq | Use your own API key and a model that supports chat completions. Confirm possible charges for each send. Check pricing with your provider. |

Glide keeps the key in memory and clears the key field when you switch providers or press Clear. It does not save credentials to disk. There is no automatic provider retry. Stop or Escape in the main window discards pending results and stops active speech. A submitted provider request may still finish and incur charges. Closing the pinned guide only dismisses that window.

## Desktop controls

- **Dictate** uses Windows speech recognition for one utterance. Review the text before sending. **Read aloud** speaks up to 3,000 characters. Both require Windows PowerShell and compatible installed Windows speech components. Dictation also needs microphone access.
- **Pin above other windows** shows a movable guide. Keep private answers and window titles out of screen shares.
- **List windows locally** displays visible window titles. The two launch buttons explicitly request Notepad or Calculator through the Windows driver. Model output is displayed as text and cannot launch programs.

Native window operations and speech are Windows-only. Continuous voice conversation, global interruption, screen capture, OCR, click-through annotations and autonomous workflows remain on the [roadmap](docs/ROADMAP.md).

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
