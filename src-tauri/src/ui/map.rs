use super::*;
use std::{cell::Cell, rc::Rc};
use wiztree_diff_lib::global_treemap::extension_color;

#[derive(Clone, PartialEq, Eq)]
struct View {
    comparison: String,
    mode: ChartMode,
    metric: Metric,
    depth: u32,
}
pub(super) struct Frame {
    pub data: FullTreemapData,
    image: Arc<RenderImage>,
    submitted: Cell<bool>,
}
impl Frame {
    fn new(mut data: FullTreemapData) -> Self {
        let mut pixels = std::mem::take(&mut data.rgba);
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2)
        }
        let bgra = image::RgbaImage::from_raw(data.atlas_width, data.atlas_height, pixels)
            .expect("matching atlas dimensions");
        let image = Arc::new(RenderImage::new([image::Frame::new(bgra)]));
        Self {
            data,
            image,
            submitted: Cell::new(false),
        }
    }
}
#[derive(Default)]
pub(super) struct Chart {
    view: Option<View>,
    pub depth: u32,
    pub input: String,
    pub current: Option<Rc<Frame>>,
    next: Option<Rc<Frame>>,
    pending: Option<String>,
    pub error: Option<String>,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    hover: Option<(Point<Pixels>, TreemapHit)>,
    discarded: Vec<Arc<RenderImage>>,
}
impl Chart {
    pub fn new() -> Self {
        Self {
            input: "0".into(),
            ..Default::default()
        }
    }
    fn discard(&mut self, service: &AppState, frame: Rc<Frame>) {
        let data = &frame.data;
        let _ = service.release_layout(&data.comparison_id, &data.layout_id);
        self.discarded.push(frame.image.clone());
    }
    pub fn reap(&mut self, w: &mut Window) {
        for image in self.discarded.drain(..) {
            let _ = w.drop_image(image);
        }
    }
    pub fn visible(&self) -> Option<&Frame> {
        if self.pending.is_some() || self.next.is_some() || self.error.is_some() {
            None
        } else {
            self.current.as_deref()
        }
    }
    pub fn clear_hover(&mut self) {
        self.hover = None;
    }
    fn invalidate(&mut self, service: &AppState) {
        if let Some(view) = self.view.take() {
            if self.pending.take().is_some() {
                let _ = service.release_layout(&view.comparison, "");
            }
        }
        if let Some(old) = self.next.take() {
            self.discard(service, old)
        }
        self.hover = None;
        self.error = None;
    }
}

impl Workspace {
    pub(super) fn refresh_map(&mut self, cx: &mut Context<Self>) {
        let view = View {
            comparison: self.id().to_owned(),
            mode: self.mode,
            metric: self.metric,
            depth: self.chart.depth,
        };
        if self.chart.view.as_ref() == Some(&view) {
            return;
        }
        self.chart.invalidate(&self.service);
        if self
            .chart
            .current
            .as_ref()
            .is_some_and(|f| f.data.comparison_id != view.comparison)
            || !self.show_map
        {
            if let Some(old) = self.chart.current.take() {
                self.chart.discard(&self.service, old)
            }
        }
        if !self.confirmed || !self.show_map {
            return;
        }
        let (comparison, id, control) = match self.service.begin_layout(&view.comparison) {
            Ok(v) => v,
            Err(e) => {
                self.chart.error = Some(message(e));
                return;
            }
        };
        self.chart.pending = Some(id.clone());
        self.chart.view = Some(view.clone());
        let worker = self.service.clone();
        let request = id.clone();
        let work = cx.background_executor().spawn(async move {
            worker
                .render_layout(
                    comparison,
                    request,
                    control,
                    view.metric,
                    view.mode,
                    view.depth,
                )
                .map(Frame::new)
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.chart.pending.as_ref() != Some(&id) {
                    let _ = this.service.release_layout(&view.comparison, &id);
                    return;
                }
                this.chart.pending = None;
                match result {
                    Ok(frame) => this.chart.next = Some(Rc::new(frame)),
                    Err(e) => this.chart.error = Some(message(e)),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn finish_paint(&mut self, id: &str, error: Option<String>, cx: &mut Context<Self>) {
        if self
            .chart
            .next
            .as_ref()
            .is_none_or(|f| f.data.layout_id != id)
        {
            return;
        }
        let frame = self.chart.next.take().unwrap();
        if let Some(e) = error {
            self.chart.discard(&self.service, frame);
            self.chart.error = Some(e)
        } else if let Some(old) = self.chart.current.replace(frame) {
            self.chart.discard(&self.service, old)
        }
        cx.notify()
    }
    fn hit(&self, point: Point<Pixels>) -> Option<TreemapHit> {
        let data = &self.chart.visible()?.data;
        let bounds = self.chart.bounds.get();
        let (x, y) = relative_point(point, bounds)?;
        let (c, layout) = self
            .service
            .layout(&data.comparison_id, &data.layout_id)
            .ok()?;
        layout.hit_test(&c, x, y).ok().flatten()
    }
    fn pointer(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let hover = self.hit(e.position).map(|h| (e.position, h));
        if self.chart.hover.is_some() || hover.is_some() {
            self.chart.hover = hover;
            cx.notify()
        }
    }
    fn click_map(&mut self, e: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(hit) = self.hit(e.position()) {
            self.reveal(
                hit.node_id,
                hit.kind == NodeKind::Directory,
                hit.has_changes,
                cx,
            )
        }
    }
    fn plot(&self, frame: Rc<Frame>, cx: &Context<Self>) -> Stateful<Div> {
        let palette = self.palette;
        let bounds = self.chart.bounds.clone();
        let weak = cx.weak_entity();
        let selected = self.selected.as_ref().and_then(|id| {
            let d = &self.chart.visible()?.data;
            let (c, layout) = self.service.layout(&d.comparison_id, &d.layout_id).ok()?;
            layout.get_bounds(&c, id).ok().flatten()
        });
        let hover = self.chart.hover.as_ref().map(|(_, h)| h.rect.clone());
        let empty = frame.data.weight_total == "0";
        let canvas = canvas(
            move |b, _, _| bounds.set(b),
            move |b, _, w, cx| {
                let result = w.paint_image(b, b, Default::default(), frame.image.clone(), 0, false);
                if !frame.submitted.replace(true) {
                    let id = frame.data.layout_id.clone();
                    let err = result.err().map(|e| format!("图像绘制失败：{e}"));
                    w.on_next_frame(move |_, cx| {
                        let _ = weak.update(cx, |this, cx| this.finish_paint(&id, err, cx));
                    });
                }
                for item in &frame.data.labels {
                    paint_label(palette, b, item, w, cx)
                }
                for (rect, c, width) in [(hover, palette.text, 1.), (selected, palette.accent, 2.)]
                {
                    if let Some(r) = rect {
                        let box_ = project(b, r.x, r.y, r.width, r.height);
                        w.paint_quad(
                            outline(box_, rgb(c), BorderStyle::Solid).border_widths(px(width)),
                        );
                    }
                }
            },
        )
        .size_full();
        let mut plot = div()
            .id("plot")
            .bg(rgb(palette.plot))
            .relative()
            .size_full()
            .overflow_hidden()
            .cursor_pointer()
            .child(canvas)
            .on_mouse_move(cx.listener(Self::pointer))
            .on_click(cx.listener(Self::click_map))
            .on_hover(cx.listener(|this, active: &bool, _, cx| {
                if !active {
                    this.chart.hover = None;
                    cx.notify()
                }
            }));
        if empty {
            plot = plot.child(row().absolute().inset_0().justify_center().child(label(
                if self.mode == ChartMode::Delta {
                    "当前指标没有非零变化"
                } else {
                    "当前指标没有非零占用"
                },
                palette.sub,
            )));
        }
        if let Some((pos, hit)) = &self.chart.hover {
            let b = self.chart.bounds.get();
            let p = *pos - b.origin;
            let x = (p.x + px(16.)).min(b.size.width - px(322.)).max(px(3.));
            let y = if p.y + px(103.) > b.size.height {
                (p.y - px(102.)).max(px(0.))
            } else {
                p.y + px(14.)
            };
            let detail = if self.mode == ChartMode::Delta {
                format!(
                    "{}  ·  绝对变化 {}",
                    signed(value(&hit.value)),
                    amount(&hit.weight)
                )
            } else {
                amount(&hit.value)
            };
            plot = plot.child(
                col()
                    .absolute()
                    .left(x)
                    .top(y)
                    .w(px(316.).min(b.size.width - px(6.)))
                    .p_2()
                    .rounded(px(4.))
                    .bg(rgb(palette.surface))
                    .border_1()
                    .border_color(rgb(palette.edge))
                    .child(label(hit.path.clone(), palette.text).line_clamp(2))
                    .child(label(detail, palette.accent))
                    .child(label(
                        format!(
                            "{} B   {}",
                            hit.value,
                            if hit.collapsed {
                                "折叠目录"
                            } else if hit.kind == NodeKind::Directory {
                                "目录汇总"
                            } else {
                                &hit.extension
                            }
                        ),
                        palette.muted,
                    )),
            );
        }
        plot
    }
    pub(super) fn map_panel(&self, width: f32, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let mut panel = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(rgb(palette.surface))
            .px_3()
            .pb_2();
        if let Some(error) = &self.chart.error {
            return panel
                .justify_center()
                .items_center()
                .gap_3()
                .child(label(error.clone(), palette.loss))
                .child(
                    palette
                        .button("retry-map", "重试")
                        .bg(rgb(palette.hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.chart.invalidate(&this.service);
                            this.refresh(cx)
                        })),
                );
        }
        if self.chart.pending.is_some() {
            return panel
                .justify_center()
                .items_center()
                .child(label("正在计算全局占用图…", palette.sub));
        }
        let Some(frame) = self.chart.next.as_ref().or(self.chart.current.as_ref()) else {
            return panel;
        };
        let d = &frame.data;
        let delta = self.mode == ChartMode::Delta;
        let compact = delta && width < 520.;
        let heading = row()
            .gap_2()
            .child(label(
                if delta {
                    "绝对变化"
                } else {
                    "文件路径合计"
                },
                palette.muted,
            ))
            .child(number(amount(&d.weight_total), palette.text))
            .when(delta, |r| {
                r.child(label("净值", palette.muted)).child(number(
                    signed(value(&d.net_delta)),
                    palette.delta(value(&d.net_delta)),
                ))
            });
        let breakdown = row().gap_2().when(delta, |r| {
            r.child(number(
                format!("+{}", amount(&d.positive_total)),
                palette.gain,
            ))
            .child(number(
                format!("−{}", amount(&d.negative_total)),
                palette.loss,
            ))
        });
        let scope = if self.metric == Metric::Allocated {
            "按路径分配 · 不去重"
        } else {
            "全部文件"
        };
        let header = div()
            .id("map-info")
            .flex()
            .flex_none()
            .text_size(px(12.))
            .overflow_hidden()
            .tooltip(palette.tip(format!(
                "{} 个文件  ·  {} 个图块  ·  新增 {} 个文件\n{}\n{}",
                count(d.file_count),
                count(d.rendered_block_count),
                count(d.added_file_count),
                scope,
                d.warnings.join("\n")
            )))
            .map(|h| {
                if compact {
                    h.flex_col()
                        .justify_center()
                        .h(px(52.))
                        .child(heading)
                        .child(
                            breakdown
                                .child(div().flex_1())
                                .child(label(scope, palette.muted).truncate()),
                        )
                } else {
                    h.flex_row()
                        .items_center()
                        .gap_3()
                        .h(px(38.))
                        .child(heading)
                        .child(breakdown)
                        .child(div().flex_1())
                        .child(label(scope, palette.muted).truncate())
                }
            });
        panel = panel.child(header);
        panel.child(div().flex_1().min_h_0().child(self.plot(frame.clone(), cx)))
    }
}

fn relative_point(p: Point<Pixels>, b: Bounds<Pixels>) -> Option<(f64, f64)> {
    let q = p - b.origin;
    let x = f64::from(f32::from(q.x)) / f64::from(f32::from(b.size.width));
    let y = f64::from(f32::from(q.y)) / f64::from(f32::from(b.size.height));
    ((0.0..1.0).contains(&x) && (0.0..1.0).contains(&y)).then_some((x, y))
}
fn project(b: Bounds<Pixels>, x: f64, y: f64, width: f64, height: f64) -> Bounds<Pixels> {
    Bounds::new(
        b.origin + point(b.size.width * x as f32, b.size.height * y as f32),
        size(b.size.width * width as f32, b.size.height * height as f32),
    )
}
fn paint_label(
    palette: &Palette,
    bounds: Bounds<Pixels>,
    item: &TreemapLabel,
    w: &mut Window,
    cx: &mut App,
) {
    let rect = project(bounds, item.x, item.y, item.width, item.height);
    let directory = item.kind == NodeKind::Directory;
    if rect.size.width < px(42.) || rect.size.height < px(14.) {
        return;
    }
    let mut style = w.text_style();
    let shape = |s: String, color: u32, style: &mut TextStyle| {
        style.color = rgb(color).into();
        let run = style.to_run(s.len());
        w.text_system().shape_line(s.into(), px(12.), &[run], None)
    };
    let mut name = shape(
        item.name.replace(['\n', '\r'], " "),
        palette.text,
        &mut style,
    );
    let value = shape(amount(&item.weight), palette.sub, &mut style);
    let x = rect.origin.x + px(6.);
    let y = rect.origin.y
        + if directory {
            (rect.size.height - px(18.)) / 2.
        } else {
            px(3.)
        };
    let available = rect.size.width - px(12.);
    let inline = directory && available > value.width() + px(76.);
    let name_width = if inline {
        available - value.width() - px(10.)
    } else {
        available
    };
    if name.width() > name_width {
        let suffix = shape("…".into(), palette.text, &mut style);
        let end = name.index_for_x(name_width - suffix.width()).unwrap_or(0);
        let Some(prefix) = name.text.get(..end).filter(|s| !s.is_empty()) else {
            return;
        };
        name = shape(format!("{prefix}…"), palette.text, &mut style);
    }
    if directory {
        let [r, g, b] = extension_color(&item.name);
        w.paint_quad(fill(
            Bounds::new(rect.origin, size(rect.size.width, px(1.5))),
            rgb(u32::from_be_bytes([0, r, g, b])),
        ));
    }
    w.with_content_mask(
        Some(ContentMask {
            bounds: Bounds::new(point(x, rect.origin.y), size(name_width, rect.size.height)),
        }),
        |w| {
            let _ = name.paint(point(x, y), px(18.), TextAlign::Left, None, w, cx);
        },
    );
    let value_pos = if inline {
        point(rect.right() - value.width() - px(6.), y)
    } else if !directory && rect.size.height > px(41.) && available >= value.width() {
        point(x, y + px(17.))
    } else {
        return;
    };
    let _ = value.paint(value_pos, px(18.), TextAlign::Left, None, w, cx);
}

#[cfg(test)]
impl Chart {
    pub(super) fn hovered(&self) -> bool {
        self.hover.is_some()
    }
    pub(super) fn idle(&self) -> bool {
        self.pending.is_none()
            && self.view.is_none()
            && self.next.is_none()
            && self.current.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::{point, project, px, relative_point, size, Bounds};

    #[test]
    fn scaled_plot_hit_testing_excludes_outside_and_far_edges() {
        let plot = Bounds::new(point(px(73.), px(91.)), size(px(640.), px(330.)));
        assert_eq!(relative_point(plot.origin, plot), Some((0., 0.)));
        let b = project(plot, 0.75, 0.25, 0.25, 0.75);
        assert_eq!(relative_point(b.origin, plot), Some((0.75, 0.25)));
        assert_eq!(relative_point(b.bottom_right(), plot), None);
        assert_eq!(relative_point(point(px(72.), px(100.)), plot), None);
        assert_eq!(relative_point(plot.origin, Bounds::default()), None);
    }
}
