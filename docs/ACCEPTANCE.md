# Release evidence and acceptance gates

## Baseline

Local 26d9c49 and GitHub a839d84 both resolve to tree 65d8b578db0a51cc828c6cb484c9283468ff65ef. Their common ancestor was 87e9a07. Five local commits mirrored six upstream commits. A clean merge retains both parents. Verify each with `git merge-base --is-ancestor <commit> HEAD`. No stash or uncommitted files were present at reconciliation.

The baseline had single-provider HTTP text, one-utterance speech, a pinned opaque viewport and three synchronous desktop commands. Stop dropped the response channel. The portable engine holds a mutex while a driver dispatch is running. UI cancellation therefore drops the queue and its receiver without awaiting a worker. It cannot revoke an already dispatched operation. Global Escape uses polling during work and can miss a short tap.

## Local agent evidence after 1dbd248

Windows build 26300 at 125% scale, Rust 1.101 GNU. See [reproduction steps](AGENT.md). The locked workspace passed 25 tests, with two opt-in desktop tests run separately.

- The loopback provider test switched from a missed foreground predicate to a matching window-list predicate and then proposed completion. Inputs were synthetic. No live model was used.
- The temporary Win32 editor passed UIA page down/up, native click, double-click, wheel, Ctrl+Home, Unicode, local OCR, password rejection and interruption with the left button held. One synthetic interruption took 5.21 ms to stop and release. This is not a physical p95.
- Calculator initially failed verification through ApplicationFrameHost. After using the focused UIA process and checking foreground stability, the already-active Calculator case returned matched then verified. This does not establish launch reliability.
- A prior native smoke test at 125% scale verified 31 strokes in Paint with an overlay. The measured run took 15.49 s including the focus delay and sampled 4,640,768 peak private bytes for the CLI alone. The fixed recipe has since been removed. No claim of model-generated artwork or whole-product memory usage.

## Milestones

Run `cargo test --locked --workspace` on each runner. Record the commit, OS, display scale, test inputs, pass count, timings and peak private working set for each interactive run. Use synthetic screen content and test accounts. Never attach keys or private screenshots. All manual gates below remain open until evidence is recorded.

| Stage | Acceptance procedure and required result |
| --- | --- |
| 0 Foundation | Both ancestors reachable, clean checkout, locked build and tests pass on all three runners. Stale sessions and invalid actions produce zero driver calls. |
| 1 Windows | Run the two approved launches ten times each. Verify expected windows in 20/20 trials. Cancel 100 delayed plans with no later launch. Measure physical Esc to acknowledgement p95 under 100 ms during load. |
| 2 Perception | Display a 100-word fixture at 100%, 150% and 200% scaling. Require at least 95 exact words per run and p95 capture under 150 ms over 30 frames. Inspect 10 controls including a password field with zero password exposure. Verify overlay dismissal at each scale and no capture traffic. |
| 3 Providers | Two concurrent mock endpoints must receive one request each with isolated keys. Reject HTTP off loopback, redirects, over-1-MiB replies and unapproved charges. Test signed-in Codex and OpenCode independently with one proposal and one rejection each. Require zero actions before approval. |
| 4 Voice | Dictate ten successive instructions per supported locale. Require 9/10 correct transcripts and zero automatic sends. Stop during listening and playback ten times each and verify no surviving speech process. |
| 5 Plans | Replay 20 distinct cross-app tasks with outcome assertions. Fail release on any unexpected action, subsequent step after error, or unapproved screen transmission. Include malformed plans, unavailable controls and changed foreground. Current fixed sequences lack outcome-driven recovery. |
| 6 Distribution | On physical 4 GB and 8 GB Windows systems measure 10 cold launches and 30 minutes in cloud mode. Target p95 ready under 5 s, private working set under 200 MiB idle and 400 MiB peak, no model installation. Verify three tagged archives against SHA256SUMS, extract and launch on clean hosts. Review licenses, signatures and accessibility before publishing. |
| 7 Portability | On real macOS and Linux hosts validate text and overlay with 10 runs per OS. Require clear unsupported states until native adapters pass stages 1–5 independently. |

The queue unit test measures synchronous cancellation only. It cannot establish physical input latency. Hosted CI does not establish a 4 GB minimum, desktop usability or parity with another product.

### Windows workbench evidence

The offline workspace suite passed 28 tests with six opt-in tests skipped. In separate interactive runs, offline_document found “Quarterly forecast approved” on the second view in 1.91 s. live_opencode received a foreground check from Muse Ember 1.1 Free Max in 3.17 s and observed Missing for “Budget”. These single runs cover local search and a read-only provider decision. Multi-step desktop qualification remains open.
