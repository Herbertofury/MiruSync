//! Native controls remain above the WebView child, including a guaranteed exit.
use super::*;
use crate::browse::{Action, Nav, Pane, TOOLBAR, Target, UNSUPPORTED};

fn action(
    id: &'static str,
    text: &'static str,
    command: Action,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    button(id, text, Command::Browse(command), cx).debug_selector(|| id.to_owned())
}

impl Desktop {
    pub(crate) fn browse_panel(
        &self,
        pane: &Pane,
        compact: bool,
        native: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let root = column()
            .id("browse-panel")
            .role(Role::Application)
            .aria_label("MiruBrowse · public SIMKL website")
            .size_full()
            .bg(rgb(INK))
            .text_color(rgb(TEXT))
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &NextFocus, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &PrevFocus, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|ui, _: &OpenBrowse, w, cx| ui.close_browse(w, cx)))
            .on_action(cx.listener(|ui, _: &Close, _, cx| ui.quit(cx)))
            .on_key_down(cx.listener(Self::key));
        let close = action(
            "browse-close",
            if compact && pane.page.is_some() {
                "Library"
            } else {
                "Back to library"
            },
            Action::Close,
            cx,
        );
        if let Some(page) = &pane.page {
            let line = pane.message.clone().unwrap_or_else(|| {
                "simkl.com   /   Public media pages only. Website and API sign-in are separate."
                    .into()
            });
            return root
                .on_action(cx.listener(|ui, _: &Refresh, w, cx| {
                    ui.browse_action(Action::Navigate(Nav::Reload), w, cx)
                }))
                .child(
                    column()
                        .flex_none()
                        .h(px(TOOLBAR))
                        .px(px(12.))
                        .gap(px(6.))
                        .justify_center()
                        .child(
                            row()
                                .child(close)
                                .child(action(
                                    "browse-back",
                                    "Back",
                                    Action::Navigate(Nav::Back),
                                    cx,
                                ))
                                .child(action(
                                    "browse-forward",
                                    "Forward",
                                    Action::Navigate(Nav::Forward),
                                    cx,
                                ))
                                .child(action(
                                    "browse-reload",
                                    "Reload",
                                    Action::Navigate(Nav::Reload),
                                    cx,
                                ))
                                .child(space())
                                .when(pane.card.is_some(), |r| {
                                    r.child(primary(action(
                                        "browse-choose",
                                        "Use page",
                                        Action::ChoosePage,
                                        cx,
                                    )))
                                })
                                .child(action("browse-edit", "Links", Action::EditLink, cx))
                                .child(action(
                                    "browse-original",
                                    "Original in browser",
                                    Action::External(page.target),
                                    cx,
                                )),
                        )
                        .child(label(
                            line,
                            12.,
                            if pane.message.is_some() { WARM } else { MUTED },
                        )),
                );
        }
        let pad = if compact { 14. } else { 26. };
        root.p(px(pad))
            .gap(px(14.))
            .child(
                row().flex_none()
                    .child(icon(GLOBE, 24., MINT))
                    .child(strong("MiruBrowse", 22., TEXT))
                    .child(strong("SIMKL", 13., BLUE))
                    .child(space())
                    .child(close)
            )
            .child(
                column()
                    .id("browse-body")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .gap(px(12.))
                    .child(label(
                        "Website only. Opening a page does not sign in to the API, sync your library or mark a title watched.",
                        13., MUTED,
                    ).flex_none())
                    .when(!native, |d| d.child(label(UNSUPPORTED, 13., WARM).flex_none()))
                    .when_some(pane.message.clone(), |d, text| d.child(label(text, 13., WARM).flex_none()))
                    .when_some(pane.card.as_ref(), |d, card| {
                        let value = pane.input.read(cx).text();
                        let preview = card.resolve(value);
                        let anime = card.anime_numbering();
                        let mut card_panel = column()
                            .flex_none()
                            .rounded_lg()
                            .bg(gradient(0x152b33, PANEL))
                            .gap(px(9.))
                            .p(px(16.))
                            .child(
                                row().flex_wrap()
                                    .child(meta("SELECTED TITLE"))
                                    .when_some(anime, |r, numbering| r
                                        .child(strong(format!("Local: {}", numbering.label()), 12., BLUE))
                                        .child(space())
                                        .child(meta("LINK ONLY  /  NO SYNC")))
                            )
                            .child(strong(card.label.clone(), 18., TEXT))
                            .child(label(
                                if anime.and_then(AnimeNumbering::refusal).is_some() {
                                    "Review this card in the library. No episode will be chosen automatically."
                                } else if anime.is_some() {
                                    "Paste a public SIMKL anime link. Check the series and release before opening."
                                } else if native {
                                    "Paste a SIMKL link, or browse SIMKL home and click Use page on the right show. Check the episode before opening."
                                } else {
                                    "Paste the public page for this title. A series link uses the episode on your card. Check the show before opening."
                                },
                                13., MUTED,
                            ))
                            .child(
                                row()
                                    .rounded_md()
                                    .h(px(36.))
                                    .px(px(10.))
                                    .bg(rgb(INK))
                                    .border_1()
                                    .border_color(rgb(BORDER))
                                    .child(div().flex_1().min_w(px(0.)).child(pane.input.clone()))
                                    .when(!value.is_empty() || self.browse.previous(card).is_some(), |r| r.child(
                                        action("browse-forget","Forget link",Action::Forget,cx).h(px(26.))
                                    ))
                            );
                        card_panel = match preview {
                            Ok(link) => card_panel
                                .when_some(anime, |panel, local| {
                                    let text = match local {
                                        AnimeNumbering::Absolute(n) => format!("Proposed SIMKL episode {n}  ·  From your local number, not verified online."),
                                        _ => "SIMKL title page only  ·  No local episode number.".into(),
                                    };
                                    panel.child(label(text, 13., BLUE))
                                })
                                .child(label(link.as_str().to_owned(), 13., MINT).truncate())
                                .child(
                                    row()
                                        .when(native, |r| r.child(primary(action(
                                            "browse-open", "Open in MiruBrowse", Action::Open(Target::Card), cx,
                                        ))))
                                        .child(action(
                                            "browse-external", "Open in system browser", Action::External(Target::Card), cx,
                                        ))
                                ),
                            Err(_) if value.trim().is_empty() => {
                                if let Some(reason) = anime.and_then(AnimeNumbering::refusal) {
                                    card_panel.child(label(reason, 13., WARM))
                                } else {
                                    card_panel.child(label(
                                        "No automatic lookup. Your local title and filename stay on this device.", 12., MUTED,
                                    ))
                                }
                            }
                            Err(reason) if pane.message.as_deref() == Some(reason.as_str()) => card_panel,
                            Err(reason) => card_panel.child(label(reason, 13., WARM)),
                        };
                        d.child(card_panel)
                    })
                    .child(
                        row()
                            .flex_none()
                            .child(strong("SIMKL home", 14., TEXT))
                            .child(space())
                            .when(native, |r| r.child(action(
                                "browse-home", "Visit in MiruBrowse", Action::Open(Target::Home), cx,
                            )))
                            .child(action(
                                "browse-home-external", "Visit in system browser", Action::External(Target::Home), cx,
                            ))
                    )
                    .child(label(
                        "Links are remembered for this card until you quit MiruSync. Sign-in and other sites use your system browser.",
                        12., MUTED,
                    ).flex_none())
            )
    }
}
