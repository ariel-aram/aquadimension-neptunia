//! Colours, type and the few building blocks every page uses.
use crate::theme::t;
use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, IntoElement, ParentElement, PathBuilder, SharedString, Stateful, Styled, Window, WindowControlArea, canvas, div, point, prelude::*, px, rgb, rgba,
};

pub const CORAL: u32 = 0xb92f4b;

pub fn shell() -> Div {
    div().size_full().flex().bg(rgb(t().paper)).text_color(rgb(t().ink)).font_family("Bahnschrift").text_size(px(15.)).line_height(px(21.))
}

pub fn title(s: impl Into<SharedString>) -> Div {
    div().text_size(px(31.)).line_height(px(36.)).font_weight(FontWeight::SEMIBOLD).child(s.into())
}
pub fn heading(s: impl Into<SharedString>) -> Div {
    div().pt_6().pb_2().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(s.into())
}
pub fn body(s: impl Into<SharedString>) -> Div {
    div().max_w(px(540.)).text_color(rgb(t().muted)).child(s.into())
}
pub fn small(s: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(rgb(t().muted)).child(s.into())
}
pub fn panel() -> Div {
    div().flex().flex_col().gap_4().p_5().bg(rgb(t().tint)).rounded(px(4.))
}

type Click = dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static;

pub fn pressable(id: impl Into<ElementId>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let f: Box<Click> = Box::new(f);
    div().id(id).tab_index(0).cursor_pointer().border_2().border_color(rgba(0)).focus_visible(|s| s.border_color(rgb(t().shallow))).on_click(f)
}

/// The one thing to do on a page. The cut corner is the one in the logo's N.
pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    pressable(id, f)
        .group("main")
        .relative()
        .child(cut(t().act).group_hover("main", |s| s.opacity(0.)))
        .child(cut(t().act_over).opacity(0.).group_hover("main", |s| s.opacity(1.)))
        .child(div().relative().px_8().py(px(11.)).text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(label.into()))
}
fn cut(color: u32) -> Div {
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let c = px(14.);
                let mut p = PathBuilder::fill();
                p.move_to(point(b.left() + c, b.top()));
                p.line_to(b.top_right());
                p.line_to(point(b.right(), b.bottom() - c));
                p.line_to(point(b.right() - c, b.bottom()));
                p.line_to(b.bottom_left());
                p.line_to(point(b.left(), b.top() + c));
                p.close();
                if let Ok(p) = p.build() {
                    window.paint_path(p, rgb(color));
                }
            },
        )
        .size_full(),
    )
}

pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    pressable(id, f).flex_none().px_4().py(px(8.)).border_1().border_color(rgb(t().edge)).rounded(px(3.)).hover(|s| s.bg(rgb(t().tint))).child(label.into())
}
pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    pressable(id, f).px_4().py(px(8.)).rounded(px(3.)).bg(rgb(CORAL)).text_color(rgb(0xffffff)).hover(|s| s.bg(rgb(0x98203a))).child(label.into())
}
pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    pressable(id, f).flex_none().text_color(rgb(t().act)).hover(|s| s.text_color(rgb(t().act_over)).underline()).child(label.into())
}

pub fn nav(id: &'static str, label: &'static str, on: bool, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    pressable(id, f)
        .pt_4()
        .pb_1()
        .text_size(px(17.))
        .text_color(rgb(if on { t().ink } else { t().muted }))
        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
        .hover(|s| s.text_color(rgb(t().ink)))
        .child(label)
        .child(div().mt_1().h(px(3.)).when(on, |d| d.bg(rgb(t().shallow))))
}

pub fn fact(name: &'static str, text: impl Into<SharedString>, bad: bool) -> Div {
    div()
        .flex()
        .gap_4()
        .py_3()
        .border_t_1()
        .border_color(rgb(t().line))
        .child(div().w(px(120.)).flex_none().text_color(rgb(t().muted)).child(name))
        .child(div().flex_1().min_w_0().when(bad, |d| d.text_color(rgb(CORAL))).child(text.into()))
}

pub fn setting(name: impl Into<SharedString>, about: impl Into<SharedString>, control: impl IntoElement) -> Div {
    div().flex().items_center().justify_between().gap_6().py_3().border_t_1().border_color(rgb(t().line)).child(div().flex_1().min_w_0().child(name.into()).child(small(about))).child(control)
}

pub fn segments() -> Div {
    div().flex().flex_none().p(px(2.)).bg(rgb(t().tint)).rounded(px(5.))
}
pub fn segment(id: SharedString, label: &'static str, on: bool, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    pressable(id, f)
        .px(px(10.))
        .py(px(3.))
        .rounded(px(4.))
        .text_size(px(14.))
        .when(on, |d| d.bg(rgb(t().deep)).text_color(rgb(0xffffff)))
        .when(!on, |d| d.hover(|s| s.bg(rgb(t().tint_over))))
        .child(label)
}

pub fn preset(i: usize, name: &'static str, about: &'static str, on: bool, tip: bool, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    pressable(("preset", i), f)
        .flex_1()
        .min_w_0()
        .p_4()
        .rounded(px(4.))
        .when(on, |d| d.bg(rgb(t().deep)).text_color(rgb(0xffffff)))
        .when(!on, |d| d.bg(rgb(t().tint)).hover(|s| s.bg(rgb(t().tint_over))))
        .child(div().text_size(px(19.)).font_weight(FontWeight::SEMIBOLD).child(name))
        .child(div().mt_1().text_size(px(13.)).line_height(px(18.)).child(about))
        .when(tip, |d| d.child(div().mt_2().text_size(px(13.)).text_color(rgb(if on { t().lit.1 } else { t().act })).child("Suggested")))
}

pub fn notice(text: String, bad: bool) -> Div {
    div().flex_none().px_10().py_3().bg(rgb(if bad { 0xfbe9ed } else { t().tint })).text_color(rgb(if bad { CORAL } else { t().ink })).child(text)
}

/// Minimize and close, plus the strip between them and the tabs that moves the window.
pub fn window_buttons() -> impl IntoElement {
    let button = |id: &'static str, area, hover: u32| div().id(id).w(px(46.)).h(px(36.)).flex().items_center().justify_center().window_control_area(area).hover(move |s| s.bg(rgb(hover)));
    let line = |vertical_cross: bool| {
        canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let mut p = PathBuilder::stroke(px(1.2));
                if vertical_cross {
                    p.move_to(b.origin);
                    p.line_to(b.bottom_right());
                    p.move_to(b.top_right());
                    p.line_to(b.bottom_left());
                } else {
                    p.move_to(point(b.left(), b.center().y));
                    p.line_to(point(b.right(), b.center().y));
                }
                if let Ok(p) = p.build() {
                    window.paint_path(p, rgb(t().ink));
                }
            },
        )
        .size(px(11.))
    };
    div()
        .flex_1()
        .h(px(56.))
        .flex()
        .items_start()
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
        .child(button("min", WindowControlArea::Min, t().tint).child(line(false)))
        .child(button("close", WindowControlArea::Close, 0xf3b9c4).child(line(true)))
}
