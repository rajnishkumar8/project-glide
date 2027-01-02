# Windows UI acceptance tracker

Use the original criteria below when closing work. Every item remains open until all its checks have evidence. The notes distinguish current implementation from unverified behavior. See [test instructions](native-preview-verification.md).

## GF-01 · P0 · Make type readable

Bar spacing and type scales changed. Inspect busy pages at all four scales.

- [ ] Scope a new text style to the bar. Start at normal tracking for body text instead of the shared −0.06 em. Try 14/20 for labels, 12.5/18 for support, 16/22 for titles. Check “GlideForth”, “Workflows” and “Only when it matters” at 100%, 125%, 150% and 200%. No touching letters, cropped descenders or jitter.

## GF-02 · P0 · Build one adaptive shell

The settings width is 360. Verify corner expansion. Dedicated setup window remains.

- [ ] Prototype 264 × 44 logical units at rest, 360 wide for settings and a separate large setup window. Keep one contour and a stable drag anchor. At each screen edge, expand inward and collapse to the exact saved origin. Keep controls reachable above the taskbar.

## GF-03 · P0 · Protect the draft

Draft survives refocus. Check caret, clipboard, undo and IME on Windows.

- [ ] The prompt click handler clears INPUT_TEXT. Refocusing should preserve the draft, support selection, editing, paste, Undo and IME composition. Turn the mic into Send while text is present and offer an explicit way back to voice. Verify a round trip through Settings preserves text and caret.

## GF-04 · P0 · Make controls easy to discover

Move cursor and reset are implemented. Check focus and touch targets.

- [ ] Keep the emblem draggable, show a move cursor and a reset hint. Reveal Settings on hover and keyboard focus, with an always-visible option for touch. Keep at least 32 logical units for each icon hit area. Test adjacent clicks, drag threshold and double-click reset.

## GF-05 · P0 · Use one layout for paint and input

Catalog has shared hit geometry. Other pages still need migration.

- [ ] Replace separate coordinate arithmetic with measured control rectangles for rendering, hit testing, focus and accessibility. Today quick::update_hover handles only root rows. Test the center, edges and gaps of every control, including wrapped rows.

## GF-06 · P1 · Give GlideForth its own finish

Review navy surfaces and emblem against light and busy backgrounds.

- [ ] Use the folded-wing emblem as a small optical-size asset. Replace the bright perimeter with a fine cool edge, quiet navy depth and one cobalt action. Reserve cyan for focus and active progress. Compare over white, dark and busy desktops. Keep the text area free of decoration.

## GF-07 · P0 · Show real values at home

Check current summaries with saved server and long model names.

- [ ] Use current provider and model, where voice goes, permission status, confirmation level, hotkey and saved workflow count. Show “Checking…” and an actionable failure when discovery fails. Change a model and confirm both rows refresh without restarting.

## GF-08 · P0 · Standardize navigation

Verify Back and Close while navigating setup, server and account screens.

- [ ] Use one header per level, a visible Back affordance, a close target and predictable Escape behavior outside active tasks. Return to the previous scroll position and focus. During a task, emergency stop takes precedence over closing a panel.

## GF-09 · P1 · Use the right control for each job

Review controls and keyboard semantics on every page.

- [ ] Use chevrons for destinations, switches for persistent settings, radio groups for single choices and buttons for actions. Separate Quit and Reset from preferences. Show a pressed state and visible focus across subpages.

## GF-10 · P1 · Surface desktop behavior

Taskbar and startup settings exist. Test restart behavior.

- [ ] Offer Tray, Taskbar and Both only where the underlying implementation supports them. Expose launch at login and a recovery hint before hiding. Restart Windows and check saved visibility, reset position and tray access.

## GF-11 · P1 · Make More useful

Check More, setup, diagnostics and version navigation.

- [ ] OpenSky groups commands, instructions, window scope, pointer speed, updates and setup here. Add explicit scope and speed controls only when supported. Show build and manual update status without enabling an upstream updater. Restarting setup must preserve working preferences.

## GF-12 · P1 · Design instructions as an editor

Check multiline edits, cancel, limits and failed saves.

- [ ] Provide a multiline field, example, recipient disclosure, Save, Cancel, unsaved state and recovery after a failed save. Enter inserts a line break. Preserve the previous saved value on Cancel. Include a screenshot fixture for this missing page.

## GF-13 · P1 · Make commands verifiable

Local bar phrases have parser tests. AI commands need a live run.

- [ ] Group examples by navigation, input, steering and stop. Identify local commands and which require an AI. Use Windows key names. Test every advertised phrase against the command parser or an appropriate integration test.

## GF-14 · P0 · Create a dedicated first-run window

Separate setup window remains open. The wizard currently uses the bar.

- [ ] Use a responsive setup window with a clear headline, brief explanation, primary action, Back, Skip and a stable footer. Keep the floating bar small. Fit 1366 × 768 at 125% scaling with scrolling if needed. Reopening must preserve progress.

## GF-15 · P1 · Replace the scenery with original art

Inspect wing artwork at each scale.

- [ ] Build a folded translucent wing from two or three light-catching planes. Keep it in negative space along one side of setup. Use a static fallback on low-memory machines. No artwork under labels, form fields or status messages.

## GF-16 · P0 · Recommend a working route

Probe sign-in on setup entry. Check missing, outdated and unauthenticated providers.

- [ ] Lead with detected, usable options such as OpenCode when connected. Group other choices by existing accounts, local models, keys and compatible servers. Show actual availability, costs or download requirements. Never mark a missing provider ready.

## GF-17 · P0 · Switch transactionally

Check failed provider changes including vault and config rollback.

- [ ] The current provider list calls set_provider on row click. Stage a candidate, validate it and apply only after success. Keep the old provider usable through Cancel, invalid credentials, timeout and offline errors. Test all four.

## GF-18 · P0 · Replace clipboard-to-vault shortcuts

Masked fields exist. Audit removal, replacement, focus loss and clipboard behavior.

- [ ] Use an explicit provider selection, masked input, destination disclosure, validation and Save. The current handler can default to Gemini for a non-key provider. Never change providers based on clipboard contents alone. Keep secrets out of screenshots, logs and previews.

## GF-19 · P1 · Give servers a real connection form

Test a real endpoint, invalid keys and redirects.

- [ ] Show URL, optional key, compatibility guidance and Test connection. Show the destination before sending a probe. Provide separate errors for unreachable host, authentication failure and missing models. Cancel must leave the previous server untouched.

## GF-20 · P1 · End setup with proof

Practice checks local phrase recognition only. Confirm full setup with voice.

- [ ] Show selected AI, voice engine, supported languages, stop key and a local practice interaction. Distinguish Ready, Needs setup and Skipped. Verify no paid request or microphone starts automatically.

## GF-21 · P0 · Separate model choice from credentials

Check model changes preserve selected credentials.

- [ ] Keep provider, model and speed on the overview. Move keys into Manage connection and live conversation into its own context. Only show appropriate controls for the active provider. Verify local, CLI, API and disconnected configurations.

## GF-22 · P1 · Replace six-row pagination

Test wheel, search, selection and long lists with a live CLI.

- [ ] Use search, wheel scrolling, keyboard navigation, visible selection, useful model descriptions and current availability. Keep the selected row in view. Test a provider with 40 models and a long name, plus empty and stale results.

## GF-23 · P0 · Explain the voice route

Verify microphone routing and live-mode disclosures.

- [ ] Show mic status, language and processing location before advanced options. Label when audio or screen content leaves the PC, for which provider and how to stop it. Match the actual transport. Keep live mode off until explicitly started.

## GF-24 · P1 · Support multilingual discovery

Test actual multilingual speech and unsupported language combinations.

- [ ] Search by English name, native name and common aliases. Show Hindi, বাংলা, தமிழ் and اردو with suitable fonts, shaping and direction. Filter by engine capabilities. Explain incompatible pairs and offer a compatible model without silently switching.

## GF-25 · P1 · Recognize existing Handy models

Pinned Handy model passed synthetic streaming transcription. Check automatic selection.

- [ ] Show “Already on this PC” for a verified cache hit. Choose Use rather than Download. Show model size with units, language coverage, available disk and expected memory requirements. Validate with an existing, partial and missing cache.

## GF-26 · P1 · Give long operations a home

Local model progress and cancellation need a live pull. Check speech installs separately.

- [ ] Show download progress, verification, loading, cancellation, failure and Retry. Keep changes visible when a page is reopened. Move raw audio and echo diagnostics under Advanced with explanatory text.

## GF-27 · P0 · Separate state from permission

Check disconnected device and denied access on a physical PC.

- [ ] Distinguish voice enabled, Windows permission, device present and test result. Show status as text plus an icon. Do not display “Ready” based solely on a preference. Include unavailable, denied, busy and disconnected states.

## GF-28 · P0 · Clarify action approvals

Check off confirmation and live approvals, including persistent bypass behavior.

- [ ] Keep three levels with examples and a clear recommended option. Explain non-bypassable protections. In a live confirmation, show target app, action, consequence, Allow once, Deny and Stop. Verify the action is revalidated after a focus change.

## GF-29 · P1 · Make shortcuts editable

Check conflicts and failed shortcut rebinding.

- [ ] Render the current chord as keycaps. Add Change, listening, conflict, Cancel and success states, keeping presets optional. Register a replacement before discarding the old one. Verify cancellation, a reserved chord and restart.

## GF-30 · P1 · Make recording visible

Verify recording feedback and interruption in a real app.

- [ ] Replace “Record changes (15s · named workflow)” with a clear Record action, target selection, visible countdown, Stop, review and naming. Explain what is captured. Test early cancellation and an empty recording.

## GF-31 · P1 · Make replay inspectable

Check workflow names, preview, cancellation and target mismatch.

- [ ] Show app, steps, last run and risk markers before replay. Identify the exact failed step and offer a safe retry only after revalidation. Include empty, populated, paused and missing-target states.

## GF-32 · P0 · Keep Stop predictable

Exercise Stop and Esc during each phase on Windows.

- [ ] Reserve the same high-contrast Stop location across listening, planning, acting, speaking and verification when cancellation is possible. Add a keyboard hint and accessible label. Test local interruption during provider delay and a long action.

## GF-33 · P0 · Use human-readable status

Inspect busy, offline, startup and mic states.

- [ ] Translate internal process names to the selected provider and current operation. In Details, show the target app and one useful next action. Differentiate waiting for permission, waiting for a service and actively controlling the desktop.

## GF-34 · P1 · Make failure recoverable

Test network recovery and instruction retention.

- [ ] Show what failed, whether work changed, retry timing, Cancel and an alternative provider where appropriate. Preserve the original instruction. Simulate offline startup, interrupted download, quota exhaustion and timeouts.

## GF-35 · P1 · Make results easy to reuse

Check Copy gets full response including clipped lines.

- [ ] Keep a concise verified outcome with Copy, expand and dismiss. Retain the latest result long enough to read. Show partial completion separately from success and avoid claiming completion when verification failed.

## GF-36 · P0 · Unify compact and expanded views

Details remains a separate renderer. Inspect state changes.

- [ ] Carry the same surfaces, type, icons, corner treatment and controls into the detail panel. Provide a stable heading and clear separation for current action, target, evidence and result. Remove the duplicate reply and check all five detailed fixtures.

## GF-37 · P1 · Make progress truthful

Test interrupted downloads, stale states and stop acknowledgements.

- [ ] When the user opens Details, show concise observable actions and verification outcomes in chronological order. Identify the currently active step and allow earlier entries to expand. Avoid blank rows, stale activity labels or unverified success.

## GF-38 · P1 · Animate changes with restraint

Test system reduced motion and rapid transitions.

- [ ] Prototype 120–180 ms panel transitions and 80–120 ms control feedback. Anchor to the emblem, avoid text scaling and suppress decorative movement during active control. Honor reduced motion and test rapid open, back and close.

## GF-39 · P0 · Build an image and interaction test matrix

CI exercises multiple scales and tab clicks. Expand hover and keyboard coverage.

- [ ] Extend preview_all beyond default configuration and a single 1.5× scale. Cover hover, focus, typing, long content, errors, empty lists, first run, approvals and interrupted tasks at 100%, 125%, 150% and 200%. Pair each screenshot with a real hit test.

## GF-40 · P0 · Test Windows accessibility

UI Automation roles, high contrast and Narrator still need work.

- [ ] Expose named controls, roles, selection, state and actions via UI Automation. Test keyboard order, screen-reader announcements, high contrast and reduced motion. Target at least 4.5 to 1 contrast for normal text and 3 to 1 for control boundaries.

## GF-41 · P0 · Verify on real desktops

Hosted drag and taskbar tests pass on previous preview. Need mixed monitors and 4 GB.

- [ ] Run a standard laptop, mixed-DPI monitors, negative coordinates and a 4 GB Windows machine. Drag to every corner, expand the longest list, switch monitors, minimize, restore and restart. Verify position, focus and taskbar behavior.

## GF-42 · P1 · Measure responsiveness

Synthetic replay passes. Measure CPU, idle RAM, redraw and p95 latency separately.

- [ ] Collect 30 cold and warm interactions per device. Target p95 input feedback under 100 ms, a settled panel within 250 ms and no continuous decorative idle redraw. Log CPU, working set and dropped frames before and after. Separate UI costs from model loading.

## GF-43 · P0 · Let the microphone animate while listening

Inspect real amplitude and silence with microphone access.

- [ ] Keep the bar at one height. Show the GlideForth emblem, a subtle wing-shaped waveform driven by live microphone levels and a fixed Stop button. Smooth peaks and let silence settle gently. Hide the visible Listening label and transcript by default. Announce listening once through accessibility APIs and use a steady mic indicator for reduced motion. Test speech, silence, interruption and denied access. Stop must end capture immediately.

## GF-44 · P0 · Show the answer once and keep the follow-up ready

Follow-up drawer rendered. Verify long live replies and context.

- [ ] For an ordinary question, keep the bar compact through processing. Use a quiet motion cue. Hide Plan, Tools, Reply, timestamps, internal status labels and step logs by default. Reveal a single answer directly beneath the follow-up field within the same surface. Keep the mic, settings and dismiss controls reachable. Let long replies expand on demand. Put execution history behind Details. Keep approvals, errors requiring input and Stop visible when needed. Test a spoken question, a typed follow-up and a multi-step task. Verify zero flashes of the detail panel, one copy of the final answer and no focus theft.

## GF-45 · P0 · Give Your AI three clear rows

Inspect provider, model, live mode and speed with real values.

- [ ] Show the provider and connection status first, its selected model second and Live mode third. Use actual account and device status. Keep Live mode distinct from speed. Explain unavailable capabilities and show which model handles live audio if it differs. Test a live model, text-only model and disconnected provider.

## GF-46 · P0 · Connected apps on this device

OpenCode catalog available. Free model returned a usage-limit error.

- [ ] Discover supported installed integrations, including OpenCode, Codex and Claude. Show the integration name, account status and its available models. Distinguish installed, signed in, unavailable and needs authorization. Offer Refresh and a supported sign-in path. Verify detection with one ready CLI and one signed-out CLI. Keep locally installed clients distinct from offline inference.

## GF-47 · P0 · On this PC with a downloadable desktop agent

Ollama is absent. Download, activation and autonomous Paint require qualification.

- [ ] Offer Use installed model and Download a model. Recommend a compatible option after checking RAM, disk, CPU and GPU. Show publisher, license, download size and estimated working memory. Install the runtime and weights with consent, verified integrity, progress, resume, cancellation and removal. Verify the complete offline loop with networking disabled and cloud credentials absent. Read a local window, plan and execute a reversible action, verify the result, stop mid-task and retry after restart. Check vision and tool support separately. On a 4 GB device, report actual memory use and clearly flag unsupported tasks. Require explicit consent for cloud fallback.

## GF-48 · P0 · API key by provider

Test provider-specific credential rotation without leaks.

- [ ] Choose a supported provider, enter a masked key and test the chosen connection. Show the storage destination, then fetch or select its models. Support replacement and removal per account. Verify a failed test preserves the previous provider. Reuse GF-18 for credential handling.

## GF-49 · P0 · Your server with a saved connection

Exercise server reuse, alternate endpoints and invalid credentials.

- [ ] Build on GF-19. Accept a base URL with hostname or IP, port and path, plus an optional key. Support a local loopback endpoint and HTTPS servers. Explain the protocol and show the actual destination. Save the key separately in the credential store. Offer model discovery and manual model ID entry. Test connection, capability checks, reconnect after restart, wrong key, unreachable host and incompatible API. Preserve the old route until the new one works.

## GF-50 · P0 · Split voice into focused choices

Verify speech and voice configuration with real devices.

- [ ] Give each row a separate page. Offer microphone selection and level test, automatic or manual language, speech engine and installed packs, spoken replies with output device and voice sample, and listening preferences. Keep wake word and startup listening opt-in where supported. Expose Handy cache reuse, Whisper and Indian languages. Verify local dictation works with cloud live mode off and distinguish speech downloads from a desktop agent.

## GF-51 · P1 · Show version and check for updates

Manual release lookup needs service and offline checks.

- [ ] Read the installed version and channel from build metadata. Give More an Updates destination with Check for updates, last checked time, release notes and clear offline, current and available states. Use the GlideForth release source. While signed installation is unavailable, offer a manual release link and explain preview status. Test unavailable releases and failed checks.

## GF-52 · P1 · Run setup again safely

Verify rerunning setup preserves existing values.

- [ ] Launch the full setup window from More with existing AI, voice, settings and shortcuts prefilled. Provide Back, Cancel and a review of changes before Apply. Verify that cancellation preserves the active connection, saved keys, downloaded models and workflows. Check reopening after partial setup.

## GF-53 · P1 · Keep GlideForth extras discoverable

Check navigation map, discoverability and feature parity.

- [ ] Retain Workflows as a top-level destination. Place model speed and reasoning under Your AI, capture protection and exclusions under Access and privacy, and taskbar visibility, login and bar position under Desktop behavior. Keep diagnostics in Advanced. Check each existing action against the navigation map and test Back, search and keyboard access.

## GF-54 · P0 · Recommend one model and keep the full catalog available

RAM and dedicated GPU heuristics implemented. Check disk and backend compatibility.

- [ ] Explain the recommendation using free system RAM, dedicated VRAM, shared graphics memory, backend support and disk space. Never count shared memory twice. Recheck before loading and allow manual selection. When detection fails, offer manual browsing. Show the likely trade-off for low-memory choices.

## GF-55 · P0 · Let users choose the exact download

Six Qwen variants available. More filters, licenses and alternative evaluation remain.

- [ ] Offer search by family, size, Instruct variant, quantization and capabilities. Show publisher, license, package size, required vision files and estimated peak memory separately. Include Qwen3-VL 2B, 4B and 8B. Evaluate LFM3-VL-2B for document reading under its own license. Show the reason for a compatibility warning. Allow downloads for later use when disk permits.

## GF-56 · P0 · Install several models and switch independently

Exercise download, switch, restart, delete and offline behavior with two models.

- [ ] Keep Download, Use and Remove separate. On a 16 GB VRAM machine download 8B and 4B, select 4B, restart and confirm both are installed with 4B active. Load one model by default. If activation fails, restore the previous working model and explain the failure. Require consent before sending a local task to a cloud service.

## GF-57 · P1 · Test the recommendation on the actual device

Synthetic two-image test implemented. Need real timings, memory and workflow measurements.

- [ ] Offer a local check with synthetic Windows controls and a sample screenshot. Measure first action time, subsequent action latency, memory and correct target selection. Display the results beside the hardware estimate. Qualify full workflows separately under GF-47. Keep document reading, button location and desktop task completion scores distinct.
