# Project Glide

**Working name.** A lightweight, Windows-first AI desktop agent built in Rust. The project is private during development; public release and final branding will be decided later.

## Product goals
- Natural voice and text interaction, with immediate interruption and user takeover.
- Native Windows execution through explicitly authorized actions.
- Live, session-scoped screen awareness and original visual annotations.
- Bring-your-own-key hosted APIs, plus optional self-hosted endpoints.
- Free-tier-first configuration; never silently fall back to a paid endpoint.
- No mandatory large model downloads, central backend or bundled API secrets.

## Current status
Version 0.1.0 is an initial, dependency-free Rust prototype of the session cancellation and execution gate. It is not yet a functioning AI desktop controller and has not been compiled on this machine.

## Build and test
Install stable Rust for Windows (MSVC) and the Windows SDK / C++ build tools. Then run:

```powershell
cargo test
cargo run
```

See [roadmap](docs/ROADMAP.md) for phases and acceptance criteria.
