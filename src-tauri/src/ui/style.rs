use gpui::{prelude::*, *};

pub const BACK: u32 = 0x161820;
pub const BASE: u32 = 0x1c1f2a;
pub const PANEL: u32 = 0x232735;
pub const HOVER: u32 = 0x303749;
pub const EDGE: u32 = 0x353948;
pub const TEXT: u32 = 0xe1e5ef;
pub const SUB: u32 = 0xabb4c8;
pub const MUTED: u32 = 0x909bb4;
pub const GOLD: u32 = 0xf1bb73;
pub const GAIN: u32 = 0x68d2a5;
pub const LOSS: u32 = 0xf28794;
pub const BLUE: u32 = 0x90b6ff;
pub const MONO: &str = "Consolas";

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div().text_color(rgb(color)).child(text.into())
}
pub fn number(text: impl Into<SharedString>, color: u32) -> Div {
    label(text, color).font_family(MONO).whitespace_nowrap()
}
fn button_base(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    row()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .focusable()
        .tab_stop(true)
        .flex_none()
        .justify_center()
        .px(px(11.))
        .h(px(30.))
        .rounded(px(4.))
        .border_1()
        .border_color(transparent_black())
        .text_color(rgb(SUB))
        .cursor_pointer()
        .whitespace_nowrap()
        .child(text)
}
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .hover(|s| s.bg(rgb(HOVER)).text_color(rgb(TEXT)))
        .active(|s| s.bg(rgb(EDGE)))
        .focus_visible(|s| s.border_color(rgb(GOLD)))
}
pub fn toggle(id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    button(id, text).when(on, |d| d.bg(rgb(0x383f52)).text_color(rgb(TEXT)))
}
pub fn primary(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(rgb(GOLD))
        .text_color(rgb(BACK))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|s| s.bg(rgb(0xffcf90)).text_color(rgb(BACK)))
        .focus_visible(|s| s.border_color(rgb(TEXT)))
}
struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(550.))
            .rounded(px(4.))
            .px_2()
            .py_1()
            .shadow_md()
            .bg(rgb(BACK))
            .text_size(px(13.))
            .text_color(rgb(TEXT))
            .font_family("Microsoft YaHei UI")
            .border_1()
            .border_color(rgb(EDGE))
            .child(self.0.clone())
    }
}
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}
pub fn logo(unit: f32) -> Div {
    let pair = |a, b| {
        row()
            .gap(px(unit / 4.))
            .children([a, b].map(|c| div().size(px(unit)).rounded(px(unit / 6.)).bg(rgb(c))))
    };
    col()
        .gap(px(unit / 4.))
        .child(pair(BLUE, GOLD))
        .child(pair(GAIN, 0x8275bf))
}
pub fn titlebar(w: &Window) -> Div {
    let controls = [
        ("最小化", "\u{e921}", WindowControlArea::Min),
        (
            if w.is_maximized() {
                "还原"
            } else {
                "最大化"
            },
            if w.is_maximized() {
                "\u{e923}"
            } else {
                "\u{e922}"
            },
            WindowControlArea::Max,
        ),
        ("关闭", "\u{e8bb}", WindowControlArea::Close),
    ];
    row()
        .bg(rgb(BACK))
        .h(px(38.))
        .flex_none()
        .child(
            row()
                .window_control_area(WindowControlArea::Drag)
                .h_full()
                .flex_1()
                .pl_4()
                .gap_2()
                .child(logo(7.))
                .child(
                    label("WizTree Diff", TEXT)
                        .font_family("Segoe UI")
                        .font_weight(FontWeight::SEMIBOLD),
                ),
        )
        .children(controls.into_iter().map(|(name, glyph, area)| {
            row()
                .id(name)
                .role(Role::Button)
                .aria_label(name)
                .window_control_area(area)
                .h_full()
                .w(px(46.))
                .justify_center()
                .text_size(px(10.))
                .font_family("Segoe MDL2 Assets")
                .hover(move |s| {
                    s.bg(rgb(if area == WindowControlArea::Close {
                        0xc42b36
                    } else {
                        HOVER
                    }))
                })
                .child(glyph)
                .on_click(move |_, w, _| match area {
                    WindowControlArea::Close => w.remove_window(),
                    WindowControlArea::Min => w.minimize_window(),
                    _ => w.zoom_window(),
                })
        }))
}
