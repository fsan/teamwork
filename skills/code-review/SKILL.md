---
name: code-review
description: Review code changes for correctness, regressions, security issues, and missing tests. Use when asked to review a diff, branch, or pull request, or before finalizing a substantial change.
---

# Code review

1. Identify the scope: run `git status`, `git diff`, and `git diff --staged` (or inspect the files named by the user).
2. Read the surrounding code, not just changed lines, so you understand callers and invariants.
3. Check for:
   - logic errors and unhandled edge cases
   - broken API/contract compatibility
   - security problems (unsafe input handling, secret leakage, path traversal, injection)
   - concurrency, resource leaks, and error-handling gaps
   - tests that are missing or do not actually cover the change
4. Run the relevant tests or checks when possible and report the result.
5. Report findings ordered by severity with concrete file/line references and a short fix suggestion. Avoid style nitpicks unless they affect correctness or maintainability.
