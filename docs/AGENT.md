# Continuing the agent work

The goal is general task execution from instructions. Examples supplied by a user are acceptance scenarios. Never encode the example's answer in a driver. The original fixed landscape demonstration at 1dbd248 was a hardware smoke test. Its scene and CLI command have been removed. The current Paint adapter accepts validated paths from the planner. It contains no subject library.

## Execution path

1. In the desktop app, choose one connection, enable **Plan a desktop task** and enter a goal. **Request next action** sends the goal and compact history. The model proposes a subgoal and one typed tool call. The prompt and decoder are in `crates/glide-cli/plan.rs`. The old array decoder is retained for the separate MCP review flow.
2. `glide-core/src/agent.rs` validates arguments, budgets, repeats and terminal proposals before review. Unknown fields and tools fail closed. Tool names, risk, predicates and effects are shown separately from the model's description. A model reply never dispatches an action. Each reviewed action starts after a three-second focus interval.
3. The worker executes one step and measures a local result. A read can check a case-insensitive substring. App requests inspect foreground executable identity before and after launch. Page actions find the nearest scrollable UI Automation ancestor and require a directional percentage change. Paint checks the executable path, blank canvas, tool, palette and changed pixels along each path. It requires English packaged Paint and the brush tool. A verified path only proves local pixel changes.
4. Only the goal, previous tool names, model-supplied purposes, check strings and outcome labels enter the next request. The model cannot read desktop text from this summary. A predicate still discloses whether its phrase was found. Review checks before execution. Hosted requests require a separate send and cost consent each time. Optional local Ollama follow-up requests another proposal after a successful action or a missed check. The user reviews every effect. Stop clears the task and cancels active native input. Editing the goal starts fresh on the next request.
5. A model's completion statement is a proposal. Glide requires a successful observation first, but does not have a general verifier for the entire goal. The limit is eight steps. Unsupported tasks should end with a specific blocker. There is no general shell, arbitrary key entry, purchase, delete, save or submit capability.

## Regression checks

Run `cargo test --workspace --locked`. On a dedicated Windows desktop run the following tests separately with no concurrent user input.

- `cargo test -p glide-platform-windows --locked scratch_input -- --ignored --nocapture` creates a temporary Win32 editor and password field. It checks UIA scrolling, mouse actions, Unicode input, Ctrl+Home, OCR, password rejection and interruption during a held drag. The interruption comes from an untagged synthetic event.
- `cargo test -p glide-cli --bin glide --locked reviewed_feedback_on_windows -- --ignored --nocapture` exercises task state, review, window lookup and Calculator with a deterministic provider substitute.
- The loopback HTTP regression uses a controlled provider and synthetic local data. It checks that a miss changes the next tool and raw text is absent. It does not measure model quality.

The local GNU build uses the existing ignored target/cargo-home, target/rustup and target/mingw64 directories. Put the stable toolchain bin and MinGW bin on PATH and set LIBRARY_PATH to the toolchain's lib/rustlib/x86_64-pc-windows-gnu/lib/self-contained directory. No global installation is needed on the development host.

## Desktop transports and local search

OpenCode and Codex run as explicit CLI connections. The MCP proposal server is separate. OpenCode uses plan mode in an isolated working directory with tool permissions denied. CLI availability and account limits can differ from the desktop client.

The exact command `find on screen: phrase` performs up to four local OCR checks with verified UI Automation scrolling. Run `cargo test --locked -p glide-cli --bin glide offline_document -- --ignored --nocapture` on a dedicated Windows desktop. The synthetic search found its phrase on view two in 1.91 seconds. The live Codex test previously verified Calculator and rejected an unsupported send. A live document search lost foreground and stopped. Never run all ignored tests together because some use provider quota.

## Remaining work

Evaluate unseen goals against an authorized live model. Extend semantic app operations with measurable postconditions and target-specific approval. Add privacy-aware context selection for goals requiring actual content, bounded recovery, instruction changes during execution and semantic replay. Native streaming speech, cross-platform input and physical resource/latency gates remain open. No subscription scraping, unapproved spending or automatic screen upload.
