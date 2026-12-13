# What is ready?

This is a **development preview**. A working local test is useful on its own. It doesn't certify Windows playback, a remote account change or a public release.

## Evidence

The [acceptance ledger](../project/STATUS.md) is the authority for the current build. The [original scope](../project/BRIEF.md) keeps every requirement. This index groups those IDs by question, not by completion percentage.

| Question | Scope |
| --- | --- |
| What has been compared, and on what hardware? | T001–T008, T074–T082, T118–T119 |
| What runs in the background, and how much does it cost? | T009–T018 |
| Which players and filenames are understood? | T019–T024, T121 |
| Can I connect SIMKL or use an actual provider website? | T025–T036, T124 |
| Which desktop controls and playback indicators work? | T037–T042, T073 |
| Which other accounts can I use independently? | T043–T047, T086–T091, T122 |
| How are privacy, recovery and updates handled? | T048–T053, T116–T117 |
| What was built, tested and packaged? | T054–T062 |
| Is a watch counted at the right time and only once? | T063–T072, T083–T085 |
| Which browsers and streaming sites work end to end? | T092–T102, T120, T123 |
| Can I discover releases or manage a large library? | T103–T115, T125 |

## Release gates

**G001 is open.** A development checkout, a binary that compiles, a screenshot and a successful fixture are all different from a tested release.

- **Local playback:** verify the actual player and UI across pause, seek, restart, two simultaneous players, episode changes and rewatches. Test thresholds at 1%, 25%, 50%, 75%, 90% and 100%.
- **Account delivery:** use an authorized account, confirm the exact media identity and remote change, and exercise offline recovery, expiration, conflicts and account isolation.
- **Browser and desktop:** verify approved sites, accessibility, session persistence, resource release, tray behavior and uncapped library workflows on the intended operating system.
- **Performance:** attach [matched workload evidence](Benchmarks.md) with misses and regressions, not just successful timings.
- **Distribution:** verify the actual Windows package, provenance, checksum, install, restart, rollback and recovery. Check source, published documentation and complete private checkpoint readback separately.

[Try the independent local check](Getting-Started.md) · [Inspect support by source](Support-Matrix.md)
