# Working on this fork

This is a fork of [iairu/notepadex](https://github.com/iairu/notepadex). Some
things exist only here and never go upstream: this file, `CLAUDE.md`, `.plan/`,
`docs/fork-windows.md`, `verify.sh`, `.devcontainer/`,
`packaging/linux/update.sh`, the updater that is switched off (`update::FORK`), the last
lines of `.gitignore`, and `impl Drop for Ui` at the end of
`crates/notepadex/src/uitest/driver.rs`.

What comes next: [.plan/V1.md](.plan/V1.md). What is in the way:
[.plan/BLOCKERS.md](.plan/BLOCKERS.md).

## Branches

| Branch | What it is |
| --- | --- |
| `task/<ID>/<slug>` | One change. Starts at `develop`. |
| `develop` | Where the changes come together: upstream's `develop`, plus what exists only here. |
| `main` | What people run. Gets `develop` by pull request, never a commit of its own. |

Upstream's own branch is `upstream/develop`. Its news come in with a task branch
that merges it. Upstream leaves the version in `Cargo.toml` behind, so write the
release that came in there: `.github/scripts/stamp-version.sh 0.6.9`. **? > About
NotepadEX** shows it, with the commit in a build by `packaging/linux/update.sh`.

Always name the fork in `gh` commands: `-R kombiz/notepadex`, or as the argument
where there is no `-R`, as in `gh repo view kombiz/notepadex`. In a clone with
an `upstream` remote `gh` can pick upstream instead.

## The gate

1. Write a test that fails without the fix. Fix it. Commit.
2. Push the branch and open a draft pull request here, into `develop`.
3. Run the sandbox: `.devcontainer/verify-branch <branch>` from a checkout of
   `develop`. It merges the branch into the newest `develop` in a throwaway
   worktree and runs `verify.sh` there, on the Docker host that `verify-run` is
   set up with. Exit 0 is a pass. `.devcontainer/verify-branch <branch> e2b`
   uses E2B instead.
4. Look at the pictures (see below).
5. Get two reviews of the exact commit, by `gpt-6.3-astra` and `gemini-4-neon`.
   Each posts its verdict on the pull request, with the full commit SHA. When
   Astra is not available, Neon alone is enough: say so on the pull request.

A new commit needs steps 3 to 5 again. Then merge it into `develop`.

A pull request to upstream needs a branch of its own, from `upstream/develop`
with only the fix on it, and the yes of the owner of this fork to its exact
change and text.

## From `develop` to `main`

Open a draft pull request from `develop` into `main` and merge it with a merge
commit. What is in it has passed the gate already. GitHub also runs `ci.yml` for
it, on Windows too, when you mark it ready; look at the result before the merge.

`notepadex-update` (`packaging/linux/update.sh`) builds and installs `main` on a
Linux computer, whenever its user wants to.

The Release workflow is switched off in this fork's settings: it would publish a
public release after every push to `main`. Do not switch it on without the
owner's yes.

## What the sandbox checks

Formatting, `cargo test --workspace --all-targets` (as upstream's CI: no
doctests, and tests marked `#[ignore]` are skipped), Clippy for the desktop, and
Clippy for the web app. All of it on Linux.

It does **not** check what upstream's CI does on Windows (code under
`cfg(windows)`, the release build, the installer), the tests in
`crates/nex-lsp/web`, or the build of the website and the web app. Say so in the
pull request when a fix touches one of these.

Whole files that the sandbox does not compile: `apart.rs`, `host.rs`, `link.rs`,
`menubar.rs`, `own.rs`, `place.rs` and `win.rs` in `crates/notepadex/src/npp`,
`print_win.rs` and `shell_menu.rs` in `crates/notepadex/src`, and
`crates/nex-shell/src/com.rs`. Other files have Windows parts too. How to check
such a fix by hand: [docs/fork-windows.md](docs/fork-windows.md).

`verify.sh` must keep its `touch` step. The files arrive with old times, and
Cargo would test the code compiled in the image instead.

## Interface tests

`crates/notepadex/src/uitest` runs the real program without a window. In the
sandbox every such test leaves a picture of its last screen, in
`artifacts/shots/` of the run folder. `verify-branch` prints that folder on its
last line. Use made-up text in tests, never real files.
