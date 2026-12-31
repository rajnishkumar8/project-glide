# Architecture and delivery roadmap

## Stage 0 — Foundation
- Rust core with cancellation generations, explicit modes, typed action requests and fail-closed validation.
- Default to dry-run until an execution driver is tested.
- Unit tests and Windows, macOS and Linux compile/test CI; no API keys in source or logs.

## Stage 1 — Windows executor
- Win32 window discovery, UI Automation control patterns, safe input fallback, per-action foreground checks and outcome verification.
- Explicit user scope, approval for irreversible or high-impact actions, and immediate stop hotkey.
- Verify DPI scaling and multi-monitor coordinate transforms. Never bypass UAC, authentication or protected desktops.

## Stage 2 — Perception and native overlay
- Windows Graphics Capture / DXGI, event-driven screen changes, OCR and accessible UI metadata.
- Native transparent click-through overlay for text, pointers, arrows, circles and diagrams. Separate no-action guidance from agent execution.
- Benchmark capture latency and memory use with and without overlay.

## Stage 3 — Model and provider adapters
- Typed capability registry: chat, vision, tool calling, streaming audio, transcription and TTS.
- OpenAI-compatible hosted APIs; Groq, NVIDIA, OpenRouter, Google and Qwen adapters according to actual available capabilities and terms.
- Optional Anthropic, OpenAI and authorized external-agent adapters; OpenCode through its documented interfaces.
- Optional self-hosted Ollama, llama.cpp or custom endpoints. No mandatory downloads or infrastructure.
- Secure Windows credential storage, user-controlled provider selection, explicit consent before sharing screen/audio, rate limits, timeouts and free-only routing.

## Stage 4 — Live voice and interruption
- WASAPI audio capture; lightweight bundled VAD if licensing and packaging allow; local stop keyword recognition or hardware hotkey.
- Concurrent speech, screen, inference and execution tasks. Every action must be associated with the current session generation; stale actions are rejected.
- Pause on interruption, replan on new instructions, and cancel queued actions without relying on the cloud.
- Validate false positives and measure actual stop latency. Completed irreversible actions cannot be undone by cancellation.

## Stage 5 — Agent capability
- Hybrid semantic UI, browser DOM and visual execution methods; choose the most reliable supported mechanism.
- Bounded workflows, verification, recovery, user takeover, and task history without storing raw screen/audio by default.
- Teach and observe modes; reusable approved workflows and MCP support.

## Stage 6 — Product and release
- Original native overlay and lightweight settings interface; signed Windows installer, dependency auditing, update integrity, documentation and license notices.
- Benchmark against OpenSky and other public desktop agents on the same hardware. Skydive-level latency is an aspirational benchmark, not a guarantee.
- Target 4 GB Windows PCs for cloud mode; recommend 8 GB for normal multitasking. Validate actual CPU/RAM/startup and task completion before publishing minimum requirements.

## Release gates
1. No unapproved actions; stop rejects all queued stale work.
2. No default screen/audio transmission without session consent.
3. No secrets in repository, telemetry or logs.
4. Demonstrate 20 deterministic cross-app workflows and record failures.
5. Benchmark on physical 4 GB and 8 GB devices.
6. Review licenses of all dependencies, model weights and distribution terms.

## Stage 7 - Native macOS and Linux expansion
- Implement adapters against the portable core contracts without replacing the Windows driver.
- Introduce capability discovery and per-platform permissions, native installers and interactive tests.
- Prioritize macOS and Linux Wayland support; evaluate X11 separately.
- Keep common model, planning, session, browser and workflow code shared.
- Validate each platform on real devices; unsupported capabilities must be clearly reported.
