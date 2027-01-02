<div align="center">
  <img src="docs/brand/GitHub-social.png" alt="GlideForth" width="100%" />

  <h1>GlideForth</h1>
  <p><strong>Your intent. Effortless execution.</strong></p>
  <p>
    A lightweight, open-source Windows desktop agent built in pure Rust — talk or type in a compact floating bar while staying in complete control.
  </p>

  <p>
    <a href="https://github.com/rajnishkumar8/project-glide/actions/workflows/native.yml"><img src="https://github.com/rajnishkumar8/project-glide/actions/workflows/native.yml/badge.svg?branch=feat/glide-opensky-ui" alt="Windows Preview CI" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2854F5.svg" alt="MIT License" /></a>
    <a href="https://github.com/rajnishkumar8/project-glide/pulls"><img src="https://img.shields.io/badge/platform-Windows%2010%2F11-49DEFF.svg" alt="Windows 10/11" /></a>
  </p>
</div>

---

## What GlideForth Does

GlideForth replaces heavy IDE-style desktop automation windows with a sleek, draggable floating bar and native popovers rendered in Rust (`tiny-skia` + `Inter`).

- **Compact floating bar & attached settings** — type directly (`Ask GlideForth…`), tap the mic, or drag the emblem anywhere on screen. Double-click the emblem or use the tray menu to snap back to top-center.
- **Taskbar toggle & instant quit** — click the taskbar icon to hide/show the bar out of your way, or close it from the taskbar to quit completely.
- **Offline speech recognition (India-first)** — local `transcribe.cpp` runtime with zero-copy reuse of existing **Handy** Parakeet TDT v3 installs, plus verified downloads for **Whisper Large v3 Turbo**, **Whisper Medium**, and multilingual support across Hindi, Hinglish, Urdu, Bengali, Tamil, Marathi, Telugu, Gujarati, Punjabi, and English.
- **Auto-detected AI providers & live models** — automatically discovers installed CLIs (**Antigravity**, **OpenCode**, **Codex**, **Claude**, **Cursor**, **Grok**, **Kiro**, **Pi**) and supports BYOK keys (**Gemini**, **OpenAI**, **Anthropic**) stored in Windows Credential Manager.
- **Optional Gemini Live (mic-only, text replies)** — configurable `gemini-4-live` / `gemini-3.8-live` with silent-pause handling, session resumption, and explicit privacy notices. No screen sharing unless you enable it.
- **You stay in control** — unified **Ask before** safety modes, `Esc` emergency stop, mouse/keyboard takeover, **Hide from recordings** toggle (`WDA_EXCLUDEFROMCAPTURE` / `WDA_NONE`), and excluded apps (password managers & banks).
- **Local workflow recording & replay** — record named UI Automation change sequences and replay them locally without spending AI quota.

## Download (Windows Preview)

No Rust installation is required.

1. Open the latest green **Glide native preview** run on [GitHub Actions](https://github.com/rajnishkumar8/project-glide/actions/workflows/native.yml).
2. Download the **GlideForth-Windows-x64** artifact and extract `GlideForth-Setup.exe` and `SHA256SUMS`. Bar screenshots are available separately in **GlideForth-UI-Previews**.
3. Run `Get-FileHash .\GlideForth-Setup.exe -Algorithm SHA256` in PowerShell and compare the result with `SHA256SUMS`.
4. Run the installer. Drag the left emblem to position the bar. Double-click the emblem to reset it.

After installing, open **Settings → More → Updates**. The number after preview should match the GitHub Actions run number. Older installers could report success while leaving the previous executable installed. Close GlideForth and run the latest setup over the existing installation to correct that.

**Windows SmartScreen** may show “Windows protected your PC” because previews are unsigned. Only if you trust the GitHub Actions build and the checksum matches, choose **More info → Run anyway**. We plan to sign releases with a Windows code-signing certificate through SignPath Foundation or a commercial provider. Signing identifies the publisher and helps build reputation, but warnings may still appear.

## Speed Modes

Switch directly inside **Settings → Your AI**:

| Mode | Behavior |
| --- | --- |
| **Fast** | Minimal reasoning latency (`reasoning_effort = none`), realtime mode, CLI isolation enabled. |
| **Balanced** | Default everyday speed (`reasoning_effort = low`). |
| **Thorough** | Deeper reasoning for complex multi-step tasks (`reasoning_effort = medium`). |

## Privacy & Security

- **Local by default** — microphone transcription stays on your PC. Audio and screen context only leave your computer when you invoke a cloud provider or explicitly start Gemini Live.
- **Windows Credential Manager** — API keys are stored via the OS vault, never in plain config files.
- **Safe defaults** — password managers and banking windows are blocked from automation, and HTTP MCP exposure is disabled by default.

See [SECURITY.md](SECURITY.md) for reporting vulnerabilities.

## Repository Layout

| Path | Purpose |
| --- | --- |
| [`native/`](native/) | Active pure-Rust GlideForth desktop app, floating bar, voice, UIA, providers, and Windows installer scripts. |
| [`docs/brand/`](docs/brand/) | Official GlideForth brand kit assets (`GitHub-social.png`, `App-256.png`, SVGs, design tokens, labels). |
| [`docs/CROSS-PLATFORM-UI.md`](docs/CROSS-PLATFORM-UI.md) | Notes for macOS/Linux parity. |
| [`docs/UNIVERSAL-TASKS-AND-SPEED-PLAN.md`](docs/UNIVERSAL-TASKS-AND-SPEED-PLAN.md) | Architecture roadmap for 360° app automation & latency optimization. |
| [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) | License attributions for open-source dependencies and upstream components. |

## Building from Source

Windows CI runs automatically via [`.github/workflows/native.yml`](.github/workflows/native.yml):

```powershell
cd native
cargo clippy --locked --workspace --all-targets -- -W clippy::all
cargo test --locked --workspace --lib
./scripts/package.ps1
./scripts/smoke.ps1
```

## Contributing

Contributions are welcome — read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

Released under the [MIT License](LICENSE). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party notices and attribution.
