# Project Glide

**Working name.** A lightweight, Windows-first desktop AI agent in Rust, with macOS and Linux planned. Early development under the MIT license.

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
cargo run -- watch
cargo run -- inspect
cargo run -- windows
cargo run -- open notepad
```

The last three commands inspect the active window, list visible window titles, or explicitly open Notepad, respectively. On macOS and Linux the portable core can be built and tested, but native actions are not implemented yet.

## Try the Windows preview

After a successful main build, open [Rust checks](https://github.com/rajnishkumar8/project-glide/actions/workflows/ci.yml), select the run, and download the glide-windows-x64 artifact within seven days. Extract it and run the following in PowerShell from the extracted folder.

```powershell
.\glide-cli.exe watch
```

Switch windows, then return to the terminal and press Enter. This displays window titles locally, which may expose private information in terminal recordings. It does not record audio or contact a provider. The preview executable is unsigned.

## Provider selection

Each task has its own ordered list of allowed account IDs. A single ID pins the task to one account. Multiple IDs enable explicit fallback. The router checks availability, all required capabilities and the cost policy. Self-hosted connections can incur infrastructure charges. The routing library currently works with supplied metadata only. Live provider requests and account setup are still in development.
