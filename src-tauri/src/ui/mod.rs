#[cfg(test)]
mod desktop_test;
mod format;
mod icons;
mod import;
mod inspector;
mod layout;
mod map;
mod navigation;
mod scroll;
mod style;
mod tree;
mod tree_model;

use self::{format::*, style::*};
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::Arc};
use wiztree_diff_lib::{runtime::AppState, types::*};

const DEFER_ROWS: u64 = 1_000_000;
fn defer_treemap(before: u64, after: u64) -> bool {
    before.saturating_add(after) >= DEFER_ROWS
}

pub struct Workspace {
    theme: Theme,
    palette: &'static Palette,
    service: AppState,
    info: inspector::Inspector,
    focus: FocusHandle,
    paths: [Option<PathBuf>; 2],
    picking: bool,
    job: Option<String>,
    cancelling: bool,
    notice: Option<String>,
    summary: Option<ComparisonSummary>,
    confirmed: bool,
    metric: Metric,
    mode: ChartMode,
    chart: map::Chart,
    panels: layout::Panels,
    tree: tree_model::Tree,
    tree_focus: FocusHandle,
    tree_target: Option<(String, bool)>,
    details: Option<NodeDetails>,
    crumbs: Vec<(String, String)>,
    scroll_drag: Option<scroll::Drag>,
    icons: icons::Icons,
    selected: Option<String>,
    show_tree: bool,
    show_map: bool,
    show_side: bool,
    root_scroll: ScrollHandle,
    roots: Option<(SnapshotSide, RootPage, Vec<Option<String>>)>,
}
impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // Switching panels can remove the focused button. Keep Tab and Escape usable.
        cx.on_focus_lost(window, |this, w, cx| this.focus.focus(w, cx))
            .detach();
        cx.observe_window_appearance(window, |this, w, cx| {
            if this.theme == Theme::System {
                this.update_theme(Theme::System, w.appearance(), cx);
            }
        })
        .detach();
        Self {
            theme: Theme::Light,
            palette: Theme::Light.palette(window.appearance()),
            service: AppState::new(),
            info: Default::default(),
            focus,
            paths: Default::default(),
            picking: false,
            job: None,
            cancelling: false,
            notice: None,
            summary: None,
            confirmed: false,
            metric: Metric::Size,
            mode: ChartMode::Delta,
            chart: map::Chart::new(),
            panels: Default::default(),
            selected: None,
            tree: Default::default(),
            tree_focus: cx.focus_handle().tab_stop(true),
            tree_target: None,
            details: None,
            crumbs: Vec::new(),
            scroll_drag: None,
            icons: Default::default(),
            show_tree: false,
            show_map: true,
            show_side: true,
            root_scroll: ScrollHandle::new(),
            roots: None,
        }
    }
    fn publish(&mut self, summary: ComparisonSummary, cx: &mut Context<Self>) {
        self.show_map = !defer_treemap(summary.before.rows, summary.after.rows);
        self.show_tree = !self.show_map;
        self.show_side = true;
        self.confirmed = summary.warnings.is_empty();
        self.roots = None;
        self.info.reset();
        self.tree.reset(false);
        self.tree.changed = false;
        self.tree.sort = ChildSort::default();
        self.tree_target = None;
        self.details = None;
        self.crumbs.clear();
        self.scroll_drag = None;
        self.selected = None;
        self.chart.depth = 0;
        self.chart.input = "0".into();
        self.summary = Some(summary);
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_map(cx);
        self.refresh_tree(cx);
        self.refresh_inspector(cx);
        cx.notify()
    }
    fn id(&self) -> &str {
        self.summary.as_ref().map_or("", |s| &s.comparison_id)
    }

    fn open_roots(
        &mut self,
        side: SnapshotSide,
        history: Vec<Option<String>>,
        cx: &mut Context<Self>,
    ) {
        let result = self.service.comparison(self.id()).and_then(|c| {
            wiztree_diff_lib::diff::list_roots(
                &c,
                self.id(),
                side,
                history.last().and_then(Option::as_deref),
            )
        });
        match result {
            Ok(page) => {
                self.root_scroll = ScrollHandle::new();
                self.roots = Some((side, page, history));
            }
            Err(e) => self.notice = Some(message(e)),
        }
        cx.notify();
    }
    fn root_buttons(&self, s: &ComparisonSummary, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        row().gap_2().children(
            [
                (SnapshotSide::Before, "之前", &s.before),
                (SnapshotSide::After, "之后", &s.after),
            ]
            .map(|(side, title, src)| {
                palette
                    .button(
                        title,
                        format!("{}导出根  {}  ›", title, count(src.root_count)),
                    )
                    .bg(rgb(palette.panel))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.open_roots(side, vec![None], cx)),
                    )
            }),
        )
    }
    fn root_review(
        &self,
        side: SnapshotSide,
        page: &RootPage,
        history: &[Option<String>],
        cx: &Context<Self>,
    ) -> Div {
        let palette = self.palette;
        let prev = history[..history.len() - 1].to_vec();
        let mut next = history.to_vec();
        next.push(page.next_cursor.clone());
        col()
            .p_5()
            .gap_3()
            .flex_1()
            .min_h_0()
            .child(
                row()
                    .gap_3()
                    .child(label(
                        format!(
                            "{}导出根   ·   {} 项",
                            if side == SnapshotSide::Before {
                                "之前"
                            } else {
                                "之后"
                            },
                            count(page.total_roots)
                        ),
                        palette.text,
                    ))
                    .child(div().flex_1())
                    .when(!prev.is_empty(), |d| {
                        d.child(palette.button("prev", "上一页").on_click(cx.listener(
                            move |this, _, _, cx| this.open_roots(side, prev.clone(), cx),
                        )))
                    })
                    .child(number(format!("{}", history.len()), palette.accent))
                    .when(page.next_cursor.is_some(), |d| {
                        d.child(palette.button("next", "下一页").on_click(cx.listener(
                            move |this, _, _, cx| this.open_roots(side, next.clone(), cx),
                        )))
                    })
                    .child(
                        palette
                            .button("close-roots", "返回")
                            .bg(rgb(palette.hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.roots = None;
                                cx.notify()
                            })),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .child(
                        col()
                            .id(("roots", history.len()))
                            .h_full()
                            .min_w_0()
                            .track_scroll(&self.root_scroll)
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .flex_1()
                            .children(page.rows.iter().enumerate().map(|(i, r)| {
                                row()
                                    .id(("root", i))
                                    .px_3()
                                    .h(px(32.))
                                    .flex_none()
                                    .gap_4()
                                    .bg(rgb(palette.panel))
                                    .when(self.confirmed, |d| {
                                        let id = r.node_id.clone();
                                        let folder = r.kind == "directory";
                                        d.cursor_pointer()
                                            .focusable()
                                            .tab_stop(true)
                                            .hover(move |s| s.bg(rgb(palette.hover)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.roots = None;
                                                this.show_tree = true;
                                                this.reveal(id.clone(), folder, false, cx)
                                            }))
                                    })
                                    .tooltip(palette.tip(r.path.clone()))
                                    .child(label(r.path.clone(), palette.text).truncate().flex_1())
                                    .child(number(
                                        amount(metric_value(self.metric, &r.size, &r.allocated)),
                                        palette.sub,
                                    ))
                            })),
                    )
                    .child(self.scrollbar(self.root_scroll.clone(), false, "root-v", cx)),
            )
    }
    fn scope_warning(&self, s: &ComparisonSummary, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        col().flex_1().items_center().justify_center().child(
            col()
                .w(px(700.))
                .gap_4()
                .child(
                    label("请核对导出范围", palette.warning)
                        .text_size(px(22.))
                        .line_height(px(32.)),
                )
                .children(s.warnings.iter().map(|v| label(v.clone(), palette.text)))
                .child(label(
                    "范围不一致或记录不完整时，新增和删除可能只反映导出范围的变化。",
                    palette.sub,
                ))
                .child(self.root_buttons(s, cx))
                .child(
                    row().child(
                        palette
                            .primary("confirm", "我理解范围限制，继续查看")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirmed = true;
                                this.refresh(cx)
                            })),
                    ),
                ),
        )
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "tab" => {
                if e.keystroke.modifiers.shift {
                    w.focus_prev(cx)
                } else {
                    w.focus_next(cx)
                }
            }
            "escape" => {
                self.cancel_drag();
                self.roots = None;
                self.notice = None;
                cx.notify()
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}
impl Render for Workspace {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette;
        self.chart.reap(w);
        let mut root = col()
            .on_mouse_move(cx.listener(Self::dragging))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::stop_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::stop_drag))
            .size_full()
            .overflow_hidden()
            .bg(rgb(palette.base))
            .text_color(rgb(palette.text))
            .font_family("Microsoft YaHei UI")
            .text_size(px(13.))
            .line_height(px(20.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(self.titlebar(w, cx));
        if self.summary.is_some() {
            root = root.child(self.inputs(true, cx))
        }
        if let Some(p) = self.progress() {
            root = root.child(p)
        }
        if let Some(n) = &self.notice {
            root = root.child(
                row()
                    .flex_none()
                    .bg(rgb(palette.error_bg))
                    .px_4()
                    .gap_2()
                    .child(label(n.clone(), palette.loss).flex_1().line_clamp(3))
                    .child(palette.button("dismiss", "关闭").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.notice = None;
                            cx.notify()
                        },
                    ))),
            );
        }
        if let Some(s) = &self.summary {
            if let Some(warn) = &s.order_warning {
                root = root.child(
                    label(
                        format!(
                            "之前快照（{}）晚于之后快照（{}），请核对顺序。结果仍按所选顺序显示。",
                            warn.before_time, warn.after_time
                        ),
                        palette.warning,
                    )
                    .px_4()
                    .py_1()
                    .bg(rgb(palette.warning_bg)),
                )
            }
            root.child(if let Some((side, page, history)) = &self.roots {
                self.root_review(*side, page, history, cx)
            } else if !self.confirmed {
                self.scope_warning(s, cx)
            } else {
                self.work(s, w, cx)
            })
        } else {
            root.child(self.empty(cx))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::defer_treemap;

    #[test]
    fn defer_at_combined_row_threshold() {
        assert!(!defer_treemap(500_000, 499_999));
        assert!(defer_treemap(500_000, 500_000));
        assert!(defer_treemap(1_000_000, 0));
        assert!(defer_treemap(1, u64::MAX));
    }
}
