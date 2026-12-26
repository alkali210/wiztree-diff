use super::*;
use wiztree_diff_lib::{file_categories, file_extensions, global_treemap::extension_color};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Details,
    Categories,
    Extensions,
}
#[derive(Clone, PartialEq)]
struct Scope {
    comparison: String,
    node: Option<String>,
    side: SnapshotSide,
    metric: Metric,
}
#[derive(Default)]
pub(super) struct Inspector {
    tab: Tab,
    scope: Option<Scope>,
    category: Option<FileCategoriesData>,
    extensions: Option<ExtensionPage>,
    history: Vec<Option<String>>,
    version: u64,
    error: Option<String>,
    fields: bool,
    scroll: ScrollHandle,
}
impl Inspector {
    pub fn reset(&mut self) {
        self.scope = None;
        self.version += 1;
        self.history.clear();
        self.extensions = None;
        self.category = None;
        self.error = None;
        self.fields = false;
        self.scroll = ScrollHandle::new();
    }
}

fn section(palette: &'static Palette, s: &str) -> Div {
    label(s.to_owned(), palette.muted).text_size(px(12.)).mb_1()
}
fn pair(palette: &'static Palette, a: &str, b: impl Into<SharedString>) -> Div {
    row()
        .gap_2()
        .justify_between()
        .child(label(a.to_owned(), palette.muted).flex_none())
        .child(label(b, palette.sub).text_right().min_w_0())
}
fn field(e: Option<&Entry>, v: impl FnOnce(&Entry) -> Option<String>) -> String {
    match e {
        None => "不存在".into(),
        Some(e) => v(e).unwrap_or_else(|| "未导出".into()),
    }
}
fn detail_row(
    palette: &'static Palette,
    d: &NodeDetails,
    title: &str,
    f: impl Fn(&Entry) -> Option<String>,
) -> Div {
    let before = field(d.before.as_ref(), &f);
    let after = field(d.after.as_ref(), &f);
    let value = |s: String| label(s, palette.sub).flex_1().min_w_0().text_right();
    row()
        .py_1()
        .gap_2()
        .border_b_1()
        .border_color(rgb(palette.edge))
        .child(
            label(title.to_owned(), palette.muted)
                .w(px(57.))
                .flex_none(),
        )
        .child(value(before))
        .child(value(after))
}

fn details(palette: &'static Palette, d: &NodeDetails, full: bool) -> Div {
    let mut out = col().flex_none().gap_1();
    for (title, e) in [("之前", &d.before), ("之后", &d.after)] {
        out = out
            .child(label(format!("{title}路径"), palette.muted))
            .child(label(field(e.as_ref(), |e| Some(e.path.clone())), palette.text).mb_1());
    }
    out = out
        .child(
            row()
                .gap_2()
                .child(div().w(px(57.)))
                .children(["之前", "之后"].map(|s| label(s, palette.accent).flex_1().text_right())),
        )
        .child(detail_row(palette, d, "类型", |e| {
            Some(if e.kind == "directory" {
                "目录".into()
            } else {
                "文件".into()
            })
        }))
        .child(detail_row(palette, d, "大小 B", |e| Some(e.size.clone())))
        .child(detail_row(palette, d, "分配 B", |e| {
            Some(e.allocated.clone())
        }))
        .child(detail_row(palette, d, "修改", |e| e.modified.clone()))
        .child(detail_row(palette, d, "属性", |e| e.attributes.clone()))
        .child(pair(palette, "大小变化", format!("{} B", d.size_delta)))
        .child(pair(
            palette,
            "分配变化",
            format!("{} B", d.allocated_delta),
        ));
    if full {
        out = out
            .child(detail_row(palette, d, "MFT", |e| e.mft.clone()))
            .child(detail_row(palette, d, "父 MFT", |e| e.parent_mft.clone()))
            .child(detail_row(palette, d, "硬链接", |e| {
                Some(count(e.hardlink_count))
            }))
            .child(detail_row(palette, d, "创建", |e| e.created.clone()))
            .child(detail_row(palette, d, "访问", |e| e.accessed.clone()))
            .child(detail_row(palette, d, "文件数", |e| e.files.clone()))
            .child(detail_row(palette, d, "目录数", |e| e.folders.clone()))
            .child(detail_row(palette, d, "直接大小", |e| {
                e.direct_size.clone()
            }))
            .child(detail_row(palette, d, "直接分配", |e| {
                e.direct_allocated.clone()
            }))
            .child(detail_row(palette, d, "盘容量", |e| {
                e.drive_capacity.clone()
            }))
            .child(detail_row(palette, d, "可用", |e| e.free_space.clone()))
            .child(detail_row(palette, d, "已用", |e| e.used_space.clone()))
            .child(detail_row(palette, d, "保留", |e| {
                e.reserved_space.clone()
            }));
    }
    out
}

fn stats(palette: &'static Palette, s: &ComparisonSummary) -> Div {
    let row_counts = |t: &'static str, a: String, b: String, c| {
        row()
            .py_1()
            .gap_1()
            .child(label(t, c).w(px(65.)))
            .child(number(a, palette.sub).text_right().flex_1())
            .child(number(b, palette.sub).text_right().flex_1())
    };
    let f = &s.statuses.files;
    let d = &s.statuses.folders;
    col()
        .gap_1()
        .child(row_counts(
            "变更统计",
            "文件".into(),
            "目录".into(),
            palette.muted,
        ))
        .child(row_counts(
            "新增",
            count(f.added),
            count(d.added),
            palette.gain,
        ))
        .child(row_counts(
            "删除",
            count(f.removed),
            count(d.removed),
            palette.loss,
        ))
        .child(row_counts(
            "修改",
            count(f.modified),
            count(d.modified),
            palette.accent,
        ))
        .child(row_counts(
            "类型替换",
            count(f.type_changed),
            count(d.type_changed),
            palette.violet,
        ))
        .child(row_counts(
            "不变",
            count(f.unchanged),
            count(d.unchanged),
            palette.muted,
        ))
}
fn category_style(palette: &'static Palette, name: &str) -> (&'static str, u32) {
    match name {
        "code" => ("程序 / 代码", palette.accent),
        "images" => ("图片", palette.violet),
        "video" => ("视频", 0xd7548f),
        "documents" => ("文档", palette.gain),
        "archives" => ("压缩包", 0xd18a00),
        "text" => ("文本", 0x1aafae),
        "audio" => ("音频", 0xe48945),
        _ => ("其他", palette.thumb),
    }
}
fn bar(palette: &'static Palette, fraction: f32, color: u32) -> Div {
    div().w_full().h(px(3.)).bg(rgb(palette.edge)).child(
        div()
            .h_full()
            .w(relative(fraction.clamp(0., 1.)))
            .bg(rgb(color)),
    )
}
fn ratio(weight: i128, total: i128) -> f32 {
    if total == 0 {
        0.
    } else {
        ((weight * 10000 / total).clamp(0, 10000) as f32) / 10000.
    }
}

impl Workspace {
    fn side(&self) -> SnapshotSide {
        if self.mode == ChartMode::Before {
            SnapshotSide::Before
        } else {
            SnapshotSide::After
        }
    }
    fn side_caption(&self) -> &'static str {
        if self.mode == ChartMode::Before {
            "之前"
        } else {
            "之后"
        }
    }
    pub(super) fn details_tab(&mut self, cx: &mut Context<Self>) {
        self.set_tab(Tab::Details, cx)
    }
    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.info.tab = tab;
        self.info.scroll = ScrollHandle::new();
        self.refresh_inspector(cx);
        cx.notify()
    }
    pub(super) fn refresh_inspector(&mut self, cx: &mut Context<Self>) {
        if !self.confirmed {
            return;
        }
        let scope = Scope {
            comparison: self.id().to_owned(),
            node: self.selected.clone(),
            side: self.side(),
            metric: self.metric,
        };
        if self.info.scope.as_ref() != Some(&scope) {
            self.info.scope = Some(scope);
            self.info.extensions = None;
            self.info.history.clear();
            self.info.version += 1;
            self.info.scroll = ScrollHandle::new();
            self.info.error = None;
        }
        if !self.show_side {
            return;
        }
        if self.info.tab == Tab::Categories && self.info.category.is_none() {
            match self
                .service
                .comparison(self.id())
                .and_then(|c| file_categories::get_file_categories(&c))
            {
                Ok(data) => self.info.category = Some(data),
                Err(e) => self.notice = Some(message(e)),
            }
        }
        if self.info.tab == Tab::Extensions && self.info.history.is_empty() {
            self.info.history.push(None);
            self.extension_page(cx);
        } else {
            self.request_extension_icons(cx);
        }
    }
    pub(super) fn request_extension_icons(&mut self, cx: &mut Context<Self>) {
        if !self.show_side || self.info.tab != Tab::Extensions {
            return;
        }
        if let Some(page) = &self.info.extensions {
            self.request_icons(page.rows.iter().map(|r| r.extension.clone()).collect(), cx);
        }
    }
    fn extension_page(&mut self, cx: &mut Context<Self>) {
        let Some(scope) = self.info.scope.clone() else {
            return;
        };
        let cursor = self.info.history.last().cloned().flatten();
        self.info.version += 1;
        let version = self.info.version;
        self.info.extensions = None;
        self.info.error = None;
        self.info.scroll = ScrollHandle::new();
        let service = self.service.clone();
        let task = cx.background_executor().spawn(async move {
            let data = service.comparison(&scope.comparison)?;
            file_extensions::list_extensions(
                &data,
                &scope.comparison,
                scope.node.as_deref(),
                scope.side,
                scope.metric,
                cursor.as_deref(),
            )
        });
        cx.spawn(async move |this, cx| {
            let page = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.info.version != version {
                    return;
                }
                match page {
                    Ok(page) => {
                        this.info.extensions = Some(page);
                        this.request_extension_icons(cx);
                    }
                    Err(e) => this.info.error = Some(message(e)),
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
    fn group_row(
        palette: &'static Palette,
        key: usize,
        name: &str,
        n: u64,
        (weight, total): (&str, i128),
        tint: u32,
        icon: Option<Div>,
    ) -> Stateful<Div> {
        col()
            .id(("stat", key))
            .flex_none()
            .gap_1()
            .py_1()
            .tooltip(palette.tip(format!("{name} · {} 个文件 · {weight} B", count(n))))
            .child(
                row()
                    .gap_1()
                    .child(div().size(px(7.)).rounded(px(1.)).bg(rgb(tint)))
                    .children(icon)
                    .child(label(name.to_owned(), palette.text).flex_1().truncate())
                    .child(number(count(n), palette.muted).text_size(px(12.)))
                    .child(number(amount(weight), palette.sub).w(px(85.)).text_right()),
            )
            .child(bar(palette, ratio(value(weight), total), tint))
    }
    fn categories(&self) -> Div {
        let palette = self.palette;
        let Some(categories) = &self.info.category else {
            return label("读取分类中…", palette.muted);
        };
        let before = self.side() == SnapshotSide::Before;
        let total = if before {
            &categories.before
        } else {
            &categories.after
        };
        let raw = metric_value(self.metric, &total.size, &total.allocated);
        col()
            .gap_1()
            .child(section(
                palette,
                &format!("全部文件 · {}    {}", self.side_caption(), amount(raw)),
            ))
            .children(categories.items.iter().enumerate().map(|(i, e)| {
                let (name, tint) = category_style(palette, &e.category);
                let v = if before { &e.before } else { &e.after };
                Self::group_row(
                    palette,
                    i,
                    name,
                    v.files,
                    (metric_value(self.metric, &v.size, &v.allocated), value(raw)),
                    tint,
                    None,
                )
            }))
            .children(
                categories
                    .warnings
                    .iter()
                    .map(|w| label(w.clone(), palette.muted)),
            )
    }
    fn extensions(&self, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        if let Some(e) = &self.info.error {
            return col().child(label(e.clone(), palette.loss)).child(
                palette
                    .button("retry-ext", "重试")
                    .on_click(cx.listener(|this, _, _, cx| this.extension_page(cx))),
            );
        }
        let Some(page) = &self.info.extensions else {
            return label("读取扩展名中…", palette.muted);
        };
        let scope = if self.selected.is_none() {
            "全部文件"
        } else {
            "所选项目"
        };
        let total = value(metric_value(
            self.metric,
            &page.total.size,
            &page.total.allocated,
        ));
        let mut out = col().gap_1().child(section(
            palette,
            &format!(
                "{scope} · {}    {} 种扩展名",
                self.side_caption(),
                count(page.total_extensions)
            ),
        ));
        if page.rows.is_empty() {
            return out.child(label("该侧没有文件", palette.sub));
        }
        let prev = self.info.history.len() > 1;
        let next = page.next_cursor.clone();
        if prev || next.is_some() {
            out = out.child(
                row()
                    .justify_between()
                    .when(prev, |d| {
                        d.child(palette.button("prev-ext", "上一页").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.info.history.pop();
                                this.extension_page(cx)
                            },
                        )))
                    })
                    .child(label(
                        format!("第 {} 页", self.info.history.len()),
                        palette.sub,
                    ))
                    .when_some(next, |d, cursor| {
                        d.child(palette.button("next-ext", "下一页").on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.info.history.push(Some(cursor.clone()));
                                this.extension_page(cx)
                            },
                        )))
                    }),
            );
        }
        out.child(
            row()
                .justify_between()
                .child(label("扩展名", palette.muted))
                .child(label("文件数             占用", palette.muted)),
        )
        .children(page.rows.iter().enumerate().map(|(i, e)| {
            let [r, g, b] = extension_color(&e.extension);
            Self::group_row(
                palette,
                i,
                if e.extension.is_empty() {
                    "无扩展名"
                } else {
                    &e.extension
                },
                e.files,
                (metric_value(self.metric, &e.size, &e.allocated), total),
                u32::from_be_bytes([0, r, g, b]),
                Some(self.icon(&e.extension)),
            )
        }))
        .children(
            page.warnings
                .iter()
                .map(|w| label(w.clone(), palette.muted)),
        )
    }
    fn selection(&self, s: &ComparisonSummary) -> Div {
        let palette = self.palette;
        let m = self.metric;
        let (name, before, after, scope) = if let Some(d) = &self.details {
            let side = |e: &Option<Entry>| {
                e.as_ref()
                    .map(|e| value(metric_value(m, &e.size, &e.allocated)))
            };
            (
                self.crumbs
                    .last()
                    .map(|(_, n)| n.as_str())
                    .unwrap_or("所选项目"),
                side(&d.before),
                side(&d.after),
                "选中项目 · 导出值",
            )
        } else {
            (
                "工作区",
                Some(total(m, &s.before)),
                Some(total(m, &s.after)),
                "全部导出根 · 导出值",
            )
        };
        let delta = after.unwrap_or_default() - before.unwrap_or_default();
        let (headline, tint) = match self.mode {
            ChartMode::Delta => (signed(delta), palette.delta(delta)),
            ChartMode::Before => (
                before.map(bytes).unwrap_or_else(|| "不存在".into()),
                palette.text,
            ),
            ChartMode::After => (
                after.map(bytes).unwrap_or_else(|| "不存在".into()),
                palette.text,
            ),
        };
        let mut hero = col()
            .flex_none()
            .p_4()
            .gap_2()
            .child(section(palette, scope))
            .child(
                row()
                    .gap_2()
                    .child(div().w(px(3.)).h(px(17.)).bg(rgb(palette.accent)))
                    .child(
                        label(name.to_owned(), palette.text)
                            .text_size(px(16.))
                            .truncate()
                            .flex_1(),
                    ),
            )
            .child(
                number(headline, tint)
                    .text_size(px(29.))
                    .line_height(px(36.))
                    .truncate(),
            );
        let max = before.max(after).unwrap_or_default();
        for (name, v, c) in [
            ("之前", before, palette.accent),
            ("之后", after, palette.gain),
        ] {
            hero = hero.child(
                col()
                    .gap_1()
                    .child(
                        row()
                            .justify_between()
                            .child(label(name, palette.muted))
                            .child(number(
                                v.map(bytes).unwrap_or_else(|| "不存在".into()),
                                palette.sub,
                            )),
                    )
                    .child(bar(palette, ratio(v.unwrap_or(0), max), c)),
            );
        }
        hero
    }
    pub(super) fn inspector(&self, s: &ComparisonSummary, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let tabs = row()
            .px_3()
            .gap_1()
            .pb_2()
            .flex_none()
            .border_b_1()
            .border_color(rgb(palette.edge))
            .children(
                [
                    (Tab::Details, "详情"),
                    (Tab::Categories, "分类"),
                    (Tab::Extensions, "扩展名"),
                ]
                .map(|(t, title)| {
                    palette
                        .toggle(title, title, self.info.tab == t)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_tab(t, cx)))
                }),
            );
        let content = match self.info.tab {
            Tab::Details => {
                if let Some(d) = &self.details {
                    col()
                        .gap_2()
                        .child(
                            palette
                                .button(
                                    "fields",
                                    if self.info.fields {
                                        "收起完整导出字段"
                                    } else {
                                        "完整导出字段"
                                    },
                                )
                                .bg(rgb(palette.hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.info.fields = !this.info.fields;
                                    cx.notify()
                                })),
                        )
                        .child(details(palette, d, self.info.fields))
                } else {
                    col()
                        .gap_4()
                        .child(self.root_buttons(s, cx))
                        .child(stats(palette, s))
                }
            }
            Tab::Categories => self.categories(),
            Tab::Extensions => self.extensions(cx),
        };
        col()
            .h_full()
            .bg(rgb(palette.panel))
            .border_l_1()
            .border_color(rgb(palette.edge))
            .child(self.selection(s))
            .child(tabs)
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("inspector")
                            .h_full()
                            .min_w_0()
                            .flex_1()
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .track_scroll(&self.info.scroll)
                            .text_size(px(12.))
                            .p_3()
                            .child(content),
                    )
                    .child(self.scrollbar(self.info.scroll.clone(), false, "inspector-v", cx)),
            )
    }
}

#[cfg(test)]
impl Inspector {
    pub(super) fn category_count(&self) -> Option<usize> {
        self.category.as_ref().map(|c| c.items.len())
    }
    pub(super) fn extension_page_size(&self) -> Option<usize> {
        self.extensions.as_ref().map(|p| p.rows.len())
    }
}
