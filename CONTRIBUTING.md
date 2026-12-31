# Contributing to Glide

Start with [the execution path](docs/AGENT.md). Keep the shared policy portable. Put Windows-specific behavior behind the platform adapter.

## Before opening a pull request

- Run the locked workspace tests and Clippy commands in the [README](README.md).
- For desktop actions, include one observable success and one refusal or interruption. Use a disposable document. Record OS, scale, input, elapsed time and measured outcome.
- For providers, test malformed responses, cancellation and routing with a loopback fixture. Keep live tests ignored by default. State which account or quota a live run consumes.
- Keep credentials, private window titles, screenshots and local paths out of issues and commits.

A new action needs typed arguments, limits, a review description, an execution guard and an independent postcondition. A successful dispatch alone is insufficient. See [acceptance gates](docs/ACCEPTANCE.md).
