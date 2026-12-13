use super::*;

const DISCOVERY: &str =
    "Find players shows Windows app IDs without media titles. Start a video if an app is missing.";
const SCOPE: &str = "Only selected apps are tracked. Browsers can include private tabs. Titles and playback history are saved in this local library.";
const STOP: &str = "Stop, pause or close MiruSync to end desktop tracking. This does not stop an independent tracker.";
const OTHER: &str = "Windows media session discovery isn’t available on this system. This library can still receive updates from a separate tracker.";
const MPV: &str =
    "On Unix, run miru-tool mpv <database> <local-file> to play one chosen video with mpv.";

impl Desktop {
    pub(crate) fn player_panel(
        &self,
        compact: bool,
        windows: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.players.selected().count();
        let found = self.players.found.as_deref();
        let busy = self.players.active();
        let phase = self.players.phase;
        let status = match phase {
            Phase::Off if self.model.data.paused => "Tracking paused",
            Phase::Off => "Desktop tracking off",
            Phase::Looking => "Looking for media apps…",
            Phase::Starting => "Starting desktop tracking…",
            Phase::Active => "Tracking selected apps",
            Phase::Stopping => "Stopping desktop tracking…",
        };
        let details = column()
            .flex_none()
            .bg(rgb(PANEL))
            .rounded_lg()
            .gap(px(6.))
            .p(px(14.))
            .child(strong(status, 16., if busy { MINT } else { BLUE }))
            .when(windows, |d| {
                d.child(label(DISCOVERY, 13., TEXT))
                    .child(label(SCOPE, 13., WARM))
                    .child(label(STOP, 13., MUTED))
            })
            .when(!windows, |d| {
                d.child(label(OTHER, 13., TEXT))
                    .when(cfg!(unix), |d| d.child(label(MPV, 13., MUTED)))
            });
        let footer = row()
            .flex_none()
            .gap(px(12.))
            .when(windows && phase == Phase::Off, |d| {
                d.child(button(
                    "discover",
                    if found.is_some() {
                        "Find again"
                    } else {
                        "Find players"
                    },
                    Command::FindPlayers,
                    cx,
                ))
            })
            .when(found.is_some(), |d| {
                d.child(strong(format!("{selected} selected"), 13., TEXT))
            })
            .child(space())
            .when(
                windows && phase == Phase::Off && selected > 0 && !self.model.data.paused,
                |d| {
                    d.child(primary(button(
                        "start-tracking",
                        "Track selected apps",
                        Command::StartPlayers,
                        cx,
                    )))
                },
            )
            .when(busy && phase != Phase::Stopping, |d| {
                d.child(
                    button("stop-tracking", "Stop tracking", Command::StopPlayers, cx)
                        .text_color(rgb(WARM)),
                )
            })
            .when(self.model.data.paused && !busy, |d| {
                d.child(button("unpause", "Resume tracking", Command::Pause, cx))
            });
        let mut rows = column()
            .id("player-ids")
            .min_h(px(0.))
            .flex_1()
            .gap(px(7.))
            .overflow_y_scroll();
        if let Some(found) = found {
            if found.is_empty() {
                rows = rows.child(label(
                    "No active media apps found. Start a video and try again.",
                    14.,
                    MUTED,
                ));
            }
            for (index, (id, checked)) in found.iter().enumerate() {
                if busy {
                    if *checked {
                        rows = rows.child(
                            row()
                                .flex_none()
                                .gap(px(10.))
                                .p(px(12.))
                                .bg(rgb(SELECT))
                                .rounded_md()
                                .child(icon(CHECK, 16., MINT))
                                .child(label(id.clone(), 14., TEXT)),
                        );
                    }
                } else {
                    let caption = format!(
                        "{} · {}",
                        id,
                        if *checked { "Selected" } else { "Not selected" }
                    );
                    let choice =
                        control(("player", index), caption, Command::ChoosePlayer(index), cx)
                            .w_full()
                            .flex_none()
                            .min_h(px(43.))
                            .p(px(10.))
                            .gap(px(12.))
                            .bg(rgb(if *checked { SELECT } else { PANEL }))
                            .child(
                                row()
                                    .size(px(19.))
                                    .flex_none()
                                    .border_1()
                                    .rounded_md()
                                    .justify_center()
                                    .border_color(rgb(if *checked { MINT } else { MUTED }))
                                    .when(*checked, |d| d.child(icon(CHECK, 14., MINT))),
                            )
                            .child(
                                label(id.clone(), 14., TEXT)
                                    .min_w(px(0.))
                                    .whitespace_normal(),
                            );
                    rows = rows.child(choice);
                }
            }
        }
        column()
            .id("media-players")
            .size_full()
            .bg(rgb(INK))
            .p(px(if compact { 14. } else { 26. }))
            .gap(px(12.))
            .role(Role::Application)
            .aria_label("Media players")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &NextFocus, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &PrevFocus, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|ui, _: &Close, _, cx| ui.quit(cx)))
            .on_action(cx.listener(|ui, _: &OpenPlayers, w, cx| ui.toggle_players(w, cx)))
            .on_key_down(cx.listener(Self::key))
            .child(
                row()
                    .flex_none()
                    .child(icon(PLAYERS, 24., MINT))
                    .child(strong("Media players", 22., TEXT))
                    .child(space())
                    .child(button(
                        "players-close",
                        "Back to library",
                        Command::Players,
                        cx,
                    )),
            )
            .child(details)
            .when_some(self.error.as_ref(), |d, e| {
                d.child(label(e.clone(), 13., ERROR))
            })
            .child(rows)
            .child(footer)
    }
}
