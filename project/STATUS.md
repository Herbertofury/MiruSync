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

## Next local verification batch (not the first Windows CI commit)

- The Linux mpv adapter observed a real synthetic clip, passed an independent pause-and-seek case, and kept two concurrent episodes separate in a shared SQLite library. An earlier 100% experiment undercounted the final interval. At the later tracking-preview source tree, three controlled Linux mpv trials reached exactly 16,000 ms on the synthetic 16,000 ms clip; separate seek and truncation cases remained incomplete. That is narrow Linux evidence only. EOF alone is not evidence that a title was watched.
- The native library adds category correction, per-title privacy and rewatch handling. An isolated test exercised keyboard navigation through a 1,001-title SQLite library. Backup restores into a new file, refuses replacement, and rejects incompatible or inconsistent evidence.
- Connect records only an explicit tab capture and exports local JSONL. Tests used real Chromium HTML5 playback with the Chrome extension API boundary substituted. No installed-extension, named-site, or live native-messaging claim.
- The provider bridge can verify a specific remote movie/episode history result without resending. Isolated TLS and identity checks do not certify live personal-account support.
- [Reproducible profiler](../scripts/profile/README.md) and its raw fixture receipts cover local Linux test workloads only; competitor, power, and Windows measurements remain open.

## Tracking-preview package verification

The Windows build job starts from an independently pinned Git tree. Verify a downloaded Actions artifact in a clean directory with `scripts/verify-windows-preview.py` and the digest reported by the official Actions artifact record. Supply the exact source commit shown for the run, not the short SHA of an earlier preview. The validator checks the outer digest, inner ZIP paths, file manifest, embedded commit and sample fixture, and x64 PE headers. It does not start the program or prove playback or SIMKL support.

Interactive evidence has separate gates: launch the exact Windows portable build from a fresh disposable user profile, create one local library item, play a known harmless clip, pause/seek and relaunch, and check persisted history. Check a public SIMKL page separately from API identity; visiting it must not write to the API queue or imply that API sync is connected. Record player version, build digest, observed history and any unexpected behavior. No personal account is needed for the local or website navigation gates.

### Frozen Windows tracking preview

[Windows CI run 49127948973](https://github.com/Herbertofury/MiruSync/actions/runs/49127948973) passed for `d1c45fa605a381eabface34edb3a123200ea354d` (NOT this later readiness branch). It built the Windows x64 software and ran the offline CLI library, replay rollback and SIMKL snapshot fixture. The unsigned portable package passed checksum, manifest, artifact-source and x64 executable-format verification. Interactive Windows desktop playback, a native embedded website and real SIMKL account operations remain separate and unverified. No later lane changes are in that package.

## Private readiness source after the frozen ZIP

These changes are in review source, not in the linked Windows download.

- **Desktop**: MiruBrowse opens on demand and maps a confirmed series URL to the selected episode. Linux GPUI tests and real captures cover card actions, the system-browser fallback, edit preservation and no new watch events. Windows GNU checks type-check the WebView2 adapter; the MSVC build and native embedded browser are unverified. This public-page panel does not provide embedded account sign-in.
- **Detection**: selected playing sessions with an initially blank title keep their existing retry timer. Unit tests and Windows x64 cross-link passed; real Windows playback is still unverified.
- **Sync**: the read-only SIMKL watchlist preview was exercised against local TLS fixtures, including consent cancellation, a safe account-bound reconnect and retry timing. It neither writes provider history nor imports into the local library. The live account flow still needs a registered client and the user's consent.
- **Hub and Wiki**: the offline guide and pinned package checker are browser-tested. They distinguish the frozen Windows build, later source work and unverified runtime gates.
- **Core recovery**: a restore defect was reproduced; no fix for it is included in this checkpoint.
