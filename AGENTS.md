# AGENTS.md

## Git Worktrees

- Default worktree directory: `.worktree/` (already listed in `.gitignore`).
- Create new worktrees under `.worktree/<slug>` on a branch such as `feat/<slug>` or `fix/<slug>` (for example, `git worktree add -b feat/improve-ttyw .worktree/improve-ttyw main`).

## Repository Layout

- `rust/` — Rust workspace crates (`arbor`, `clap-style`, `clerk`, `envoy`, `generic-num`, `kioyu`, `mischief*`, `polars-fmt`, `rax*`, `serialport-ext`, `spek`).
- `python/` — Python packages and tests.
- `tools/` — Standalone tools (`orc`, `shook`, `ttyw`).

## Active Debug Note (Temporary)

- **Windows mobile debugging:** See [tools/ttyw/MOBILE_KEYBOARD_DEBUG.md](tools/ttyw/MOBILE_KEYBOARD_DEBUG.md) for the unresolved mobile keyboard gap issue, previous attempts, and Windows ADB + DevTools inspection steps. Remove this note and that file before merging PR #965.
