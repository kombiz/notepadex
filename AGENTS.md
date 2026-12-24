# Working on this fork

A fork of [iairu/notepadex](https://github.com/iairu/notepadex), a Notepad++ rebuilt in Rust. It holds fixes, mostly gaps against Notepad++, that are tested and reviewed here first.

## Branches

| Branch | Rule |
| --- | --- |
| `develop` | GitHub's default, a plain copy of upstream's `develop`. Never commit to it. Work read from here misses every fork fix. |
| `fork/main` | The real head of this fork. Pull requests go here. |
| `task/<ID>/<slug>` | One fix. Starts at `develop`, so it could go upstream as it is. Fork-only work starts at `fork/main`. |

- Update a fix branch from `develop` only. Never merge `fork/main` into it and never press "Update branch": both put the fork's own files into the fix.
- Fork-only files, never sent upstream: `AGENTS.md`, `CLAUDE.md`, `.plan/`, `docs/fork-windows.md`, `verify.sh`, `.devcontainer/`, the last lines of `.gitignore`, and `impl Drop for Ui` in `crates/notepadex/src/uitest/driver.rs`.
- In a clone with an `upstream` remote, `gh` picks upstream. Always pass `-R kombiz/notepadex`.
- Send nothing to upstream (pull request, issue, comment) until the owner of this fork has read the exact diff and text and said yes.

## The gate

No GitHub Actions workflow starts for `fork/main` or its pull requests. The gate is the sandbox.

1. Write a test that fails without the fix. Fix it. Commit.
2. Push, and open a draft pull request into `fork/main`.
3. From a checkout of `fork/main`, run `.devcontainer/verify-branch <branch>`. It uses E2B, which ends for this fork on 2026-12-31. Add `docker` to use the Docker host of `verify-run`; no `docker` run is recorded yet. It merges the branch into the newest `fork/main` in a throwaway worktree and runs `verify.sh` there. Exit 0 is a pass. Tests marked `#[ignore]` are skipped.
4. Look at the pictures in `artifacts/shots/` of the run folder (last line of the output).
5. Get two reviews of the exact commit, by `gpt-6.3-astra` and `gemini-4-neon`. Each posts its verdict with the full SHA.

A new commit needs steps 3 to 5 again. Then merge into `fork/main`.

`verify.sh` must keep its `touch` step. The files arrive with old times, and Cargo would test the code compiled in the image instead.

## What the gate does not see

It runs on Linux. It does not compile code under `cfg(windows)` (in `crates/notepadex/src/npp`: all of `win.rs`, `host.rs` and `own.rs`), and it does not build the installer, the website or the web app, or run `crates/nex-lsp/web`. Say so in the pull request.

When a fix touches Windows code, read [docs/fork-windows.md](docs/fork-windows.md) and check it on Windows.

## Traps

- **Release builds replace themselves with upstream's release.** The updater is on by default and points at upstream (`crates/notepadex/src/update/desktop.rs`). Turn off Preferences > MISC. > Auto-updater in any copy you install.
- **Taking in upstream:** fast-forward `develop`. Then, on a task branch that starts at `fork/main`, merge `develop` and open the pull request (as #21). Finish this before new fixes start: a branch from the newer `develop` brings all of upstream's new commits with it. Where both sides fixed the same thing, keep upstream's version. Changes to workflows, the updater or logins need a security review too.
- Use made-up text in tests, never real files: the pictures are kept.

Plan: [.plan/V1.md](.plan/V1.md). Order of work: [.plan/BLOCKERS.md](.plan/BLOCKERS.md).
