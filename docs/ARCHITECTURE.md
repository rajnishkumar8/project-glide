# Modular architecture

## Dependency direction

- Application entry points depend on the core contracts and the selected platform adapters.
- The portable core must not import platform-specific APIs, UI toolkits, audio drivers or provider SDKs.
- Platform adapters implement the shared action contracts. OS-specific dependencies belong only in the corresponding adapter.
- Future networking, speech, browser automation, perception, overlay and planning components will be separate crates or modules. They must not call native input APIs directly.
- All physical computer actions must pass through the execution gate, including actions proposed by external agents.
- Shared contracts are versioned and capability-aware. Unsupported actions fail explicitly rather than pretending each platform has identical capabilities.

## Platform roadmap

| Capability | Windows (first) | macOS (planned) | Linux (planned) |
| --- | --- | --- | --- |
| Native UI discovery | Win32 / UI Automation | Accessibility API | AT-SPI |
| Input | Win32 input APIs | Core Graphics events | Compositor-approved input protocols |
| Capture | Windows Graphics Capture / DXGI | ScreenCaptureKit | PipeWire and desktop portals |
| Audio | WASAPI | Core Audio | PipeWire / PulseAudio |
| Overlay | Native Windows surface | Native AppKit surface | Desktop-specific implementation |
| Secret storage | Windows credentials | Keychain | Secret Service |

These are candidate interfaces, subject to compatibility testing. macOS permissions and Linux Wayland compositor restrictions require explicit user consent and capability checks, not bypasses. Cross-platform compilation does not imply runtime feature parity.

## Execution and interruption

The current synchronous driver contract serializes bounded actions against session changes. Stop invalidates prior tokens after the active dispatch returns; it does not undo completed effects. The next milestone must add local interrupt signalling, cancellable long-running actions, a priority stop path, and measured latency under load. Network stalls must never block local stop.

## Low-resource design

Keep the UI and capture event-driven. Do not launch a bundled browser or local model by default. Use bounded frame/audio buffers, selective capture, rate limits, optional plugins and capability-specific provider calls. Target 4 GB RAM machines in cloud mode, but publish minimum requirements only after benchmarks.

## Continuous integration

Compile and test the shared contract on Windows, macOS and Linux. Native Windows smoke tests must run in a real interactive user session before release; CI alone cannot prove they work. Other platform adapters require their own integration tests when implemented.
