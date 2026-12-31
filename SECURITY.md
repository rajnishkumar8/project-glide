# Security

Glide is an unsigned development build. Run it as an ordinary user with disposable documents while evaluating automation.

## Trust boundaries

Provider replies are untrusted. The desktop validates proposals before review. Local command shortcuts use exact matching. Stop cancels the active local workflow and discards late results. A remote request may still consume quota. Completed actions cannot be reversed by Stop.

Window OCR can include overlapping content. External CLIs manage their own authentication, settings and history. Configure executable overrides only for binaries you trust. Never put keys in a task description or a shared configuration.

## Reporting

Use GitHub private vulnerability reporting if available. Otherwise open a minimal issue asking for a private contact. Omit exploit details, account information, raw logs and screenshots until a private channel is established.
