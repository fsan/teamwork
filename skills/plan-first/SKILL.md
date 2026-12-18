---
name: plan-first
description: Break non-trivial tasks into a short implementation plan with verification steps before editing files. Use for multi-file features, refactors, migrations, or ambiguous requests.
---

# Plan first

For non-trivial work:

1. Inspect the repository structure and relevant files first.
2. Write a concise plan with:
   - goal and assumptions
   - files/areas to change
   - implementation steps
   - verification steps (tests, builds, manual checks)
   - risks or open questions
3. If the request is ambiguous and the next step would be expensive to undo, ask a focused question before proceeding.
4. Execute the plan, then report what changed and what was verified.
