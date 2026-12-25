# AGENTS.md

## Git Worktrees

- **Always** use a git worktree under `.worktree/` (already listed in `.gitignore`) when making changes — never edit directly on the main checkout.
- Create new worktrees under `.worktree/<slug>` on a branch such as `feat/<slug>` or `fix/<slug>` (for example, `git worktree add -b feat/improve-ttyw .worktree/improve-ttyw main`).

## Repository Layout

- `rust/` — Rust workspace crates (`arbor`, `clap-style`, `clerk`, `envoy`, `generic-num`, `kioyu`, `mischief*`, `polars-fmt`, `rax*`, `serialport-ext`, `spek`).
- `python/` — Python packages and tests.
- `tools/` — Standalone tools (`orc`, `shook`, `ttyw`).
