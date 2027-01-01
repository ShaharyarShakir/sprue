---
title: Architecture
description: One core, several frontends.
---

| Crate | Role |
| --- | --- |
| `crates/core` | All logic: config, backends, jobs, events, logs, VM testing. |
| `crates/gui` | GPUI desktop app. |
| `crates/cli`, `crates/tui` | Planned frontends. |

- Frontends contain no build logic.
- One `Backend` trait per OS: check requirements, prepare, build, test.
- Jobs run off the UI thread and emit typed events: stage, log line, error,
  finished.
- Arguments go to processes directly; shell strings are never built from config
  values.
- Build output goes to its own directory, never into the source tree.
