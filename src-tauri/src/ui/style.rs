use super::Workspace;
use gpui::{prelude::*, *};

pub const MONO: &str = "Consolas";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Theme {
    #[default]
    Light,
    Dark,
    System,
}

impl Theme {
    pub fn palette(self, appearance: WindowAppearance) -> &'static Palette {
        let dark = match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        if dark {
            &DARK
        } else {
            &LIGHT
        }
    }
}

pub(super) struct Palette {
    pub base: u32,
    pub surface: u32,
    pub panel: u32,
    pub stripe: u32,
    pub edge: u32,
    pub hover: u32,
    pub selected: u32,
    pub text: u32,
    pub sub: u32,
    pub muted: u32,
    pub accent: u32,
    pub primary_text: u32,
    pub primary_hover: u32,
    pub gain: u32,
    pub loss: u32,
    pub warning: u32,
    pub warning_bg: u32,
    pub error_bg: u32,
    pub violet: u32,
    pub thumb: u32,
    pub plot: u32,
}

static LIGHT: Palette = Palette {
    base: 0xeff4f9,
    surface: 0xffffff,
    panel: 0xf8fafc,
    stripe: 0xf5f8fb,
    edge: 0xd9e1e9,
    hover: 0xe8eff7,
    selected: 0xdcecfb,
    text: 0x18202c,
    sub: 0x3d4c60,
    muted: 0x5b6a80,
    accent: 0x0067c0,
    primary_text: 0xffffff,
    primary_hover: 0x005ba9,
    gain: 0x08764b,
    loss: 0xbc334b,
    warning: 0x935300,
    warning_bg: 0xfff3dc,
    error_bg: 0xffebef,
    violet: 0x7346b9,
    thumb: 0xabb9c8,
    plot: 0xf3f7fc,
};

static DARK: Palette = Palette {
    base: 0x1c2029,
    surface: 0x171b23,
    panel: 0x232935,
    stripe: 0x1e242e,
    edge: 0x384151,
    hover: 0x323c4b,
    selected: 0x273e57,
    text: 0xe9eef7,
    sub: 0xc0cada,
    muted: 0x9daec2,
    accent: 0x80beff,
    primary_text: 0x102135,
    primary_hover: 0x9ed0ff,
    gain: 0x68d2a5,
    loss: 0xff909f,
    warning: 0xf1bb73,
    warning_bg: 0x383029,
    error_bg: 0x3d2c33,
    violet: 0xc7a7ff,
    thumb: 0x66758b,
    plot: 0x252d3c,
};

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
        .rounded(px(5.))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .whitespace_nowrap()
        .child(text)
}

impl Palette {
    pub fn delta(&self, n: i128) -> u32 {
        match n.cmp(&0) {
            std::cmp::Ordering::Greater => self.gain,
            std::cmp::Ordering::Less => self.loss,
            _ => self.sub,
        }
    }
    pub fn button(
        &'static self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
    ) -> Stateful<Div> {
        button_base(id, text)
            .text_color(rgb(self.sub))
            .hover(move |s| s.bg(rgb(self.hover)).text_color(rgb(self.text)))
            .active(move |s| s.bg(rgb(self.edge)))
            .focus_visible(move |s| s.border_color(rgb(self.accent)))
    }
    pub fn toggle(
        &'static self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        on: bool,
    ) -> Stateful<Div> {
        self.button(id, text).when(on, |d| {
            d.bg(rgb(self.selected))
                .text_color(rgb(self.accent))
                .font_weight(FontWeight::SEMIBOLD)
        })
    }
    pub fn primary(
        &'static self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
    ) -> Stateful<Div> {
        button_base(id, text)
            .bg(rgb(self.accent))
            .text_color(rgb(self.primary_text))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(move |s| s.bg(rgb(self.primary_hover)))
            .focus_visible(move |s| s.border_color(rgb(self.text)))
    }
    pub fn tip(
        &'static self,
        text: impl Into<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let text = text.into();
        move |_, cx| cx.new(|_| Tip(self, text.clone())).into()
    }
}
struct Tip(&'static Palette, SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let palette = self.0;
        div()
            .max_w(px(550.))
            .rounded(px(5.))
            .px_2()
            .py_1()
            .shadow_md()
            .bg(rgb(palette.surface))
            .text_size(px(13.))
            .text_color(rgb(palette.text))
            .font_family("Microsoft YaHei UI")
            .border_1()
            .border_color(rgb(palette.edge))
            .child(self.1.clone())
    }
}
pub fn logo(unit: f32) -> Div {
    let pair = |a, b| {
        row()
            .gap(px(unit / 4.))
            .children([a, b].map(|c| div().size(px(unit)).rounded(px(unit / 6.)).bg(rgb(c))))
    };
    col()
        .gap(px(unit / 4.))
        .child(pair(0x1684d7, 0xf0a846))
        .child(pair(0x28ac82, 0x8275df))
}

impl Workspace {
    pub(super) fn update_theme(
        &mut self,
        theme: Theme,
        appearance: WindowAppearance,
        cx: &mut Context<Self>,
    ) {
        self.theme = theme;
        self.palette = theme.palette(appearance);
        cx.notify();
    }
    pub(super) fn titlebar(&self, w: &Window, cx: &Context<Self>) -> Div {
        let palette = self.palette;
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
        let themes = row()
            .mr_3()
            .rounded(px(6.))
            .p(px(2.))
            .bg(rgb(palette.panel))
            .border_1()
            .border_color(rgb(palette.edge))
            .children(
                [
                    (Theme::Light, "浅色"),
                    (Theme::Dark, "深色"),
                    (Theme::System, "跟随系统"),
                ]
                .map(|(mode, title)| {
                    palette
                        .toggle(title, title, self.theme == mode)
                        .h(px(23.))
                        .w(px(if mode == Theme::System { 72. } else { 48. }))
                        .px_1()
                        .text_size(px(12.))
                        .aria_label(format!("主题 · {title}"))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.update_theme(mode, w.appearance(), cx)
                        }))
                }),
            );
        row()
            .bg(rgb(palette.base))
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
                        label("WizTree Diff", palette.text)
                            .font_family("Segoe UI")
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(themes)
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
                        if area == WindowControlArea::Close {
                            s.bg(rgb(0xc42b36)).text_color(rgb(0xffffff))
                        } else {
                            s.bg(rgb(palette.hover))
                        }
                    })
                    .child(glyph)
                    .on_click(move |_, w, _| match area {
                        WindowControlArea::Close => w.remove_window(),
                        WindowControlArea::Min => w.minimize_window(),
                        _ => w.zoom_window(),
                    })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{Theme, WindowAppearance::*};
    #[test]
    fn only_system_mode_tracks_windows() {
        for appearance in [Light, VibrantLight, Dark, VibrantDark] {
            let dark = Theme::Dark.palette(appearance);
            let light = Theme::Light.palette(appearance);
            assert!(luminance(light.surface) > luminance(dark.surface));
            let expected = if matches!(appearance, Dark | VibrantDark) {
                dark
            } else {
                light
            };
            assert_eq!(Theme::System.palette(appearance).surface, expected.surface);
        }
    }

    fn luminance(rgb: u32) -> f64 {
        let channel = |x: u8| {
            let x = f64::from(x) / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        let [_, r, g, b] = rgb.to_be_bytes();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    }
    #[test]
    fn body_text_and_actions_are_legible_in_both_themes() {
        for palette in [Theme::Light.palette(Dark), Theme::Dark.palette(Light)] {
            for (ink, background) in [
                (palette.text, palette.base),
                (palette.muted, palette.panel),
                (palette.primary_text, palette.accent),
                (palette.accent, palette.selected),
                (palette.loss, palette.panel),
                (palette.gain, palette.panel),
                (palette.warning, palette.warning_bg),
                (palette.loss, palette.error_bg),
            ] {
                let (a, b) = (luminance(ink), luminance(background));
                let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(contrast >= 4.5, "{ink:06x} on {background:06x}: {contrast}");
            }
        }
    }
}
