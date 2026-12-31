# Project Glide

**Working name.** A lightweight, Windows-first desktop AI agent in Rust, with macOS and Linux planned. The repository is private during development.

## Product goals
- Voice and text interaction, locally enforced stop and user takeover.
- Native, explicitly authorized computer actions.
- Session-scoped screen awareness and original visual annotations.
- Bring-your-own-key hosted APIs (open-weight and proprietary), and optional self-hosted endpoints.
- Free-tier-first configuration; never silently fall back to paid API usage.
- No mandatory large model downloads, central backend or bundled API secrets.

## Architecture

The Cargo workspace separates operating-system-neutral logic from native adapters:

| Component | Responsibility |
| --- | --- |
| glide-core | Session lifecycle, action contracts, execution gate and model pricing policy |
| glide-platform-windows | Native Win32 driver |
| glide-cli | Developer entry point; selects the platform adapter |

Future macOS and Linux adapters will implement the same core contract. See [architecture](docs/ARCHITECTURE.md) and [roadmap](docs/ROADMAP.md).

## Current status

Version 0.2.0 contains source code for window discovery and allowlisted Notepad/Calculator launch on Windows, plus portable session and provider-policy unit tests. Native execution and tests have not yet been compiled or verified. Voice, network providers, overlays and general desktop automation are planned, not implemented.

## Development

Install stable Rust (MSVC host on Windows) and the C++ build tools with Windows SDK. No full Visual Studio IDE or local LLM is required.

```powershell
cargo test --workspace
cargo build --workspace
cargo run -- inspect
cargo run -- windows
cargo run -- open notepad
```

The last three commands inspect the active window, list visible window titles, or explicitly open Notepad, respectively. On macOS and Linux the portable core can be built and tested, but native actions are not implemented yet.
