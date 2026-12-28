# Sprue

Rust app that turns one TOML config into a custom installable OS image
(NixOS, Arch first). Desktop app (GPUI) first, then CLI and TUI, all on one core.
Owner: university student, Linux kernel/embedded dev, host is NixOS, desktop Hyprland.
Keep plans and replies short. A narrow tool that works beats a broad one that half works.

## Session start
Read this file and `docs/status.md`, then only the files the task needs.
Update `docs/status.md` before stopping (only your own task's lines).
When a decision changes, update the file it belongs to. Do not read `docs/brief.md` unless asked.

## Hard rules: git
- Never merge into, commit to, push to, or force-push `main`. No `gh pr merge`, no auto-merge.
- Push only your own branch and open a PR. The owner reviews and merges.
- One task = one worktree = one branch = one PR. Small PRs, small commits.
- Parallel only if tasks share no unmerged work and no files. State merge order in the PR.
- Start from up-to-date `main`; rebase open branches after merges.
- PR body: what changed, how tested, what was not tested.
- Stop after each milestone and wait.

## Hard rules: safety
- No passwords, tokens or private keys in any ISO, config or log.
- Installer lists disks; user picks and confirms the target before erase.
- Unattended install only in a separate, clearly named VM test image.
- Ask before running anything as root on the host, and say why.
- Never write to a USB stick or physical disk.
- Pass process args directly; never build shell strings from config values.

## Hard rules: code
- Frontends hold no build logic; core exposes everything.
- One `Backend` trait per OS: check requirements, prepare, build, test.
- Jobs run off the UI thread and emit typed events (stage, log, error, finished).
- Errors name the failed step and the full log path.
- Build output goes outside the source tree.
- Record tool versions, config hash, ISO SHA-256 per build. Verify downloads.
- Do not rely on memory for tool versions or APIs; check current docs.
- A milestone is done only when its test passes and output is shown.
- At most two parallel sessions/agents.

## Index (read when)
- `docs/product.md`: scope, end product, user context
- `docs/architecture.md`: crates, rules, config format
- `docs/backends/<distro>.md`: working on that backend
- `docs/desktop-app.md`, `docs/cli.md`, `docs/tui.md`: working on that frontend
- `docs/testing.md`: tests, safety checklists
- `docs/roadmap.md`: milestones and priorities
- `docs/status.md`: current state (always)
- `docs/decisions.md`: decisions and why
- `docs/brief.md`: original full brief (only if asked)
