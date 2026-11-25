---
name: maritim-project
description: "User's own realistic maritime simulator in Rust/Bevy (Europe, real OSM/EMODnet data); goals and priorities"
metadata:
  node_type: memory
  type: project
  originSessionId: d5e7e163-38c2-4997-b69b-43f4c1628e5c
  modified: 2026-11-25T19:13:49.200Z
---

"Maritim": own hyper-realistic ship simulator in Rust + Bevy 0.16, inspired (genre only, nothing copied) by a Steam ship simulator. Scope: whole maritime spectrum, Europe (Mediterranean, Baltic, North Sea, Iceland) plus inland shipping, real ships, real open data (OSM/OpenSeaMap, EMODnet, Copernicus/Sentinel). Prototype area: Kiel Fjord.

Priorities stated 2026-11-25: (1) nautical chart as UI and on a plotter screen in first-person view — top priority, high effort; (2) a photorealistic map eventually; then the rest. Ideas go into an ideas list for one-time approval. 2026-11-25: user approved the whole IDEEN.md list ("Ja, alles abarbeiten") — work through it autonomously in its order, no further asking.

PC limits (learned 2026-11-25): 16 GB RAM, Intel integrated GPU (shares RAM, ~2 GB), often only 1-3 GB free because many apps run (explorer.exe once at 5.5 GB). Builds: jobs=2, no debug info for deps, debug=1 for own crate; GPU content budget < ~300 MB; check free commit before builds. Project state/plan in maritim/PLAN_HEUTE.md, errors+rules in maritim/FEHLER.md, region plan in maritim/REGIONEN.md.

**Why:** Long-term project; user wants real data and realism.
**How to apply:** Never copy assets/UI/missions from the inspiration game; keep data licences (ODbL, CC BY) attributed. See [[minimal-user-work]].
