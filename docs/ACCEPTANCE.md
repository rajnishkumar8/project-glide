# Release evidence and acceptance gates

## Baseline

Local 26d9c49 and GitHub a839d84 both resolve to tree 65d8b578db0a51cc828c6cb484c9283468ff65ef. Their common ancestor was 87e9a07. Five local commits mirrored six upstream commits. A clean merge retains both parents. Verify each with `git merge-base --is-ancestor <commit> HEAD`. No stash or uncommitted files were present at reconciliation.

The baseline had single-provider HTTP text, one-utterance speech, a pinned opaque viewport and three synchronous desktop commands. Stop dropped the response channel. The portable engine holds a mutex while a driver dispatch is running. UI cancellation therefore drops the queue and its receiver without awaiting a worker. It cannot revoke an already dispatched operation. Global Escape uses polling during work and can miss a short tap.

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
