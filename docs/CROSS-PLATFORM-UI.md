# Future Work: Removing the Legacy `rune` Window on macOS & Linux

Currently (PR #13), the native OpenSky-inspired floating bar, inline typing, attached hierarchical Settings popovers, and twilight-sky onboarding cards (`native/crates/buadive-app/src/notch/quick.rs`) are **Windows-only**. The legacy `rune` companion window (`companion.rs`) is hidden on Windows (`#[cfg(windows)]`), while macOS and Linux still use it.

## Deferred Scope (Implement Once Windows Build Is Validated)
1. **Extract platform-neutral UI state & layout** from `notch/quick.rs` (page routing, hover, click hit-testing, inline typing buffer, `tiny-skia` rendering) into a shared module (`notch/quick_shared.rs` or un-gated `notch/quick.rs`).
2. **macOS (`notch/macos.rs`):**
   - Route click, hover, and `NSEvent` key/char events (while inline typing is active) to `quick`.
   - Toggle panel key-window/focusability only during inline typing (preserving non-activating behavior otherwise).
   - Call `quick::init_first_run()` on launch and remove `#[cfg(windows)]` gate around hiding `companion.rs`.
3. **Linux (`notch/linux.rs`):**
   - Wire Wayland/X11 pointer clicks, motion, and keyboard input (when typing is active) to `quick`.
   - Ensure layer-shell keyboard interactivity toggles cleanly (`OnDemand` / `Exclusive` only while typing).
   - Call `quick::init_first_run()` on launch and remove `#[cfg(windows)]` gate around hiding `companion.rs`.
4. **Cross-platform Credential Storage & Live Voice:**
   - Wire macOS Keychain / Linux Secret Service behind the existing `vault::CredentialStore` trait.
   - Replace WinHTTP in `gemini_live.rs` with a shared `tokio-tungstenite` (`rustls-tls`) client so Gemini Live works on all three OSes.
5. **macOS/Linux CI Visual Checks:**
   - Run `snap --tab notch` and verify all 14 rendered PNGs on macOS and Linux runners before shipping.
