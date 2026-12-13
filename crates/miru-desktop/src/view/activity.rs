use super::*;
use crate::history::Record;
use miru_core::Action;
use std::collections::HashMap;

const FOOTER: &str =
    "Local records only. Viewed time excludes skips and resets per title when you start a rewatch.";

impl Desktop {
    pub(super) fn history_panel(
        &self,
        history: &History,
        compact: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let titles: HashMap<_, _> = self.model.data.titles.iter().map(|e| (e.id, e)).collect();
        let stats = history.stats(&self.model.data.titles);
        let count = history.rows().count();
        let stat = |name: &'static str, value: String, tint: u32| {
            column()
                .flex_1()
                .rounded_lg()
                .bg(rgb(PANEL))
                .p(px(12.))
                .gap(px(5.))
                .child(meta(name))
                .child(strong(value, if compact { 16. } else { 20. }, tint))
        };
        column()
            .id("history-panel")
            .size_full()
            .bg(rgb(INK))
            .p(px(if compact { 14. } else { 26. }))
            .gap(px(12.))
            .role(Role::Application)
            .aria_label("Watch history")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &NextFocus, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &PrevFocus, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|ui, _: &Close, _, cx| ui.quit(cx)))
            .on_action(cx.listener(|ui, _: &Refresh, _, cx| ui.refresh(true, cx)))
            .on_action(cx.listener(|ui, _: &OpenHistory, w, cx| ui.close_history(None, w, cx)))
            .on_key_down(cx.listener(Self::key))
            .child(
                row()
                    .flex_none()
                    .child(icon(HISTORY, 24., MINT))
                    .child(strong("Watch history", 22., TEXT))
                    .child(space())
                    .child(
                        control(
                            "history-refresh",
                            "Refresh watch history",
                            Command::Refresh,
                            cx,
                        )
                        .size(px(34.))
                        .justify_center()
                        .child(icon(REFRESH, 17., MUTED)),
                    )
                    .child(button(
                        "history-close",
                        "Back to library",
                        Command::CloseHistory(None),
                        cx,
                    )),
            )
            .when_some(self.error.as_ref(), |d, e| {
                d.child(label(e.clone(), 13., ERROR))
            })
            .child(
                row()
                    .flex_none()
                    .gap(px(10.))
                    .child(stat(
                        "MARKED WATCHED",
                        format!("{} of {}", stats.watched, stats.titles),
                        MINT,
                    ))
                    .child(stat("VIEWED IN CURRENT PASSES", stats.coverage(), BLUE))
                    .child(stat("HISTORY EVENTS", count.to_string(), TEXT)),
            )
            .child(
                row()
                    .flex_none()
                    .when_some(history.selected.or(self.model.selected), |r, id| {
                        let filters = if history.selected.is_some() {
                            r.child(button(
                                "show-all",
                                "All titles",
                                Command::FilterHistory(None),
                                cx,
                            ))
                        } else {
                            r.child(button(
                                "show-one",
                                "Selected title only",
                                Command::FilterHistory(Some(id)),
                                cx,
                            ))
                        };
                        let text = titles.get(&id).map_or_else(
                            || "Title unavailable".to_string(),
                            |e| title_with_numbers(e),
                        );
                        filters.child(label(text, 13., MUTED).min_w(px(0.)).truncate())
                    })
                    .child(space())
                    .child(meta("LATEST CHANGES FIRST").flex_none()),
            )
            .when(count == 0, |d| {
                d.child(
                    column()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap(px(10.))
                        .child(icon(HISTORY, 32., MINT))
                        .child(strong("No watch events yet", 20., TEXT))
                        .child(label(
                            "Play a tracked title or mark one watched to begin.",
                            13.,
                            MUTED,
                        )),
                )
            })
            .when(count > 0, |d| {
                d.child(
                    column()
                        .id("history-rows")
                        .min_h(px(0.))
                        .flex_1()
                        .gap(px(7.))
                        .overflow_y_scroll()
                        .children(history.rows().map(|record| {
                            event_row(record, titles.get(&record.event.media_id).copied(), cx)
                        })),
                )
            })
            .child(label(FOOTER, 12., MUTED).flex_none())
    }
}

fn event_row(record: &Record, title: Option<&Entry>, cx: &Context<Desktop>) -> Stateful<Div> {
    let event = &record.event;
    let label_text = title.map_or_else(|| "Title unavailable".to_string(), title_with_numbers);
    let (icon_path, tint) = match event.action {
        Action::Watching => (PLAY, BLUE),
        Action::Watched => (CHECK, MINT),
        Action::Unwatched => (HISTORY, WARM),
    };
    let progress = format!(
        "{} viewed  ·  At {}",
        clock(event.viewed_ms),
        clock(event.position_ms)
    );
    let caption = format!(
        "Open {label_text}, {}, {}, {progress}",
        record.action(),
        record.time
    );
    control(
        ("event", event.id as u64),
        caption,
        Command::CloseHistory(Some(event.media_id)),
        cx,
    )
    .w_full()
    .flex_none()
    .min_h(px(62.))
    .gap(px(12.))
    .p(px(10.))
    .child(
        row()
            .size(px(31.))
            .rounded_md()
            .justify_center()
            .bg(rgb(DIM))
            .flex_none()
            .child(icon(icon_path, 17., tint)),
    )
    .child(
        column()
            .flex_1()
            .child(strong(label_text, 14., TEXT).truncate())
            .child(label(record.time.clone(), 12., MUTED)),
    )
    .child(
        column()
            .items_end()
            .flex_none()
            .child(strong(record.action(), 13., tint))
            .child(label(progress, 12., MUTED)),
    )
    .child(icon(OPEN, 15., MUTED))
}
