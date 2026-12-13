# MiruSync contributor contract

MiruSync is the native Rust + GPUI media tracker at [Herbertofury/MiruSync](https://github.com/Herbertofury/MiruSync). [The project brief](project/BRIEF.md) is the scope baseline. Keep requirement IDs stable and record exact evidence separately; an implementation and its real runtime acceptance are different milestones.

- Keep the desktop interface, event-driven tracking adapters, local domain/storage and provider transport separately testable. Do not turn the native app into a website or keep the GUI/browser alive to track in the background.
- Local progress is private. Sync is opt-in per provider, with an explicit account and direction. Use synthetic tests and official APIs; never resolve a missing token by inspecting unrelated accounts or browser data. No token, session cookie or personal watch history in outputs.
- Apply [the shared product invariants](https://github.com/Herbertofury/Athena/blob/main/guidance/PRODUCT_INVARIANTS.md) and [portfolio pillars](https://github.com/Herbertofury/Athena/blob/main/guidance/PORTFOLIO_PILLARS.md). Preserve the entire library, user choices, state and behavior across performance work. Compare equivalent workflows before claiming a speed or resource advantage.
- Keep coverage based on actual played intervals, not a seek or current position. Require current media/session identity when accepting a playback event. Keep local watch state, provider queue state and provider acknowledgments distinct.
- Run format, workspace tests and target checks. Shipping requires evidence for the exact binary, target operating system, player/provider path, packaging and checksums. Website or compile evidence is not native runtime evidence.
- Changes land on review branches before approval. Keep generated files and the Wiki's canonical Git-backed source synchronized, and never fabricate a release URL.
