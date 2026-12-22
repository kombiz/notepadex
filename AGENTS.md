# Working on this fork

This is a fork of [iairu/notepadex](https://github.com/iairu/notepadex). Some
things exist only here and never go upstream: this file, `verify.sh`,
`.devcontainer/`, the last lines of `.gitignore`, and `impl Drop for Ui` at the
end of `crates/notepadex/src/uitest/driver.rs`.

## Branches

| Branch | What it is |
| --- | --- |
| `develop` | A copy of upstream's `develop`. Never commit to it. |
| `fork/main` | `develop`, plus what exists only here, plus the fixes accepted here. |
| `task/<ID>/<slug>` | One fix. Starts at `develop`, so that it can go upstream as it is. |

Update a task branch from `develop` only. Never merge `fork/main` into it, and
never press "Update branch" on its pull request: both put the fork's own files
into the fix.

## The gate

1. Write a test that fails without the fix. Fix it. Commit.
2. Push the branch and open a draft pull request here, into `fork/main`.
3. Run the sandbox: `.devcontainer/verify-branch <branch>` from a checkout of
   `fork/main`. It merges the branch into the newest `fork/main` in a throwaway
   worktree and runs `verify.sh` there, in E2B. Exit 0 is a pass. When E2B is
   not available, `.devcontainer/verify-branch <branch> docker` uses the Docker
   host that `verify-run` is set up with.
4. Look at the pictures (see below).
5. Get two reviews of the exact commit, by `gpt-6.3-astra` and `gemini-4-neon`.
   Each posts its verdict on the pull request, with the full commit SHA.

A new commit needs steps 3 to 5 again. Then merge it into `fork/main`.

A pull request to upstream goes to its `develop`, from the same task branch,
and only after the owner of this fork says yes to that pull request.

## What the sandbox checks

Formatting, `cargo test --workspace --all-targets` (as upstream's CI: no
doctests, and tests marked `#[ignore]` are skipped), Clippy for the desktop, and
Clippy for the web app. All of it on Linux.

It does **not** check what upstream's CI does on Windows (code under
`cfg(windows)`, the release build, the installer), the tests in
`crates/nex-lsp/web`, or the build of the website and the web app. Say so in the
pull request when a fix touches one of these.

## Interface tests

`crates/notepadex/src/uitest` runs the real program without a window. In the
sandbox every such test leaves a picture of its last screen, in
`artifacts/shots/` of the run folder. `verify-branch` prints that folder on its
last line. Use made-up text in tests, never real files.
