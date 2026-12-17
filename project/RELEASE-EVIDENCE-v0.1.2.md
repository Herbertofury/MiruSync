# MiruSync v0.1.2 release candidate evidence

This is a qualification record, not a release announcement. It does not change the [scope](BRIEF.md), prior preview records, or candidate source and package identity.

- Windows x64 CI candidate: [source 1fdb0000](https://github.com/Herbertofury/MiruSync/commit/1fdb0000b97a87b8b14f302806f6ae55032ea854), tree `28a3cef5c4358e4c5abea849d488c9d22183524d`.
- [Windows job 151196322406](https://github.com/Herbertofury/MiruSync/actions/runs/49150587270/job/151196322406), [artifact 16691733157](https://github.com/Herbertofury/MiruSync/actions/runs/49150587270/artifacts/16691733157). Archive SHA-256: `cfe6b2fe66102c425eabcba641825d57cf90bba29703a67ce8bea4a881e49929`. The ZIP was fetched and checked with the [versioned release verifier](../scripts/windows/verify-release.py), including the native v0.1.1 upgrade receipt requirement, on December 17, 2026.
- Verified Setup SHA-256: `38ea892356abf3a57260103bd7edb9c3ab374f13724bf9d60d9a37d8881d7557`.
- Verified Portable SHA-256: `11614fae7e33f0a7026fe5acbbe19e42b52bef1af354966b7b4bff2f4d497ed1`.

## Passed for the pinned candidate

- Native Windows x64 Setup upgraded from the pinned v0.1.1 preview, reused its install location, matched the packaged files, opened, closed and reopened the native window, and uninstalled without removing the synthetic library. This is not evidence of downgrade or rollback, or of Portable launching interactively.
- Separate same-source native tests decoded H.264 with a controlled Windows media player. Two distinct episodes produced 271 and 98 decoded frames and 4,008 and 1,603 ms of credited viewing; pause and stopped-session drain were observed. This was the isolated GSMTC fixture with a 25% watch threshold, not the full free episode or interactive playback in the distributed desktop binary.
- The same job separately opened and closed a native WebView2 child twice against an offline fixture. This does not certify live provider navigation or account playback; the installer receipt explicitly excludes that.
- Local provider fixtures exercised SIMKL-related paths. They are not proof of live identity, delivery, or independent readback.

## Still open before stable

- Exercise the checked Windows package with a supported actual player, disposable library and an authorized free episode; record persisted history and rollback using a separate backup. Do not count a seek or synthetic event as real watched coverage.
- For live SIMKL, use same-computer browser consent and the approved app/identity. Verify the account and [exact TV episode](https://simkl.com/tv/16171/superman/season-1/episode-1/) beforehand. One scoped event only, followed by independent readback. If an acknowledgment is ambiguous, reconcile first; never blindly resend. This TV episode does not meet an anime-only acceptance gate. Never publish personal watch data, credentials, or database files.
- Installed browser-extension and named-site workflows, matched-platform performance, and public release/Hub/Wiki readback remain separate. A staged copy or passing CI alone does not satisfy these gates.
