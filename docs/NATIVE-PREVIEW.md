# Windows native preview

The root Rust workspace is still the 0.5 line. The native workspace is a separate, unsigned Windows preview. Use a disposable profile and synthetic data. Install only the latest workflow artifact from the combined branch. There is no need to install intermediate builds.

## Try the combined build

1. Compare the installer SHA-256 with SHA256SUMS. Run setup, then launch Project Glide Native Preview from Start. Decline the initial microphone and provider prompt once to check that the process exits.
2. Open Glide again, approve only if you intend to use your installed tools, and choose an account. Use the sliders on the floating bar to open settings. The microphone button listens locally. The center opens the desktop companion. The detailed editing screens still use Rune.
3. For supported key providers, select **Save key on this PC** to use Windows Credential Manager. Otherwise the key lasts for the current process. Custom server keys cannot be saved. Changing the endpoint clears the key field. **Forget saved key** removes the saved copy. Restart to end the current session.
4. For local voice, select Handy Parakeet TDT v3 or Ultra. The installer checks Hugging Face snapshots for the exact pinned GGUF before downloading. It may still download the speech runtime and VAD. A full installation may copy the local file. Select Whisper Small for Hindi, Urdu, Tamil, Bengali or English. Automatic mode is experimental for mixed Hindi and English.
5. Test with disposable text. Begin an English task and say “Actually, make it about Bengaluru”. Verify that obsolete steps stop. Try physical mouse takeover and Escape separately. Record elapsed time and the foreground application. Repeat with Hindi only on a compatible model.

## Gemini Live

Choose **Share mic with Google** in Voice to start a separate microphone-only conversation. Requires a direct Google key and may incur charges. The bar identifies Google. No frames, tool declarations or desktop actions are sent by this transport. The model receives 16 kHz mono audio and the app displays transcription without playing output audio. Use Stop or Escape to end sharing. Sessions expire after five minutes. A connection failure ends the session. Restart manually.

Review the transcript after stopping. It enters an editable draft for the regular planner and must be submitted separately. Conversations are retained in process memory until the next session or exit. Do not share sensitive material. The provider may retain data under its own terms.

## Local workflows

In **Access and safety**, open full settings and choose **Record changes**. Focus one app within four seconds. Change a named checkbox, radio button or tab, one at a time, for up to 15 seconds. The UIA property changes are sampled rather than recording keyboard input or images. Quick changes can be missed. An app may change controls itself. Review every proposed action.

The last successful recording replaces workflow-v1.json beside the native configuration. The file contains readable control labels, automation IDs, app identity and intended states. Avoid sensitive apps. Replay in the same kind of window. Each change requires confirmation, a fresh unique match and a verified UIA state after execution. Already satisfied steps are skipped. Stop interrupts subsequent steps. No rollback is attempted. Text entry, arbitrary commands, cross-window workflows and pixel replay are outside this preview.

## Hardware and release gates

Windows communication-mode input requests driver processing unless **Unfiltered microphone** is enabled. The native diagnostic records whether the audio effects manager reports echo cancellation enabled. Unknown is not a pass. Verify real hardware with speakers, a headset and microphone switching. A software AEC fallback is not included.

Require interactive checks before release, including mixed-DPI targeting, an existing BUADive install, recovery from denied permissions, real speech accuracy, Live session interruption and a physical 4 GB memory run. Hosted installer tests cannot establish these properties. Uninstallation preserves settings, model caches and saved credentials. Use **Forget saved key** before removing the app.
