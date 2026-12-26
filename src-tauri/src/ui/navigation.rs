use super::tree_model::LIMIT;
use super::*;
use wiztree_diff_lib::types::Result;
use wiztree_diff_lib::{diff, store::Comparison};

fn path_nodes(c: &Comparison, id: &str) -> Result<Vec<(String, String)>> {
    let mut node = diff::checked_node(c, id)?;
    let mut path = Vec::new();
    while node != 0 {
        path.push((format!("n{node}"), c.name(node).to_owned()));
        node = c.node(node).parent;
    }
    path.reverse();
    Ok(path)
}

fn locate(
    c: &Comparison,
    chain: Vec<String>,
    changed: bool,
    sort: ChildSort,
) -> Result<Vec<(String, LocatedChildPage)>> {
    let mut plan = Vec::new();
    let mut parent = String::new();
    let mut budget = LIMIT;
    let len = chain.len();
    for (index, id) in chain.into_iter().enumerate() {
        let mut page = diff::locate_child_page(
            c,
            &c.summary.comparison_id,
            (!parent.is_empty()).then_some(parent.as_str()),
            &id,
            changed,
            sort,
        )?
        .ok_or_else(|| ApiError::new("NOT_VISIBLE", "目标已不在当前目录树范围内"))?;
        // Leave room for the rest of a deep chain even when every parent is very wide.
        if page.rows.len() + len - index - 1 > budget {
            if budget == 0 {
                return Err(ApiError::new("TREE_DEPTH", "路径层级超过目录树缓存容量"));
            }
            let pos = page
                .rows
                .iter()
                .position(|r| r.node_id == id)
                .expect("located target");
            page.start += pos as u64;
            page.rows = vec![page.rows.swap_remove(pos)];
            page.next_cursor = None;
        }
        budget -= page.rows.len();
        plan.push((parent, page));
        parent = id;
    }
    Ok(plan)
}

impl Workspace {
    pub(super) fn select(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.tree.navigation += 1;
        self.tree_target = None;
        self.crumbs.clear();
        self.details = None;
        if let Some(id) = &id {
            let result = self
                .service
                .comparison(self.id())
                .and_then(|c| Ok((path_nodes(&c, id)?, diff::get_details(&c, id)?)));
            match result {
                Ok((chain, details)) => {
                    self.crumbs = chain;
                    self.details = Some(details)
                }
                Err(e) => {
                    self.notice = Some(message(e));
                    self.selected = None;
                    cx.notify();
                    return;
                }
            }
        }
        self.selected = id;
        self.refresh_inspector(cx);
        cx.notify()
    }

    pub(super) fn reveal(
        &mut self,
        id: String,
        expand: bool,
        changed: bool,
        cx: &mut Context<Self>,
    ) {
        if !changed && self.tree.changed {
            self.tree.changed = false;
            self.tree.reset(false);
        }
        self.select(Some(id.clone()), cx);
        self.tree_target = Some((id, expand));
        self.refresh_tree(cx)
    }
    fn scroll_to(&mut self, id: &str, expand: bool, cx: &mut Context<Self>) {
        if let Some(i) = self.tree.index(id) {
            self.tree.scroll.scroll_to_item(i, ScrollStrategy::Center);
            if expand && !self.tree.open.contains_key(id) {
                self.load_branch(id.to_owned(), true, cx)
            }
        }
        cx.notify()
    }
    pub(super) fn refresh_tree(&mut self, cx: &mut Context<Self>) {
        if !self.confirmed {
            return;
        }
        if self.tree.sort.metric != self.metric {
            self.tree.sort.metric = self.metric;
            if matches!(
                self.tree.sort.by,
                ChildSortBy::Before | ChildSortBy::After | ChildSortBy::Delta
            ) {
                self.reload_order();
            }
        }
        if !self.show_tree {
            return;
        }
        if let Some((id, expand)) = self.tree_target.take() {
            if self.tree.index(&id).is_some() {
                self.scroll_to(&id, expand, cx);
                return;
            }
            let chain = self
                .crumbs
                .iter()
                .map(|(key, _)| key.clone())
                .collect::<Vec<_>>();
            if chain.is_empty() {
                return;
            }
            let service = self.service.clone();
            let comparison = self.id().to_owned();
            let epoch = self.tree.navigation;
            let (sort, changed) = (self.tree.sort, self.tree.changed);
            let worker = cx.background_executor().spawn(async move {
                let c = service.comparison(&comparison)?;
                locate(&c, chain, changed, sort)
            });
            cx.spawn(async move |this, cx| {
                let result = worker.await;
                let _ = this.update(cx, |this, cx| {
                    if this.tree.navigation != epoch || this.selected.as_ref() != Some(&id) {
                        return;
                    }
                    match result {
                        Ok(pages) => {
                            this.tree.merge(pages);
                            this.tree.trim("", Some(&id));
                            this.tree.flatten();
                            this.scroll_to(&id, expand, cx);
                            this.restore_branches(cx);
                        }
                        Err(e) => {
                            this.tree.hint = Some(message(e));
                            cx.notify()
                        }
                    }
                });
            })
            .detach();
        }
        if !self.tree.open.contains_key("") {
            self.load_branch(String::new(), true, cx)
        }
    }
    pub(super) fn load_branch(&mut self, parent: String, first: bool, cx: &mut Context<Self>) {
        let Some((serial, cursor)) = self.tree.start(&parent, first) else {
            return;
        };
        let comparison = self.id().to_owned();
        let service = self.service.clone();
        let (sort, changed) = (self.tree.sort, self.tree.changed);
        let target = parent.clone();
        let worker = cx.background_executor().spawn(async move {
            let c = service.comparison(&comparison)?;
            diff::list_children(
                &c,
                &comparison,
                (!target.is_empty()).then_some(target.as_str()),
                changed,
                sort,
                cursor.as_deref(),
            )
        });
        cx.spawn(async move |this, cx| {
            let page = worker.await.map_err(message);
            let _ = this.update(cx, |this, cx| {
                let tree = &mut this.tree;
                if !tree.finish(&parent, serial, page) {
                    return;
                }
                let top =
                    (-f32::from(tree.scroll.0.borrow().base_handle.offset().y) / 28.) as usize;
                let anchor = tree
                    .lines
                    .get(top)
                    .and_then(|l| l.node())
                    .map(|n| n.node_id.clone());
                tree.trim(&parent, this.selected.as_deref());
                tree.flatten();
                if let Some(index) = anchor.and_then(|id| tree.index(&id)).filter(|&i| i != top) {
                    tree.scroll
                        .scroll_to_item_strict(index, ScrollStrategy::Top);
                }
                this.restore_branches(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify()
    }
    fn restore_branches(&mut self, cx: &mut Context<Self>) {
        if self.tree.restore.is_empty() {
            return;
        }
        let ids = self
            .tree
            .lines
            .iter()
            .filter_map(|l| l.node())
            .filter(|r| self.tree.restore.contains(&r.node_id))
            .map(|r| r.node_id.clone())
            .collect::<Vec<_>>();
        for id in ids {
            self.tree.restore.remove(&id);
            if !self.tree.open.contains_key(&id) {
                self.load_branch(id, true, cx)
            }
        }
    }
    pub(super) fn toggle_branch(&mut self, id: String, cx: &mut Context<Self>) {
        if self.tree.open.contains_key(&id) {
            self.tree.close(&id);
            cx.notify();
        } else {
            self.load_branch(id, true, cx)
        }
    }
    pub(super) fn change_filter(&mut self, cx: &mut Context<Self>) {
        self.tree.changed = !self.tree.changed;
        self.tree.reset(false);
        self.select(None, cx);
        self.refresh_tree(cx);
    }
    fn reload_order(&mut self) {
        self.tree.reset(true);
        self.tree_target = self.selected.clone().map(|id| (id, false));
    }
    pub(super) fn sort(&mut self, by: ChildSortBy, cx: &mut Context<Self>) {
        let dir = if self.tree.sort.by == by {
            if self.tree.sort.direction == SortDirection::Desc {
                SortDirection::Asc
            } else {
                SortDirection::Desc
            }
        } else if matches!(
            by,
            ChildSortBy::Before | ChildSortBy::After | ChildSortBy::Delta
        ) {
            SortDirection::Desc
        } else {
            SortDirection::Asc
        };
        self.tree.sort = ChildSort {
            by,
            direction: dir,
            metric: self.metric,
        };
        self.reload_order();
        self.refresh_tree(cx);
    }
    pub(super) fn breadcrumb(&self, cx: &Context<Self>) -> Div {
        let palette = self.palette;
        let mut trail = row().gap_1().flex_1().min_w_0().overflow_hidden().child(
            palette
                .button("home", "工作区")
                .px_1()
                .on_click(cx.listener(|this, _, _, cx| this.select(None, cx))),
        );
        let len = self.crumbs.len();
        if len > 3 {
            trail = trail.child(label("…", palette.muted))
        }
        for (i, (id, name)) in self.crumbs.iter().enumerate().skip(len.saturating_sub(3)) {
            let key = id.clone();
            let expand = i + 1 < len
                || self.details.as_ref().is_some_and(|d| {
                    [&d.before, &d.after]
                        .into_iter()
                        .flatten()
                        .any(|e| e.kind == "directory")
                });
            trail = trail.child(label("›", palette.muted)).child(
                palette
                    .button(("crumb", i), name.clone())
                    .px_1()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .tooltip(palette.tip(name.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reveal(key.clone(), expand, true, cx)
                    })),
            );
        }
        trail
    }
}
