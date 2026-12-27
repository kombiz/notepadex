# Blockers

Checked 2026-12-27 at `8fd86082` (`main`).

**Nothing blocks version one: it is done.** The proof is in [V1.md](V1.md).

For later work:

| Blocker | What must happen | Blocks |
| --- | --- | --- |
| Windows changes have no automatic check before `develop` | Somebody checks them by hand on Windows 11, as in [docs/fork-windows.md](../docs/fork-windows.md), or waits for the `ci.yml` run of the pull request into `main` | Fixes of plugins and of the installer |
| Upstream moves fast: 0.6.13 is out, the fork has 0.6.9 | The owner says when to merge it. A later merge has more conflicts. | Upstream's fixes since 0.6.9 |
