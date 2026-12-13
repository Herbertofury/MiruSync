//! One native GPUI scene. No remote assets or browser; every control has a local action.
use super::*;
use crate::model::{kind_name, numbers, remaining_ms};
use gpui::{
    Div, ElementId, FontWeight, Role, Stateful, Svg, div, linear_color_stop, linear_gradient,
    relative, rgb, svg,
};
use miru_core::{Entry, MediaKind};

const DIM: u32 = 0x182431;
const SELECT: u32 = 0x183832;
const WARM: u32 = 0xf7c486;
const ERROR: u32 = 0xff998d;
const HOVER: u32 = 0x223547;
const MARK: &str = "M2 12 Q12 -3 22 12 Q12 27 2 12 Z M10 9 L15 12 L10 15 Z";
const PLUS: &str = "M5 12h14M12 5v14";
const STAR: &str = "m12 2 3 6.6 7 .8-5 5 1.4 7-6.4-3.5-6.4 3.5 1.4-7-5-5 7-.8Z";
const CHECK: &str = "m4 12 5 5 11-11";
const CLOCK: &str = "M12 2a10 10 0 1 0 .01 0 M12 6v6l4 2";
const PLAY: &str = "M7 4v16l13-8Z";
const GRID: &str = "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z";
const FILM: &str = "M3 4h18v16H3zM7 4v16M17 4v16M3 9h4m10 0h4M3 15h4m10 0h4";
const TV: &str = "M3 5h18v13H3zM8 21h8";
const SPARK: &str = "M10 5Q10 13 2 13Q10 13 10 21Q10 13 18 13Q10 13 10 5ZM19 2v6M16 5h6";
const OTHER: &str = "M4 5h16v14H4zM8 9h8M8 14h4";
const SORT: &str = "M4 5h10M4 11h7M4 17h4M17 6v13m-4-4 4 4 4-4";
const REFRESH: &str = "M21 11a9 9 0 1 0-2 7M21 4v7h-7";
const PAUSE: &str = "M8 5v14M16 5v14";
const TUNE: &str = "M3 7h4m5 0h9M7 5h5v4H7zM3 17h10m5 0h3M13 15h5v4h-5z";
const EDIT: &str = "m5 15 12-12 4 4-12 12-6 2zM14 6l4 4";
const SEARCH_ICON: &str = "M10 3a7 7 0 1 0 .01 0M15 15l6 6";
const SHELF: &str = "M3 4v16M8 4v16M13 5l6-1 3 15-6 1z";

fn icon(path: &str, sz: f32, color: u32) -> Svg {
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="{path}" stroke="black" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8"/></svg>"#
    );
    svg()
        .data(source.as_bytes())
        .size(px(sz))
        .flex_none()
        .text_color(rgb(color))
}
fn label(s: impl Into<gpui::SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size + 6.))
        .text_color(rgb(color))
        .child(s.into())
}
fn strong(s: impl Into<gpui::SharedString>, size: f32, color: u32) -> Div {
    label(s, size, color).font_weight(FontWeight::SEMIBOLD)
}
fn row() -> Div {
    div().flex().flex_row().items_center().gap(px(8.))
}
fn column() -> Div {
    div().flex().flex_col().min_w(px(0.))
}
fn space() -> Div {
    div().flex_1()
}
fn meta(s: impl Into<gpui::SharedString>) -> Div {
    strong(s, 11., MUTED)
}
fn control(
    id: impl Into<ElementId>,
    title: impl Into<gpui::SharedString>,
    cmd: Command,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    let title = title.into();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(title)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .rounded_md()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(PANEL))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT))
        .hover(|s| {
            s.bg(rgb(
                if matches!(
                    cmd,
                    Command::Show(Edit::Add) | Command::Save | Command::Watched(_, _)
                ) {
                    0x95f8d8
                } else {
                    HOVER
                },
            ))
        })
        .focus_visible(|s| s.border_color(rgb(BLUE)))
        .on_click(cx.listener(move |this, _, window, cx| this.act(cmd, window, cx)))
}
fn button(
    id: &'static str,
    title: &'static str,
    cmd: Command,
    cx: &Context<Desktop>,
) -> Stateful<Div> {
    control(id, title, cmd, cx)
        .justify_center()
        .px(px(12.))
        .h(px(34.))
        .flex_none()
        .child(title)
}
fn primary(d: Stateful<Div>) -> Stateful<Div> {
    d.bg(rgb(MINT))
        .border_color(rgb(MINT))
        .text_color(rgb(INK))
        .font_weight(FontWeight::SEMIBOLD)
}
fn gradient(a: u32, b: u32) -> gpui::Background {
    linear_gradient(
        115.,
        linear_color_stop(rgb(a), 0.),
        linear_color_stop(rgb(b), 1.),
    )
}
fn bar(fraction: f64, color: u32) -> Div {
    div()
        .h(px(5.))
        .w_full()
        .rounded_full()
        .bg(rgb(BORDER))
        .child(
            div()
                .h_full()
                .w(relative(fraction.clamp(0., 1.) as f32))
                .rounded_full()
                .bg(rgb(color)),
        )
}
fn type_attrs(kind: MediaKind) -> (&'static str, u32, u32) {
    match kind {
        MediaKind::Anime => (SPARK, WARM, 0x443121),
        MediaKind::Movie => (FILM, BLUE, 0x213857),
        MediaKind::Television => (TV, MINT, 0x173d39),
        MediaKind::Unknown => (OTHER, MUTED, DIM),
    }
}
fn nav_icon(f: Filter) -> &'static str {
    match f {
        Filter::Library => GRID,
        Filter::Active => PLAY,
        Filter::Continue => CLOCK,
        Filter::Favorites => STAR,
        Filter::Watched => CHECK,
        Filter::Movies => FILM,
        Filter::TV => TV,
        Filter::Anime => SPARK,
        Filter::Unknown => OTHER,
    }
}

impl Desktop {
    fn sidebar(&self, wide: bool, cx: &Context<Self>) -> Div {
        let model = &self.model;
        column()
            .flex_none()
            .w(px(if wide { 208. } else { 62. }))
            .h_full()
            .bg(rgb(0x101721))
            .border_r_1()
            .border_color(rgb(BORDER))
            .child(
                row()
                    .h(px(73.))
                    .flex_none()
                    .px(px(if wide { 20. } else { 14. }))
                    .gap(px(9.))
                    .child(
                        row()
                            .size(px(33.))
                            .rounded_lg()
                            .bg(rgb(MINT))
                            .justify_center()
                            .child(icon(MARK, 25., INK)),
                    )
                    .when(wide, |d| d.child(strong("MiruSync", 20., TEXT))),
            )
            .child(
                column()
                    .id("nav")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(10.))
                    .gap(px(4.))
                    .children(Filter::ALL.into_iter().enumerate().map(|(index, f)| {
                        let n = model.data.titles.iter().filter(|e| f.matches(e)).count();
                        let active = model.filter == f;
                        let color = if active { MINT } else { MUTED };
                        column()
                            .flex_none()
                            .when(index == 0 || index == 5, |d| {
                                d.child(
                                    div()
                                        .pt(px(if index == 0 { 4. } else { 14. }))
                                        .pb(px(7.))
                                        .pl(px(12.))
                                        .when(wide, |d| {
                                            d.child(meta(if index == 0 {
                                                "MY LIBRARY"
                                            } else {
                                                "MEDIA TYPE"
                                            }))
                                        }),
                                )
                            })
                            .child(
                                control(
                                    ("filter", index),
                                    format!("{}: {n}", f.label()),
                                    Command::Filter(f),
                                    cx,
                                )
                                .w_full()
                                .h(px(38.))
                                .px(px(10.))
                                .gap(px(10.))
                                .bg(rgb(if active { SELECT } else { 0x101721 }))
                                .border_color(rgb(if active { 0x24564a } else { 0x101721 }))
                                .child(icon(nav_icon(f), 17., color))
                                .when(wide, |d| {
                                    d.child(strong(
                                        f.label(),
                                        13.,
                                        if active { MINT } else { TEXT },
                                    ))
                                    .child(space())
                                    .child(label(
                                        n.to_string(),
                                        12.,
                                        color,
                                    ))
                                }),
                            )
                    })),
            )
            .child(
                column()
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .p(px(10.))
                    .gap(px(6.))
                    .child(
                        control(
                            "threshold",
                            "Change auto-completion percentage",
                            Command::Show(Edit::Threshold),
                            cx,
                        )
                        .px(px(10.))
                        .h(px(36.))
                        .child(icon(TUNE, 17., BLUE))
                        .when(wide, |d| {
                            d.child(label("Completion", 13., TEXT))
                                .child(space())
                                .child(strong(format!("{}%", model.data.threshold), 13., BLUE))
                        }),
                    )
                    .child(
                        control(
                            "tracking",
                            if model.data.paused {
                                "Resume tracking"
                            } else {
                                "Pause tracking"
                            },
                            Command::Pause,
                            cx,
                        )
                        .px(px(10.))
                        .h(px(36.))
                        .child(icon(
                            if model.data.paused { PLAY } else { PAUSE },
                            17.,
                            if model.data.paused { WARM } else { MUTED },
                        ))
                        .when(wide, |d| {
                            d.child(label(
                                if model.data.paused {
                                    "Resume tracking"
                                } else {
                                    "Pause tracking"
                                },
                                13.,
                                TEXT,
                            ))
                        }),
                    ),
            )
    }
    fn header(&self, compact: bool, cx: &Context<Self>) -> Div {
        row()
            .flex_none()
            .h(px(68.))
            .gap(px(10.))
            .child(strong(
                self.model.filter.label(),
                if compact { 19. } else { 24. },
                TEXT,
            ))
            .child(label(self.model.visible.len().to_string(), 14., MUTED))
            .child(space())
            .when(!compact, |d| d.child(icon(SEARCH_ICON, 17., MUTED)))
            .child(
                div()
                    .w(px(if compact { 165. } else { 245. }))
                    .child(self.search.clone()),
            )
            .child(
                control("refresh", "Refresh library", Command::Refresh, cx)
                    .size(px(36.))
                    .justify_center()
                    .child(icon(REFRESH, 17., MUTED)),
            )
            .child(primary(
                control("add", "Add media", Command::Show(Edit::Add), cx)
                    .h(px(36.))
                    .px(px(12.))
                    .child(icon(PLUS, 17., INK))
                    .child("Add media"),
            ))
    }
    fn editor(&self, edit: Edit, compact: bool, cx: &Context<Self>) -> Div {
        let text = self.field.read(cx).text();
        let hint=match edit {
            Edit::Add|Edit::Rename(_) if !text.trim().is_empty()=>match miru_core::identify(text){
                Ok(i)=>format!("Local match: {}{}  ·  {}",i.title,numbers(i.year,i.season,i.episode,i.episode_end),kind_name(i.kind)),
                Err(e)=>e.to_string(),
            },
            Edit::Add=>"Use a release year for movies, S01E03 for TV or E03 for anime. Nothing leaves this device.".into(),
            Edit::Rename(_)=>"Keep season, episode or year to preserve numbering.".into(),
            Edit::Position(_)=>"A bookmark changes the position, not your viewed time.".into(),
            Edit::Threshold=>"Percent of the runtime actually watched, from 1 to 100. Skipping ahead does not count.".into(),
        };
        column()
            .bg(rgb(PANEL))
            .rounded_lg()
            .border_1()
            .border_color(rgb(BORDER))
            .p(px(13.))
            .mb(px(12.))
            .gap(px(7.))
            .flex_none()
            .child(
                row()
                    .when(!compact, |d| d.child(strong(edit.label(), 13., TEXT)))
                    .child(div().flex_1().min_w(px(0.)).child(self.field.clone()))
                    .child(primary(button(
                        "save",
                        if edit == Edit::Add {
                            "Add to library"
                        } else {
                            "Save"
                        },
                        Command::Save,
                        cx,
                    )))
                    .child(button("cancel", "Cancel", Command::Cancel, cx)),
            )
            .child(label(hint, 12., MUTED).truncate())
    }
    fn list_row(&self, e: &Entry, compact: bool, cx: &Context<Self>) -> Stateful<Div> {
        let (shape, tint, bg) = type_attrs(e.kind);
        let active = self.model.selected == Some(e.id);
        let time = if e.duration_ms == 0 {
            clock(e.position_ms)
        } else {
            format!("{} / {}", clock(e.position_ms), clock(e.duration_ms))
        };
        let subtext = format!(
            "{}{}{}",
            kind_name(e.kind),
            numbers(e.year, e.season, e.episode, e.episode_end),
            if e.playing {
                "   ·   Playing"
            } else if e.watching {
                "   ·   Watching"
            } else {
                ""
            }
        );
        control(
            ("item", e.id as u64),
            title_with_numbers(e),
            Command::Pick(e.id),
            cx,
        )
        .flex_none()
        .w_full()
        .h(px(if compact { 60. } else { 67. }))
        .px(px(12.))
        .gap(px(12.))
        .border_color(rgb(if active { 0x357466 } else { BORDER }))
        .bg(rgb(if active { 0x142b2b } else { PANEL }))
        .child(
            row()
                .flex_none()
                .w(px(35.))
                .h(px(42.))
                .rounded_md()
                .justify_center()
                .bg(gradient(bg, DIM))
                .child(icon(shape, 21., tint)),
        )
        .child(
            column()
                .flex_1()
                .gap(px(2.))
                .child(
                    row()
                        .child(strong(e.title.clone(), 14., TEXT).min_w(px(0.)).truncate())
                        .when(e.favorite, |d| d.child(icon(STAR, 14., WARM))),
                )
                .child(label(subtext, 12., if e.playing { MINT } else { MUTED }).truncate()),
        )
        .when(!compact, |d| {
            d.child(
                column()
                    .w(px(114.))
                    .gap(px(5.))
                    .child(label(time, 11., MUTED))
                    .child(bar(e.coverage_percent() / 100., tint)),
            )
        })
        .child(
            row()
                .size(px(24.))
                .justify_center()
                .flex_none()
                .rounded_full()
                .bg(rgb(if e.watched { SELECT } else { DIM }))
                .child(icon(
                    if e.watched {
                        CHECK
                    } else if e.playing {
                        PLAY
                    } else {
                        CLOCK
                    },
                    14.,
                    if e.watched || e.playing { MINT } else { MUTED },
                )),
        )
    }
    fn inspector(&self, e: &Entry, compact: bool, cx: &Context<Self>) -> Stateful<Div> {
        let (shape, tint, bg) = type_attrs(e.kind);
        let percent = e.coverage_percent();
        let threshold = self.model.data.threshold;
        let remaining = match remaining_ms(e, threshold) {
            Some(_) if e.watched => "Marked watched".into(),
            Some(0) => "Global coverage goal reached".into(),
            Some(ms) => format!(
                "{} more to reach {}%",
                clock(ms.div_ceil(1000) * 1000),
                threshold
            ),
            None => format!("Waiting for runtime  ·  Goal {threshold}%"),
        };
        let time = if e.duration_ms == 0 {
            clock(e.position_ms)
        } else {
            format!("{} / {}", clock(e.position_ms), clock(e.duration_ms))
        };
        column().id("inspector").w(px(if compact{251.}else{303.})).flex_none().h_full().overflow_y_scroll()
            .bg(rgb(PANEL)).border_1().border_color(rgb(BORDER)).rounded_lg()
            .child(column().flex_none().p(px(17.)).gap(px(10.)).bg(gradient(bg,PANEL))
                .child(row().child(icon(shape,23.,tint)).child(strong(kind_name(e.kind),12.,tint)).child(space())
                    .child(control("favorite",if e.favorite{"Remove favorite"}else{"Add favorite"},Command::Star(e.id,!e.favorite),cx)
                        .size(px(31.)).justify_center().child(icon(STAR,17.,if e.favorite{WARM}else{MUTED}))))
                .child(strong(e.title.clone(),21.,TEXT))
                .when(e.year.is_some()||e.episode.is_some(),|d|d.child(strong(numbers(e.year,e.season,e.episode,e.episode_end).trim().to_string(),13.,tint)))
                .child(row().child(strong(if e.watched{"Watched"}else{"Not watched"},12.,if e.watched{MINT}else{MUTED}))
                    .when(e.playing,|d|d.child(strong("Playing",12.,MINT))).when(e.watching,|d|d.child(strong("Watching",12.,BLUE)))))
            .child(column().p(px(16.)).flex_none().gap(px(11.))
                .child(meta("PLAYBACK POSITION"))
                .child(row().child(strong(time,15.,TEXT)).child(space()).child(control("bookmark","Edit bookmark",Command::Show(Edit::Position(e.id)),cx).p(px(7.)).child(icon(EDIT,15.,BLUE))))
                .child(row().mt(px(6.)).child(meta("ACTUALLY VIEWED")).child(space()).child(strong(if e.duration_ms==0 {clock(e.viewed_ms)}else{format!("{percent:.1}%")},13.,MINT)))
                .child(bar(percent/100.,MINT))
                .child(label(remaining,12.,MUTED))
                .child(primary(button("watched",if e.watched{"Mark unwatched"}else{"Mark watched"},Command::Watched(e.id,!e.watched),cx)).mt(px(7.)))
                .child(button("correct","Correct identification",Command::Show(Edit::Rename(e.id)),cx))
                .child(label("Bookmarks and watched status are independent of actual viewing coverage.",12.,MUTED).mt(px(5.))))
    }
    fn empty(&self, cx: &Context<Self>) -> Div {
        let first = self.model.data.titles.is_empty();
        column()
            .flex_1()
            .justify_center()
            .items_center()
            .gap(px(13.))
            .rounded_lg()
            .bg(gradient(0x13272c, 0x111a27))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                row()
                    .size(px(75.))
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(SELECT))
                    .child(icon(if first { SHELF } else { SEARCH_ICON }, 36., MINT)),
            )
            .child(strong(
                if first {
                    "Start your library"
                } else {
                    "No matching titles"
                },
                24.,
                TEXT,
            ))
            .child(label(
                if first {
                    "Add a title or filename to keep your place across sessions."
                } else {
                    "Try a different search or show the entire library."
                },
                14.,
                MUTED,
            ))
            .when(!first, |d| {
                d.child(button("reset", "Show all titles", Command::Clear, cx))
            })
            .when(first && self.edit.is_none(), |d| {
                d.child(primary(button(
                    "first",
                    "Add a title",
                    Command::Show(Edit::Add),
                    cx,
                )))
            })
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let compact = width < px(960.);
        let wide = width >= px(1030.);
        let status = if self.model.data.paused {
            "Tracking paused"
        } else if self.live {
            "Watching local changes"
        } else {
            "Manual refresh"
        };
        row()
            .id("MiruSync")
            .role(Role::Application)
            .aria_label("MiruSync")
            .size_full()
            .gap_0()
            .track_focus(&self.focus)
            .bg(rgb(INK))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .line_height(px(20.))
            .on_action(cx.listener(|this, _: &NewTitle, w, cx| this.begin(Edit::Add, w, cx)))
            .on_action(cx.listener(|this, _: &Search, w, cx| {
                this.search.update(cx, |s, cx| s.focus_and_select(w, cx))
            }))
            .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(true, cx)))
            .on_action(cx.listener(|_, _: &NextFocus, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &PrevFocus, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.quit()))
            .on_key_down(cx.listener(Self::key))
            .child(self.sidebar(wide, cx))
            .child(
                column()
                    .h_full()
                    .flex_1()
                    .px(px(if compact { 12. } else { 22. }))
                    .child(self.header(compact, cx))
                    .when_some(self.edit, |d, edit| d.child(self.editor(edit, compact, cx)))
                    .when_some(self.error.as_ref(), |d, err| {
                        d.child(label(err.clone(), 13., ERROR).mb(px(10.)))
                    })
                    .when(self.model.visible.is_empty(), |d| d.child(self.empty(cx)))
                    .when(!self.model.visible.is_empty(), |d| {
                        d.child(
                            row()
                                .flex_1()
                                .min_h(px(0.))
                                .gap(px(14.))
                                .child(
                                    column()
                                        .h_full()
                                        .flex_1()
                                        .gap(px(10.))
                                        .child(
                                            row()
                                                .flex_none()
                                                .child(meta("TITLES"))
                                                .child(space())
                                                .child(
                                                    control(
                                                        "sort",
                                                        "Change sort order",
                                                        Command::Sort,
                                                        cx,
                                                    )
                                                    .h(px(30.))
                                                    .px(px(9.))
                                                    .child(icon(SORT, 15., MUTED))
                                                    .child(self.model.sort.label()),
                                                ),
                                        )
                                        .child(
                                            column()
                                                .id("library-list")
                                                .min_h(px(0.))
                                                .flex_1()
                                                .overflow_y_scroll()
                                                .gap(px(7.))
                                                .children(self.model.visible.iter().map(|&i| {
                                                    self.list_row(
                                                        &self.model.data.titles[i],
                                                        compact,
                                                        cx,
                                                    )
                                                })),
                                        ),
                                )
                                .when_some(self.model.selected(), |s, e| {
                                    s.child(self.inspector(e, compact, cx))
                                }),
                        )
                    })
                    .child(
                        row()
                            .h(px(40.))
                            .flex_none()
                            .child(div().size(px(7.)).rounded_full().bg(rgb(
                                if self.model.data.paused {
                                    WARM
                                } else if self.live {
                                    MINT
                                } else {
                                    MUTED
                                },
                            )))
                            .child(label(status, 12., MUTED))
                            .when_some(self.notice.as_ref(), |d, s| {
                                d.child(label(s.clone(), 12., MINT))
                            })
                            .child(space())
                            .when(!compact, |d| {
                                d.child(label(
                                    "Ctrl+N  Add     Ctrl+F  Search     Ctrl+R  Refresh",
                                    11.,
                                    MUTED,
                                ))
                            }),
                    ),
            )
    }
}
