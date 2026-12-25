# Blockers

Checked 2026-12-25 at `967920e3` (`develop`). The steps are those of the build order in [V1.md](V1.md).

## Outside this repository

| Blocker | What must happen | Blocks |
| --- | --- | --- |
| The plugin check needs a Windows 11 machine with the seven plugins | Somebody starts one and follows [docs/fork-windows.md](../docs/fork-windows.md) | Step 4 |

Nothing outside this repository blocks steps 1 to 3.

## Inside this repository: order of work

| Step | Needs first | Why |
| --- | --- | --- |
| 1. Fork and commit in About | nothing | Without it nobody can tell the fork's build from upstream's |
| 2. `develop` into `main` | 1 | V1 is checked on one build, and that build must have step 1 |
| 3. Update on Linux | 2 | `notepadex-update` builds `main` |
| 4. Windows zip and plugins | 2, and a Windows 11 machine | The zip comes from the `ci.yml` run of step 2 |

Do not wait for step 1 to try the plugins: the zip of the run for [#32](https://github.com/kombiz/notepadex/pull/32) has 0.6.8 already. A fault found there early is cheaper. GitHub keeps that zip until 2027-03-25.

## A cost, not a blocker

Upstream moves fast: on 2026-12-25, one day after 0.6.8, its `develop` had 69 commits that this fork lacks. A later merge has more conflicts. V1 does not wait for the next one.
