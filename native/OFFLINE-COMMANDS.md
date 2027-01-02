# Windows command routing

GlideForth can resolve common requests with local rules. A typed command needs no speech model. A spoken command needs an installed speech recognizer. The planner can still be used for ambiguous requests and multi-step work. This is not a network isolation mode.

| Request | Local behaviour | Limit |
| --- | --- | --- |
| Open Paint app | Launch through the Windows app catalogue | App must be installed |
| Switch to the second tab | Send Ctrl+2 to a foreground browser | Positions 1 through 8. Last uses Ctrl+9. |
| Close this Chrome tab | Check foreground process before Ctrl+W | Refuse if Edge or another app is active |
| Go to Home tab | Match one visible, enabled UI Automation link or tab | No guessing between duplicates |
| Open LinkedIn over here | Route a known site to the foreground browser | Edge, Chrome or Firefox. Page content needs internet. |
| Open LinkedIn in Microsoft Edge | Launch with the specified browser | Do not reuse a tab from another browser |

## Regression checks

Run cargo test --locked --workspace --lib from native on Windows. The release app test filter server_addresses_are_scoped also runs provider list parsing tests. Use a disposable profile for desktop tests and never close a user's existing tabs.

For interactive verification use two local HTML fixtures with unique titles in an isolated browser profile. Run the installed executable with run, a quoted command, --no-cursor and --trace-out. Verify foreground title before and after each change, no model turn in the trace, and refusal on a process mismatch. A dispatched shortcut alone does not prove a tab existed.

## Remaining acceptance checks

- Keep speech corrections after long pauses attached to their intended request. Test English and Hinglish, background chatter and end-to-end cancellation.
- Verify end-to-end Excel creation and edits in a disposable workbook. Windows now probes the first contiguous table at UsedRange's origin for explicit numeric row and column requests. The check requires a filled rectangle and at least one formula when requested. It cannot prove correctness of the formulas, distinguish old rows from new rows, or validate a second table elsewhere. The probe is read-only, bound to the active Excel window and capped at 100,000 cells. A blocked COM connection fails verification.
- Verify Paint produces the requested drawing and stops sending input on cancel. Cancellation must not dismiss an unrelated dialog.
- Check the settings panel at 100, 125, 150 and 200 percent scale. The first palette pass still uses fontdue.
- Test cloud discovery with dedicated test credentials. A provider listing a model does not guarantee support for vision or tool calls.
