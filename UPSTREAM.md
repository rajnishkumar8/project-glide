# Native Windows preview

The native/ workspace imports [BUADive v5.0.0](https://github.com/AliSharjeell/BUADive/tree/7f2f3055a46d1747dbe2acf898ff34bb1d8f0b0b) at 7f2f3055a46d1747dbe2acf898ff34bb1d8f0b0b under MIT. The root workspace retains Glide v0.5.0. Keep both lockfiles independent. Review upstream changes individually, including build scripts and model licenses.

Use the root Glide native preview workflow only. Upstream documentation and packaging instructions do not apply. Windows builds are unsigned. Use synthetic data and an isolated test account. See [combined preview guidance](docs/NATIVE-PREVIEW.md) for opt-in Windows key storage and testing.

1. Establish isolated Windows installation and test English steering, takeover and coexistence.
2. Port Credential Manager and Handy model discovery. Implement the floating interface and attached settings from figures 1–16.
3. Add opt-in Gemini Live with silent replies and a multilingual speech picker. Evaluate Hindi and Hinglish separately.
4. Implement semantic workflow replay and Windows acoustic echo cancellation.

## Manual preview acceptance

Install alongside an existing BUA Dive profile on a test machine. Record its shortcut, config hash, and listening ports before setup. Verify both apps launch independently. Decline the Glide startup prompt once and confirm the app exits. On a second launch allow only a disposable test profile. Check that settings are under ProjectGlideNative, and compare the original profile hash after removing Glide in Windows Settings. User data is retained.

For English recognition, start a long synthetic task in a blank editor. Say “Actually, make it about Bengaluru” while it is active. Record transcript, first visible change and whether stale output continues. Repeat with physical mouse takeover and Stop. Do not count these as passing until observed. Hindi dictation is deferred until a multilingual recognizer is selected.

The hosted smoke test covers installer registration, payload inventory, CLI identity, rejection of HTTP MCP and uninstall. It cannot establish that real desktop steering or physical interruption works.
