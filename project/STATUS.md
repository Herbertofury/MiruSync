# MiruSync acceptance ledger

The exact scope and every requirement ID are recorded in [BRIEF.md](BRIEF.md). Nothing in this ledger supersedes that scope. A development preview is not final acceptance G001.

| Lane | First slice | Proof required before marking verified |
| --- | --- | --- |
| Local tracking | Media identity, real played coverage, persisted progress and completion | Multiple thresholds; pause, seek, restart, two players, replay without duplicate completion |
| Native desktop | GPUI library and local edits | Native window rendering, real edits and state after relaunch |
| Media detection | Windows session adapter | Target build *and* Windows playback-to-observation receipt |
| Provider sync | SIMKL transport and durable queue | Local adversarial fixtures first; real account test only with authorization |
| Project hub | Responsive linked readiness and documentation | Desktop/mobile interactions and all project routes verified |
| Wiki | Repository-backed onboarding and technical docs | Relative path/anchor checks; hosted Wiki readback only after publication |
| Release | Windows install or portable distribution | Exact package/policy, runnable OS proof, checksum and recovery instructions |
| Benchmark | Equivalent competitor and MiruSync workloads | Reproducible measurements on the same platform with complete process trees |

The first implementation wave starts from `d0ed6f0f54ae4e9b1b93e06faa514cf01d02b188`. Every lane above remains open until its corresponding evidence is recorded. Secondary providers, integrated browser, browser extension, release calendar and cross-platform parity remain in scope in the brief and are not covered by the first slice.

## First build verification (2026-12-13)

| Lane | Verified | Still open |
| --- | --- | --- |
| Core + tool | Bundled SQLite storage; unique viewed intervals, per-source thresholds, corrections, history and replays exercised on Linux. The combined offline smoke recorded exactly 50% and preserved it across processes. | Full real-player matrix, crash and recovery cases on each shipping OS, and long library parity. |
| Desktop | GPUI rendered and accepted real test input in an isolated Linux offscreen context; authoring and persistent library workflow tested. Windows x64 executable cross-linked. | Windows-launched UI and playback test, accessibility on target OS, broader workflows and signed installer. |
| Windows session detection | Read-only selected-player GSMTC code exercised by nine fixture checks and compiled/linked for Windows x64. | Proof with real supported Windows players, including pauses, switch/stop, seek and timeline freshness. |
| SIMKL | Provider V2 PKCE callback and account-scoped SQLite outbox tested locally, with provider requests against fixtures. | Registered client, real owner opt-in, exact Windows test, live delivery and reconciliation/account-management verification. |
| Hub + Wiki | Offline search, theme, coverage calculator and responsive navigation tested in Chromium. The Markdown Wiki export preserves the original greeting and has a searchable static twin. | GitHub Pages setup and remote Wiki readback; the source preview is not equivalent to public deployment. |

This milestone is a development preview. All remaining requirements in the full brief are still open unless an exact receipt establishes acceptance. Provider counts, unsupported players and competitor speed ratings are not inferred. No account credentials, personal media, or sync activity are required to try the local library.
