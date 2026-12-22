# Working on this fork

This is a fork of [iairu/notepadex](https://github.com/iairu/notepadex). This
file, `verify.sh` and `.devcontainer/` exist only here. Never send them upstream.

## Branches

| Branch | What it is |
| --- | --- |
| `develop` | A copy of upstream's `develop`. Never commit to it. |
| `fork/main` | `develop`, plus the sandbox files, plus the fixes accepted here. |
| `task/<ID>/<slug>` | One fix. Always starts at upstream's `develop`, so that it can go upstream as it is. |

## The gate

A fix passes all of these before it is merged into `fork/main`, and before it
is sent upstream:

1. A test that fails without the fix.
2. The sandbox: `.devcontainer/verify-branch <branch>` from a checkout of
   `fork/main`. It merges the branch into `fork/main` in a throwaway worktree
   and runs `verify.sh` in E2B: formatting, every test, Clippy. Exit 0 is a
   pass. `verify-branch <branch> docker` uses the local Docker host instead,
   for when the E2B credits have ended.
3. Two reviews of the exact commit, by `gpt-6.3-astra` and `gemini-4-neon`.
   Each posts its verdict, with the full commit SHA, on the pull request.
   A new commit needs both the sandbox and the reviews again.

Then open the pull request here, `task/...` into `fork/main`. A pull request to
upstream goes to its `develop`, and only after the owner of this fork says yes
to that pull request.

## Interface tests

`crates/notepadex/src/uitest` runs the real program without a window. Under
`verify.sh` every such test leaves a picture of its last screen, and the report
shows it. Look at the picture: use made-up text in tests, never real files.
