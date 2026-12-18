---
name: systematic-debugging
description: Diagnose bugs and failing tests by reproducing, isolating, and verifying root causes instead of guessing. Use when something fails, crashes, hangs, or behaves unexpectedly.
---

# Systematic debugging

1. Reproduce the failure with the smallest reliable command or test and capture the exact error output.
2. Locate the relevant code path and recent changes (`git log`, `git diff`) before proposing a fix.
3. State a small set of concrete hypotheses and test each one with evidence (logs, targeted commands, assertions).
4. Fix the root cause rather than masking symptoms. Add or update a regression test when practical.
5. Re-run the reproduction and the surrounding test suite to verify the fix and check for regressions.
6. Report: symptom, root cause, change made, and verification performed.
