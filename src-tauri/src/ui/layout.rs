use super::*;

#[derive(Default)]
pub(super) struct Panels {
    tree_ratio: Option<f32>,
    side_ratio: Option<f32>,
    drag: Option<(bool, f32, Option<f32>)>,
}
impl Panels {
    fn ratio(&mut self, side: bool) -> &mut Option<f32> {
        if side {
            &mut self.side_ratio
        } else {
            &mut self.tree_ratio
        }
    }
    fn widths(&self, width: f32, tree: bool, map: bool, side: bool) -> (f32, f32) {
        let reserve = if map || !tree { 320. } else { 0. } + if tree { 306. } else { 0. };
        let right = if side {
            self.side_ratio
                .map_or(320., |r| r * width)
                .clamp(260., (width - reserve - 6.).max(260.))
        } else {
            0.
        };
        let left = if tree && map {
            self.tree_ratio
                .map_or(364., |r| r * width)
                .clamp(300., (width - right - 332.).max(300.))
        } else {
            0.
        };
        (left, right)
    }
}

impl Workspace {
    pub(super) fn set_map(&mut self, on: bool, cx: &mut Context<Self>) {
        self.show_map = on;
        self.chart.clear_hover();
        self.refresh(cx);
    }
    fn panel(&mut self, n: usize, cx: &mut Context<Self>) {
        match n {
            0 => self.show_tree = !self.show_tree,
            1 => {
                self.set_map(!self.show_map, cx);
                return;
            }
            _ => self.show_side = !self.show_side,
        }
        self.chart.clear_hover();
        self.refresh(cx)
    }
    fn resize(&mut self, side: bool, width: f32, delta: f32, w: &Window, cx: &mut Context<Self>) {
        let total = f32::from(w.viewport_size().width);
        *self.panels.ratio(side) = Some((width + delta) / total);
        let (a, b) = self
            .panels
            .widths(total, self.show_tree, self.show_map, self.show_side);
        *self.panels.ratio(side) = Some(if side { b } else { a } / total);
        self.chart.clear_hover();
        cx.notify()
    }
    pub(super) fn dragging(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(drag) = &self.scroll_drag {
            if e.pressed_button == Some(MouseButton::Left) {
                drag.update(e.position);
                cx.notify()
            } else {
                self.scroll_drag = None
            }
            return;
        }
        if let Some((side, origin, old)) = self.panels.drag {
            if e.pressed_button != Some(MouseButton::Left) {
                self.panels.drag = None;
                return;
            }
            let total = f32::from(w.viewport_size().width);
            let size = old.map_or(if side { 320. } else { 364. }, |r| r * total);
            let delta = (f32::from(e.position.x) - origin) * if side { -1. } else { 1. };
            self.resize(side, size, delta, w, cx)
        }
    }
    fn split(&self, side: bool, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let palette = self.palette;
        div()
            .id(if side { "right-split" } else { "tree-split" })
            .w(px(6.))
            .h_full()
            .flex_none()
            .bg(rgb(palette.base))
            .role(Role::Splitter)
            .aria_label(if side {
                "调整检查栏宽度"
            } else {
                "调整目录树宽度"
            })
            .focusable()
            .tab_stop(true)
            .cursor_col_resize()
            .hover(move |s| s.bg(rgb(palette.edge)))
            .focus_visible(move |s| s.bg(rgb(palette.accent)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    if e.click_count == 2 {
                        *this.panels.ratio(side) = None;
                        this.panels.drag = None;
                        cx.notify()
                    } else {
                        this.panels.drag =
                            Some((side, f32::from(e.position.x), *this.panels.ratio(side)))
                    }
                }),
            )
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, w, cx| {
                let step = if e.keystroke.modifiers.shift {
                    50.
                } else {
                    10.
                };
                let delta = match e.keystroke.key.as_str() {
                    "left" => -step,
                    "right" => step,
                    "home" => -10000.,
                    "end" => 10000.,
                    _ => return,
                };
                this.resize(side, width, if side { -delta } else { delta }, w, cx);
                cx.stop_propagation()
            }))
    }
    pub(super) fn cancel_drag(&mut self) {
        self.scroll_drag = None;
        if let Some((side, _, r)) = self.panels.drag.take() {
            *self.panels.ratio(side) = r;
        }
    }
    pub(super) fn stop_drag(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.scroll_drag = None;
        self.panels.drag = None
    }
    fn depth(&mut self, d: u32, cx: &mut Context<Self>) {
        self.chart.depth = d;
        self.chart.input = d.to_string();
        self.refresh(cx)
    }
    fn apply_depth(&mut self, cx: &mut Context<Self>) {
        match self.chart.input.parse::<u32>() {
            Ok(d) => {
                self.notice = None;
                self.depth(d, cx)
            }
            Err(_) => {
                self.notice = Some("深度应为 0 至 4294967295 的整数。".into());
                cx.notify()
            }
        }
    }
    fn depth_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "enter" => {
                self.apply_depth(cx);
                self.focus.focus(w, cx)
            }
            "escape" => {
                self.chart.input = self.chart.depth.to_string();
                self.focus.focus(w, cx)
            }
            "backspace" => {
                self.chart.input.pop();
            }
            "delete" => self.chart.input.clear(),
            "a" if e.keystroke.modifiers.control => self.chart.input.clear(),
            "up" => self.depth(self.chart.depth.saturating_add(1), cx),
            "down" => self.depth(self.chart.depth.saturating_sub(1), cx),
            key if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
                if self.chart.input == "0" {
                    self.chart.input.clear()
                }
                if self.chart.input.len() < 10 {
                    self.chart.input.push_str(key)
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify()
    }
    fn toolbar(&self, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let group = || {
            row()
                .flex_none()
                .bg(rgb(palette.surface))
                .p(px(2.))
                .rounded(px(5.))
        };
        let modes = group().children(
            [
                (ChartMode::Before, "之前"),
                (ChartMode::After, "之后"),
                (ChartMode::Delta, "差异"),
            ]
            .map(|(m, t)| {
                palette
                    .toggle(t, t, self.mode == m)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mode = m;
                        this.refresh(cx)
                    }))
            }),
        );
        let metrics = group().children([(Metric::Size, "大小"), (Metric::Allocated, "分配")].map(
            |(m, t)| {
                palette.toggle(t, t, self.metric == m).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.metric = m;
                        this.refresh(cx)
                    },
                ))
            },
        ));
        let input = div()
            .id("depth")
            .role(Role::TextInput)
            .aria_label("最大目录深度")
            .focusable()
            .tab_stop(true)
            .min_w(px(40.))
            .px_1()
            .h(px(28.))
            .line_height(px(26.))
            .cursor_text()
            .text_center()
            .bg(rgb(palette.surface))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(palette.edge))
            .focus(move |s| s.border_color(rgb(palette.accent)))
            .tooltip(palette.tip("最大目录深度，0 表示无限制。输入数字后按 Enter 应用。"))
            .child(self.chart.input.clone())
            .on_key_down(cx.listener(Self::depth_key));
        let depth = row()
            .gap_1()
            .flex_none()
            .child(label("深度", palette.sub))
            .child(palette.button("less", "−").px_2().on_click(
                cx.listener(|this, _, _, cx| this.depth(this.chart.depth.saturating_sub(1), cx)),
            ))
            .child(input)
            .child(palette.button("more", "+").px_2().on_click(
                cx.listener(|this, _, _, cx| this.depth(this.chart.depth.saturating_add(1), cx)),
            ))
            .when(self.chart.input != self.chart.depth.to_string(), |d| {
                d.child(
                    palette
                        .button("apply", "应用")
                        .text_color(rgb(palette.accent))
                        .on_click(cx.listener(|this, _, _, cx| this.apply_depth(cx))),
                )
            });
        let panels = row().gap_1().children(
            [
                ("目录树", self.show_tree),
                ("占用图", self.show_map),
                ("检查栏", self.show_side),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (t, on))| {
                let title = format!("{}{}", if on { "收起" } else { "展开" }, t);
                let paint = if on { palette.accent } else { palette.muted };
                let symbol = row()
                    .w(px(17.))
                    .h(px(14.))
                    .rounded(px(2.))
                    .p(px(1.))
                    .border_1()
                    .border_color(rgb(paint))
                    .map(|d| match i {
                        0 => d.justify_start(),
                        1 => d.justify_center(),
                        _ => d.justify_end(),
                    })
                    .child(
                        div()
                            .h_full()
                            .w(px(if i == 1 { 7. } else { 4. }))
                            .bg(rgb(paint)),
                    );
                palette
                    .toggle(("panel", i), "", on)
                    .px_2()
                    .aria_label(title.clone())
                    .tooltip(palette.tip(title))
                    .child(symbol)
                    .on_click(cx.listener(move |this, _, _, cx| this.panel(i, cx)))
            }),
        );
        row()
            .h(px(50.))
            .flex_none()
            .px_4()
            .gap_3()
            .border_b_1()
            .border_color(rgb(palette.edge))
            .child(self.breadcrumb(cx))
            .child(modes)
            .child(metrics)
            .child(depth)
            .child(panels)
    }

    pub(super) fn work(&self, s: &ComparisonSummary, w: &Window, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let width = f32::from(w.viewport_size().width);
        let (left, right) =
            self.panels
                .widths(width, self.show_tree, self.show_map, self.show_side);
        let main_width = width - right - if self.show_side { 6. } else { 0. };
        let mut body = row().flex_1().min_h_0().overflow_hidden();
        if self.show_tree {
            let tree_width = if self.show_map { left } else { main_width };
            body = body.child(self.tree_panel(tree_width, cx).map(|d| {
                if self.show_map {
                    d.w(px(left))
                } else {
                    d.flex_1()
                }
            }));
            if self.show_map {
                body = body.child(self.split(false, left, cx))
            }
        }
        if self.show_map {
            let map_width = main_width - left - if self.show_tree { 6. } else { 0. };
            body = body.child(self.map_panel(map_width, cx))
        }
        if !self.show_tree && !self.show_map {
            body = body.child(
                row()
                    .flex_1()
                    .gap_3()
                    .justify_center()
                    .child(
                        palette
                            .button("open-tree", "展开目录树")
                            .bg(rgb(palette.hover))
                            .on_click(cx.listener(|this, _, _, cx| this.panel(0, cx))),
                    )
                    .child(
                        palette
                            .primary("open-map", "展开占用图")
                            .on_click(cx.listener(|this, _, _, cx| this.set_map(true, cx))),
                    ),
            );
        }
        if self.show_side {
            body = body
                .child(self.split(true, right, cx))
                .child(self.inspector(s, cx).w(px(right)).flex_none())
        }
        let mut footer = row()
            .h(px(31.))
            .flex_none()
            .bg(rgb(palette.surface))
            .border_t_1()
            .border_color(rgb(palette.edge))
            .px_4()
            .gap_4()
            .text_size(px(12.))
            .text_color(rgb(palette.muted));
        footer = footer
            .child(format!("{} 条记录", count(s.before.rows + s.after.rows)))
            .child(format!(
                "导出根   {}   →   {}",
                bytes(total(self.metric, &s.before)),
                bytes(total(self.metric, &s.after))
            ));
        if let Some(f) = self.chart.visible() {
            footer = footer.child(format!("{} 个图块", count(f.data.rendered_block_count)))
        }
        footer = footer
            .child(div().flex_1())
            .child(if self.chart.depth == 0 {
                "深度无限制".into()
            } else {
                format!("深度 {}", self.chart.depth)
            })
            .child("Tab  切换焦点")
            .child("Esc  返回");
        col()
            .flex_1()
            .min_h_0()
            .child(self.toolbar(cx))
            .child(body)
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::Panels;

    #[test]
    fn side_panels_keep_proportions_across_resize_and_visibility_changes() {
        let p = Panels {
            tree_ratio: Some(0.3),
            side_ratio: Some(0.25),
            drag: None,
        };
        assert_eq!(p.widths(1200., true, true, true), (360., 300.));
        assert_eq!(p.widths(1200., false, true, true), (0., 300.));
        assert_eq!(p.widths(1200., true, true, false), (360., 0.));
        let (left, right) = p.widths(1600., true, true, true);
        assert!((left - 480.).abs() < 0.01 && (right - 400.).abs() < 0.01);
        let p = Panels {
            tree_ratio: Some(1.),
            side_ratio: Some(1.),
            drag: None,
        };
        let (left, right) = p.widths(1000., true, true, true);
        assert!(left >= 300. && right >= 260. && left + right + 12. <= 680.);
    }
}
