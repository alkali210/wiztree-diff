use super::tree_model::Line;
use super::*;
use wiztree_diff_lib::file_extensions::extension;
const COLS: [(ChildSortBy, f32); 8] = [
    (ChildSortBy::Name, 240.),
    (ChildSortBy::Delta, 112.),
    (ChildSortBy::Before, 112.),
    (ChildSortBy::After, 112.),
    (ChildSortBy::Kind, 124.),
    (ChildSortBy::BeforeModified, 166.),
    (ChildSortBy::AfterModified, 166.),
    (ChildSortBy::Attributes, 125.),
];

fn column_name(by: ChildSortBy, metric: Metric) -> String {
    let unit = if metric == Metric::Size {
        "大小"
    } else {
        "分配"
    };
    match by {
        ChildSortBy::Name => "名称".into(),
        ChildSortBy::Before => format!("之前 · {unit}"),
        ChildSortBy::After => format!("之后 · {unit}"),
        ChildSortBy::Delta => format!("Δ {unit}"),
        ChildSortBy::Kind => "类型".into(),
        ChildSortBy::BeforeModified => "修改时间（之前）".into(),
        ChildSortBy::AfterModified => "修改时间（之后）".into(),
        ChildSortBy::Attributes => "属性".into(),
    }
}
fn icon_key(r: &ChildRow) -> &str {
    if r.after
        .as_ref()
        .or(r.before.as_ref())
        .is_some_and(|side| side.kind == "directory")
    {
        "__dir__"
    } else {
        extension(&r.name)
    }
}
fn kind(r: &ChildRow) -> String {
    if r.status == Status::TypeChanged {
        if r.before.as_ref().is_some_and(|e| e.kind == "directory") {
            "目录 → 文件".into()
        } else {
            "文件 → 目录".into()
        }
    } else {
        match icon_key(r) {
            "__dir__" => "文件夹".into(),
            "" => "文件".into(),
            ext => format!("{} 文件", ext.trim_start_matches('.').to_uppercase()),
        }
    }
}
impl Workspace {
    fn tree_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let i = self.selected.as_deref().and_then(|id| self.tree.index(id));
        if key == "up" || key == "down" {
            let down = key == "down";
            let range = if down {
                i.map_or(0, |i| i + 1)..self.tree.lines.len()
            } else {
                0..i.unwrap_or(self.tree.lines.len())
            };
            let mut indices = range.filter(|&j| self.tree.lines[j].node().is_some());
            if let Some(j) = if down {
                indices.next()
            } else {
                indices.next_back()
            } {
                let id = self.tree.lines[j].node().unwrap().node_id.clone();
                self.select(Some(id), cx);
                self.tree.scroll.scroll_to_item(j, ScrollStrategy::Nearest);
            }
        } else if let Some(r) = i.and_then(|i| self.tree.lines[i].node()) {
            let id = r.node_id.clone();
            match key {
                "right" if r.expandable && !self.tree.open.contains_key(&id) => {
                    self.load_branch(id, true, cx)
                }
                "left" if self.tree.open.contains_key(&id) => self.toggle_branch(id, cx),
                "enter" => {
                    self.show_side = true;
                    self.details_tab(cx)
                }
                _ => return,
            }
        } else {
            return;
        }
        cx.stop_propagation()
    }
    fn heading(&self, name_width: f32, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        row()
            .h(px(31.))
            .flex_none()
            .bg(rgb(palette.panel))
            .children(COLS.map(|(by, width)| {
                let width = if by == ChildSortBy::Name {
                    name_width
                } else {
                    width
                };
                let active = self.tree.sort.by == by;
                let mut title = column_name(by, self.metric);
                if active {
                    title.push_str(if self.tree.sort.direction == SortDirection::Asc {
                        "  ↑"
                    } else {
                        "  ↓"
                    })
                }
                palette
                    .button(("sort", by as usize), title)
                    .w(px(width))
                    .px_2()
                    .rounded_none()
                    .text_size(px(12.))
                    .when(active, |b| b.text_color(rgb(palette.accent)))
                    .when(by == ChildSortBy::Name, |b| b.justify_start())
                    .on_click(cx.listener(move |this, _, _, cx| this.sort(by, cx)))
            }))
    }
    fn tree_line(&self, i: usize, name_width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let palette = self.palette;
        let base = row()
            .id(("line", i))
            .h(px(28.))
            .text_size(px(12.))
            .w_full()
            .whitespace_nowrap();
        let Some(line) = self.tree.lines.get(i) else {
            return base;
        };
        let (r, depth) = match line {
            Line::Node(r, depth) => (r, *depth),
            Line::Action {
                parent,
                text,
                first,
                enabled,
            } => {
                let parent = parent.clone();
                let first = *first;
                return base
                    .pl_4()
                    .text_color(rgb(if *enabled {
                        palette.accent
                    } else {
                        palette.muted
                    }))
                    .child(text.clone())
                    .when(*enabled, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(rgb(palette.hover)))
                            .focusable()
                            .tab_stop(true)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_branch(parent.clone(), first, cx)
                            }))
                    });
            }
        };
        let id = r.node_id.clone();
        let target = id.clone();
        let expandable = r.expandable;
        let selected = self.selected.as_ref() == Some(&id);
        let open = self.tree.open.contains_key(&id);
        let (status, tint) = match r.status {
            Status::Added => ("新增", palette.gain),
            Status::Removed => ("删除", palette.loss),
            Status::TypeChanged => ("替换", palette.violet),
            Status::Unchanged if r.has_changes => ("内部", palette.warning),
            Status::Unchanged => ("", palette.sub),
            Status::Modified if r.size_delta == "0" => ("分配", palette.warning),
            Status::Modified => ("修改", palette.accent),
        };
        let arrow = row()
            .id(("arrow", i))
            .justify_center()
            .w(px(18.))
            .h_full()
            .flex_none()
            .when(expandable, |d| {
                d.child(if open { "▾" } else { "▸" })
                    .font_family("Segoe UI Symbol")
                    .text_color(rgb(palette.sub))
                    .aria_label(if open { "收起" } else { "展开" })
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if e.click_count() == 1 {
                            this.toggle_branch(target.clone(), cx)
                        }
                    }))
            });
        let name = row()
            .w(px(name_width))
            .pl(px(4. + (depth as f32 * 12.).min(name_width - 110.)))
            .pr_1()
            .gap_1()
            .child(arrow)
            .child(self.icon(icon_key(r)))
            .child(
                label(
                    r.name.clone(),
                    if selected {
                        palette.accent
                    } else {
                        palette.text
                    },
                )
                .truncate()
                .flex_1(),
            )
            .when(!status.is_empty(), |d| {
                d.child(label(status, tint).text_size(px(11.)).flex_none())
            });
        let data = |e: &Option<SideValue>| {
            e.as_ref()
                .map(|v| metric_value(self.metric, &v.size, &v.allocated).to_owned())
        };
        let delta = value(metric_value(self.metric, &r.size_delta, &r.allocated_delta));
        let date = |e: &Option<SideValue>| {
            e.as_ref()
                .and_then(|v| v.modified.clone())
                .unwrap_or_else(|| "—".into())
        };
        let attrs = r
            .after
            .as_ref()
            .and_then(|e| e.attributes.clone())
            .or_else(|| r.before.as_ref().and_then(|e| e.attributes.clone()))
            .unwrap_or_else(|| "—".into());
        let info = format!(
            "{}    {}   ·   {} → {} B    Δ {} B\n直接子项 {}    后代变化 {}",
            r.name,
            status,
            data(&r.before).unwrap_or_else(|| "—".into()),
            data(&r.after).unwrap_or_else(|| "—".into()),
            delta,
            r.child_count,
            r.changed_descendant_count
        );
        base.bg(rgb(if selected {
            palette.selected
        } else if i.is_multiple_of(2) {
            palette.base
        } else {
            palette.stripe
        }))
        .role(Role::TreeItem)
        .cursor_pointer()
        .hover(move |s| {
            if !selected {
                s.bg(rgb(palette.hover))
            } else {
                s
            }
        })
        .tooltip(palette.tip(info))
        .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
            this.tree_focus.focus(w, cx);
            this.select(Some(id.clone()), cx);
            if e.click_count() == 2 && expandable {
                this.toggle_branch(id.clone(), cx)
            }
        }))
        .child(name)
        .child(
            number(signed(delta), palette.delta(delta))
                .w(px(COLS[1].1))
                .text_right()
                .pr_2(),
        )
        .children([data(&r.before), data(&r.after)].map(|n| {
            number(
                n.as_deref().map(amount).unwrap_or_else(|| "—".into()),
                palette.sub,
            )
            .w(px(COLS[2].1))
            .text_right()
            .pr_2()
        }))
        .children(
            [kind(r), date(&r.before), date(&r.after), attrs]
                .into_iter()
                .enumerate()
                .map(|(j, v)| label(v, palette.sub).w(px(COLS[j + 4].1)).truncate().px_2()),
        )
    }
    pub(super) fn tree_panel(&self, viewport: f32, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        // Keep the change column visible next to names, including at minimum width.
        let name_width = (viewport - COLS[1].1 - 8.).clamp(180., COLS[0].1);
        let width = name_width + COLS[1..].iter().map(|(_, w)| w).sum::<f32>();
        let controls = row()
            .h(px(38.))
            .flex_none()
            .px_2()
            .gap_2()
            .child(label("目录树", palette.text).font_weight(FontWeight::SEMIBOLD))
            .child(div().flex_1())
            .child(
                palette
                    .toggle(
                        "only",
                        if self.tree.changed {
                            "✓ 仅变化"
                        } else {
                            "仅变化"
                        },
                        self.tree.changed,
                    )
                    .px_2()
                    .on_click(cx.listener(|this, _, _, cx| this.change_filter(cx))),
            )
            .when(!self.show_map, |d| {
                d.child(
                    palette
                        .primary("expand-chart", "展开占用图")
                        .on_click(cx.listener(|this, _, _, cx| this.set_map(true, cx))),
                )
            });
        let mut list = uniform_list(
            "children",
            self.tree.lines.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let keys = range
                    .clone()
                    .filter_map(|i| {
                        this.tree
                            .lines
                            .get(i)?
                            .node()
                            .map(|r| icon_key(r).to_owned())
                    })
                    .collect();
                this.request_icons(keys, cx);
                range
                    .map(|i| this.tree_line(i, name_width, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.tree.scroll)
        .flex_1()
        .w_full()
        .min_h_0();
        list.style().restrict_scroll_to_axis = Some(true);
        let body = col()
            .id("tree-viewport")
            .min_w_0()
            .h_full()
            .flex_1()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.tree.horizontal)
            .track_focus(&self.tree_focus)
            .role(Role::Tree)
            .aria_label("快照差异目录树")
            .on_key_down(cx.listener(Self::tree_key))
            .child(
                col()
                    .w(px(width))
                    .min_w_full()
                    .h_full()
                    .child(self.heading(name_width, cx))
                    .child(list),
            );
        col()
            .h_full()
            .min_w_0()
            .overflow_hidden()
            .child(controls)
            .when_some(self.tree.hint.clone(), |d, h| {
                d.child(label(h, palette.warning).px_2().text_size(px(12.)))
            })
            .child(row().flex_1().min_h_0().child(body).child(self.scrollbar(
                self.tree.scroll.0.borrow().base_handle.clone(),
                false,
                "tree-v",
                cx,
            )))
            .child(self.scrollbar(self.tree.horizontal.clone(), true, "tree-h", cx))
    }
}
