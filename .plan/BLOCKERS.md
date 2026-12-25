# Blockers

Checked 2026-12-25 at `8157c89b` (`develop`). The steps are those of the build order in [V1.md](V1.md).

## Outside this repository

| Blocker | What must happen | Blocks |
| --- | --- | --- |
| The plugin check needs a Windows 11 machine with the seven plugins | Somebody starts one and follows [docs/fork-windows.md](../docs/fork-windows.md) | Step 6 |
| The Docker run needs a Docker host that `verify-run` is set up with | Somebody with that setup runs `.devcontainer/verify-branch <branch> docker` | Step 3 |

Nothing outside this repository blocks steps 1, 2, 4 and 5.

## Inside this repository: order of work

| Step | Needs first | Why |
| --- | --- | --- |
| 1. Merge #31 | nothing. Open as a draft on 2026-12-25 | Without it a new upstream release, or a failed lookup, can fail the installer test of step 4 |
| 2. Fork and commit in About | nothing | Without it nobody can tell the fork's build from upstream's |
| 3. One run with `docker` | nothing | `verify-branch` uses E2B unless told otherwise, and no pull request records a Docker run. Without E2B the gate would rest on an unproven path. |
| 4. `develop` into `main` | 1 and 2 | It is the first run of the Windows jobs in this fork. They can find faults that the sandbox cannot see. |
| 5. Update on Linux | 4 | `notepadex-update` builds `main` |
| 6. Windows zip and plugins | 4, and a Windows 11 machine | The zip comes from the `ci.yml` run of step 4 |

Steps 1, 2 and 3 can go on side by side. `develop` can go into `main` before step 2 is done. Then step 4 comes once more, because V1 is checked on one build.

## A cost, not a blocker

Upstream moves fast: on 2026-12-25, one day after 0.6.8, its `develop` had 69 commits that this fork lacks. A later merge has more conflicts. V1 does not wait for the next one.
