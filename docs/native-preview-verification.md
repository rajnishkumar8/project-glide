# GlideForth Windows verification

PR #13, application commit 17ee098. [Windows run 53169790092](https://github.com/rajnishkumar8/project-glide/actions/runs/53169790092) passed. Installer SHA-256 was 6B46AAA87522E7092F4B3B0FD0C21A6FF362B01A2170F4D98D5EB6F10F59D788. The setup artifact contained just the installer and checksum. The preview artifact contained 129 PNGs. CI exercised settings navigation, drag, Explorer minimize and restore, position after restart, clean exit and uninstall.

## Reproduce on an interactive Windows desktop

Run ./scripts/check-native-preview.ps1 from PowerShell after installing the preview. Allow the fixture to appear and take focus. Hidden startup failed discovery with four nodes in one trial. The visible fixture passed twice with nine nodes. The second run took 55 ms for discovery, 527 ms for typing, submission, toggle and click, and 21 ms for a targeted click with the pointer unchanged. The 15-trial replay gates are synthetic and do not measure real model latency.

Add -Handy to test the existing speech runtime with the pinned Parakeet TDT v3 Q8_0 file in the default Hugging Face cache and a Windows English SAPI voice. It tests streaming a generated WAV and leaves evidence in a new temporary directory. The recognized sentence was “Open the calculator and multiply 25 by 4.” No microphone or AI service is needed. Do not publish raw logs containing local paths.

## Remaining checks

- Muse Ember 1.1 Free was listed but returned FreeUsageLimitError. Resume live planning and Paint only with available authorized quota. No paid fallback was tested.
- Validate Ollama model downloads, switching, removal, local image accuracy and memory on each hardware tier.
- Check live microphone steering, multilingual recognition, setup, workflow replay and interruption with real applications.
- Check mixed DPI, high contrast, screen readers, IME, 4 GB performance and privacy labels against actual enforcement. Setup still shares the bar window. Review each audit acceptance criterion before closing it.
