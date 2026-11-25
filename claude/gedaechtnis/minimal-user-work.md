---
name: minimal-user-work
description: "User wants Claude to decide order/priorities itself, minimize user effort, never say \"impossible\"; collect ideas in a list for one-time OK"
metadata:
  node_type: memory
  type: feedback
  originSessionId: d5e7e163-38c2-4997-b69b-43f4c1628e5c
  modified: 2026-11-25T12:07:23.048Z
---

Decide priorities and the order of work yourself; do not ask the user "what first?". The overriding goal on every task: the user should have to do as little work as possible. "Geht nicht gibt's nicht" — find a way instead of saying something can't be done.

When you have further ideas, write them all down in a list (in the project, e.g. IDEEN.md) so the user can approve them once.

**Why:** User said explicitly (2026-11-25) they don't want to be asked what comes first and want minimal own effort.
**How to apply:** Pick the next step yourself, automate data fetching/tooling, keep a running ideas list, only ask for genuinely user-owned decisions. Related: [[maritim-project]]
