//! The music page: the symbol, the controls and the track list.
use crate::mark::{SHAPE, mark};
use crate::theme::t;
use crate::ui::*;
use crate::{AppView, Note, Page};
use aquadimension_neptunia::music::{self, TRACKS};
use aquadimension_neptunia::system;
use gpui::{
    App, Bounds, ClickEvent, Context, Div, FontWeight, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, PathBuilder, Pixels, SharedString, Stateful, Window, canvas, div, point,
    prelude::*, px, relative, rgb, rgba,
};
use std::cell::Cell;
use std::rc::Rc;

fn clock(s: f32) -> String {
    format!("{}:{:02}", s as u32 / 60, s as u32 % 60)
}

#[derive(Clone, Copy)]
enum Icon {
    Play,
    Pause,
    Back,
    Next,
}

fn icon(kind: Icon, size: f32, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let mut shape = |pts: &[(f32, f32)]| {
                let mut p = PathBuilder::fill();
                for (i, (x, y)) in pts.iter().enumerate() {
                    let q = point(b.left() + b.size.width * *x, b.top() + b.size.height * *y);
                    if i == 0 { p.move_to(q) } else { p.line_to(q) }
                }
                p.close();
                if let Ok(p) = p.build() {
                    window.paint_path(p, rgb(color));
                }
            };
            match kind {
                Icon::Play => shape(&[(0.2, 0.05), (0.95, 0.5), (0.2, 0.95)]),
                Icon::Pause => {
                    shape(&[(0.14, 0.08), (0.4, 0.08), (0.4, 0.92), (0.14, 0.92)]);
                    shape(&[(0.6, 0.08), (0.86, 0.08), (0.86, 0.92), (0.6, 0.92)]);
                }
                Icon::Back => {
                    shape(&[(0.08, 0.1), (0.22, 0.1), (0.22, 0.9), (0.08, 0.9)]);
                    shape(&[(0.92, 0.1), (0.92, 0.9), (0.28, 0.5)]);
                }
                Icon::Next => {
                    shape(&[(0.92, 0.1), (0.78, 0.1), (0.78, 0.9), (0.92, 0.9)]);
                    shape(&[(0.08, 0.1), (0.08, 0.9), (0.72, 0.5)]);
                }
            }
        },
    )
    .size(px(size))
}

fn round(id: &'static str, kind: Icon, big: bool, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let th = t();
    let size = if big { 52. } else { 38. };
    pressable(id, f)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .when(big, |d| d.bg(rgb(th.lit.1)).hover(|s| s.bg(rgb(th.lit.0))))
        .when(!big, |d| d.hover(|s| s.bg(rgb(th.fold))))
        .child(icon(kind, if big { 20. } else { 15. }, if big { th.night } else { 0xffffff }))
}

/// A line to press or drag along. Left and right move it by a step.
fn slider(id: &'static str, at: f32, step: f32, drag: bool, set: impl Fn(f32, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let th = t();
    let at = at.clamp(0., 1.);
    let place: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let set = Rc::new(set);
    let share = |b: Bounds<Pixels>, x: Pixels| ((x - b.left()) / b.size.width.max(px(1.))).clamp(0., 1.);
    let (p1, p2, p3) = (place.clone(), place.clone(), place);
    let (s1, s2, s3) = (set.clone(), set.clone(), set);
    div()
        .id(id)
        .tab_index(0)
        .relative()
        .w_full()
        .h(px(20.))
        .flex()
        .items_center()
        .cursor_pointer()
        .border_1()
        .border_color(rgba(0))
        .focus_visible(|s| s.border_color(rgb(th.lit.1)))
        .child(canvas(move |b, _, _| p1.set(b), |_, _, _, _| {}).absolute().size_full())
        .child(div().w_full().h(px(4.)).rounded_full().bg(rgb(th.fold)).child(div().h_full().rounded_full().w(relative(at)).bg(rgb(th.lit.1))))
        .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, w, cx| s1(share(p2.get(), e.position.x), w, cx))
        .when(drag, |d| {
            d.on_mouse_move(move |e: &MouseMoveEvent, w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    s2(share(p3.get(), e.position.x), w, cx)
                }
            })
        })
        .on_key_down(move |e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
            "left" => s3((at - step).max(0.), w, cx),
            "right" => s3((at + step).min(1.), w, cx),
            _ => {}
        })
}

impl AppView {
    fn play_track(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(root) = self.game.as_ref().map(|g| g.root.clone()) else { return };
        if self.busy.is_some() || self.updating {
            // an install or repair writes the files the music is read from
            self.note = Some(Note::Bad("Music can play again when the current work is finished.".into()));
            return cx.notify();
        }
        self.note = None;
        self.music = None;
        match music::Player::start(&root, i, self.choices.volume, self.choices.repeat) {
            Ok(p) => self.music = Some(p),
            Err(e) => self.note = Some(Note::Bad(format!("The track could not be played: {e}"))),
        }
        cx.notify();
    }

    /// The track before or after the current one, around the end.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.tracks.is_empty() {
            self.music = None; // the mod's files went away while a track played
            return;
        }
        // before the first play the deck shows the first track, so step from there
        let current = self.music.as_ref().map(|m| m.track);
        let at = self.tracks.iter().position(|i| Some(*i) == current).unwrap_or(0) as isize;
        let was_paused = self.music.as_ref().is_some_and(|m| m.paused());
        let to = self.tracks[(at + by).rem_euclid(self.tracks.len() as isize) as usize];
        self.play_track(to, cx);
        if let Some(m) = self.music.as_ref().filter(|_| was_paused) {
            m.pause(true);
        }
    }

    pub fn tick_music(&mut self, cx: &mut Context<Self>) {
        let now = self.music.as_ref().map_or([0.; music::BANDS], |m| m.levels());
        for (l, n) in self.levels.iter_mut().zip(now) {
            // up at once, down slowly
            *l = if n > *l { *l + (n - *l) * 0.7 } else { (*l - 0.05).max(n) };
        }
        if self.music.as_ref().is_some_and(|m| m.ended()) {
            self.step(1, cx);
        }
    }

    pub fn music_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap_5().child(title("Music of the mod"));
        let installed = self.game.as_ref().is_some_and(|g| g.installed.is_some());
        if self.tracks.is_empty() && installed {
            return page.child(body("The mod is installed, but its music could not be read. The Check page can look at the installed files.")).child(div().flex().child(secondary(
                "to-checks",
                "Go to the Check page",
                cx.listener(|me, _, _, cx| {
                    me.page = Page::Checks;
                    if me.checks.is_none() {
                        me.check_pc(cx);
                    }
                    cx.notify();
                }),
            )));
        }
        if self.tracks.is_empty() {
            return page.child(body("The music plays from the installed mod. Install it on the Play page, then come back.")).child(div().flex().child(secondary(
                "to-play",
                "Go to the Play page",
                cx.listener(|me, _, _, cx| {
                    me.page = Page::Play;
                    cx.notify();
                }),
            )));
        }
        let th = t();
        let now = self.music.as_ref();
        let shown = now.map_or(self.tracks[0], |m| m.track);
        let track = &TRACKS[shown];
        let on = now.is_some_and(|m| !m.paused());
        let (at, all) = now.map_or((0., track.seconds()), |m| (m.seconds(), m.length()));
        let toggle = cx.listener(move |me: &mut Self, _: &ClickEvent, _, cx| {
            match &me.music {
                Some(m) => m.pause(!m.paused()),
                None => me.play_track(shown, cx),
            }
            cx.notify();
        });
        let view = cx.entity().downgrade();
        let seek = move |x: f32, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |me, cx| {
                if me.music.is_none() {
                    me.play_track(shown, cx);
                }
                if let Some(m) = &me.music {
                    m.seek(x);
                }
                cx.notify();
            });
        };
        let view = cx.entity().downgrade();
        let loud = move |x: f32, _: &mut Window, cx: &mut App| {
            let _ = view.update(cx, |me, cx| {
                me.choices.volume = (x * 100.).round() as u32;
                if let Some(m) = &me.music {
                    m.volume(me.choices.volume);
                }
                system::keep(me.choices);
                cx.notify();
            });
        };
        let repeat = self.choices.repeat;
        let faint = th.lit.1;
        let deck = div()
            .flex()
            .items_center()
            .gap_8()
            .p_8()
            .rounded(px(4.))
            .bg(rgb(th.night))
            .text_color(rgb(0xffffff))
            .child(div().flex_none().w(px(124. * SHAPE)).h(px(124.)).child(mark(self.levels)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(25.)).line_height(px(30.)).font_weight(FontWeight::SEMIBOLD).child(track.title))
                    .child(div().text_size(px(14.)).text_color(rgb(faint)).child(track.place))
                    .child(div().mt_4().child(slider("seek", at / all, 5. / all, false, seek)))
                    .child(div().flex().justify_between().text_size(px(13.)).text_color(rgb(faint)).child(clock(at)).child(clock(all)))
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(round("back", Icon::Back, false, cx.listener(|me, _, _, cx| me.step(-1, cx))))
                            .child(round("toggle", if on { Icon::Pause } else { Icon::Play }, true, toggle))
                            .child(round("next", Icon::Next, false, cx.listener(|me, _, _, cx| me.step(1, cx))))
                            .child(div().flex_1())
                            .child(div().text_size(px(13.)).text_color(rgb(faint)).child("Volume"))
                            .child(div().w(px(80.)).child(slider("volume", self.choices.volume as f32 / 100., 0.05, true, loud))),
                    ),
            );
        let order = segments().child(segment(SharedString::from("all"), "Play all", !repeat, cx.listener(|me, _, _, cx| me.set_repeat(false, cx)))).child(segment(
            SharedString::from("one"),
            "Repeat one",
            repeat,
            cx.listener(|me, _, _, cx| me.set_repeat(true, cx)),
        ));
        let mut list = div().flex().flex_col();
        for &i in &self.tracks {
            let (tr, this) = (&TRACKS[i], now.is_some_and(|m| m.track == i));
            list = list.child(
                pressable(
                    ("track", i),
                    cx.listener(move |me, _, _, cx| match me.music.as_ref().filter(|m| m.track == i) {
                        Some(m) => {
                            m.pause(!m.paused());
                            cx.notify();
                        }
                        None => me.play_track(i, cx),
                    }),
                )
                .flex()
                .items_center()
                .gap_4()
                .px_3()
                .py_2()
                .rounded(px(4.))
                .hover(|s| s.bg(rgb(th.tint)))
                .when(this, |d| d.bg(rgb(th.tint)).font_weight(FontWeight::SEMIBOLD))
                .child(icon(if this && on { Icon::Pause } else { Icon::Play }, 11., if this { th.act } else { th.edge }))
                .child(div().w(px(200.)).child(tr.title))
                .child(div().flex_1().child(small(tr.place)))
                .child(small(clock(tr.seconds()))),
            );
        }
        let missing = TRACKS.len() - self.tracks.len();
        let gone = (missing > 0).then(|| small(format!("Tracks not listed: {missing}. The installed version does not have them, or they could not be read.")));
        page.child(deck).child(div().flex().child(order)).child(list).children(gone)
    }

    fn set_repeat(&mut self, on: bool, cx: &mut Context<Self>) {
        self.choices.repeat = on;
        if let Some(m) = &self.music {
            m.repeat(on);
        }
        system::keep(self.choices);
        cx.notify();
    }
}
