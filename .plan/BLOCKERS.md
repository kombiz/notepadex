# Blockers

Checked 2026-12-24. This repository has no open issues (the feature is off) and no open pull requests. The items below are steps in [V1.md](V1.md).

## Outside this repo

| Blocker | Who or what must move | Link | Blocks | Cleared when |
| --- | --- | --- | --- | --- |
| E2B ends for this fork on 2026-12-31 | Nobody: a fixed date. Move the gate to `docker` first | [verify-branch](../.devcontainer/verify-branch) | Every merge after that date, until step 2 is done | `verify-branch <branch> docker` exits 0 |
| Plugin checks need a Windows 11 machine with real plugins | Somebody starts one | [docs/fork-windows.md](../docs/fork-windows.md) | Step 6 | A result table is on the pull request |

Upstream moves fast: 22 commits in the day after the last sync. That is a cost, not a blocker. Each week of waiting adds conflicts.

Two settings need a yes from the owner. They block nothing: `fork/main` as the default branch, and Issues turned on.

## Inside this repo: order of work

| Item | Needs first | Why |
| --- | --- | --- |
| 1. Updater and version | nothing | An installed fork build is replaced by upstream's release, and the fixes are gone |
| 2. Docker as the default gate | nothing. Due 2026-12-31 | `verify-branch` still picks E2B, and no Docker run is recorded for this repository |
| 3. Windows compile check | nothing | GitHub's Windows runners can do it. Clippy without the tests first: the tests do not compile on Windows until step 4 |
| 4. Upstream sync | 2 and 3 | 13 files conflict, among them `npp/win.rs`, which is compiled only for Windows |
| 5. Packages | 1 and 4 | A package with the updater on does not stay what it is |
| 6. Plugin check | 5 and a Windows machine | It must test the package people install |

The 13 files that conflicted in a trial merge of upstream `fda52fae` into `b2658647`:
`app.rs`, `cmdline.rs`, `commands.rs`, `file_watch.rs`, `log_viewer.rs`, `mcp/tools.rs`, `multiwindow.rs`, `npp/mod.rs`, `npp/win.rs`, `terminal/desktop.rs`, `uitest/clones.rs`, `uitest/compare.rs`, `uitest/mod.rs` (all in `crates/notepadex/src`).
