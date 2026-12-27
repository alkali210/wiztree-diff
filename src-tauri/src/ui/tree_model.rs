//! Paged tree state. A load belongs to one expanded branch, not to the selected row.
use super::{ChildCursor, ChildPage, ChildRow, ChildSort, NodeId, PAGE_SIZE, WORKSPACE};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
};

pub const LIMIT: usize = 10_000;
struct Load {
    serial: u64,
    first: bool,
    replace: bool,
}

#[derive(Default)]
pub struct Branch {
    rows: BTreeMap<usize, Rc<ChildRow>>,
    next: Option<ChildCursor>,
    // Position after the last page even if some rows have since been evicted.
    end: usize,
    pending: Option<Load>,
    error: Option<(String, bool)>,
}
impl Branch {
    fn insert(&mut self, start: usize, rows: Vec<ChildRow>, next: Option<ChildCursor>) {
        let end = start + rows.len();
        if self.end <= end {
            self.end = end;
            self.next = next;
        }
        self.rows
            .extend((start..).zip(rows.into_iter().map(Rc::new)));
    }
}
#[derive(Clone)]
pub enum Line {
    Node(Rc<ChildRow>, usize),
    Action {
        parent: NodeId,
        text: String,
        first: bool,
        enabled: bool,
    },
}
impl Line {
    pub fn node(&self) -> Option<&ChildRow> {
        match self {
            Self::Node(n, _) => Some(n),
            _ => None,
        }
    }
}
#[derive(Default)]
pub struct Tree {
    pub sort: ChildSort,
    pub changed: bool,
    pub lines: Vec<Line>,
    pub open: HashMap<NodeId, Branch>,
    serial: u64,
    pub navigation: u64,
    pub scroll: gpui::UniformListScrollHandle,
    pub horizontal: gpui::ScrollHandle,
    pub restore: HashSet<NodeId>,
    pub hint: Option<String>,
}
impl Tree {
    pub fn reset(&mut self, keep_folders: bool) {
        self.navigation += 1;
        if keep_folders {
            let mut restore: HashSet<_> = self
                .open
                .keys()
                .copied()
                .filter(|&k| k != WORKSPACE)
                .collect();
            for key in self.restore.drain() {
                if restore.len() == LIMIT {
                    break;
                }
                restore.insert(key);
            }
            self.restore = restore;
        } else {
            self.restore.clear()
        }
        self.lines.clear();
        self.open.clear();
        self.hint = None;
        self.scroll = gpui::UniformListScrollHandle::new();
    }
    pub fn index(&self, id: NodeId) -> Option<usize> {
        self.lines
            .iter()
            .position(|l| l.node().is_some_and(|r| r.node_id == id))
    }
    pub fn close(&mut self, id: NodeId) {
        self.navigation += 1;
        self.remove_branch(id);
        self.flatten();
    }
    fn remove_branch(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(parent) = stack.pop() {
            self.restore.remove(&parent);
            if let Some(branch) = self.open.remove(&parent) {
                stack.extend(
                    branch
                        .rows
                        .values()
                        .filter(|r| self.open.contains_key(&r.node_id))
                        .map(|r| r.node_id),
                );
            }
        }
    }
    pub fn start(&mut self, id: NodeId, first: bool) -> Option<(u64, Option<ChildCursor>)> {
        let branch = self.open.entry(id).or_default();
        if branch.pending.is_some() {
            return None;
        }
        if !first && branch.next.is_none() {
            return None;
        }
        self.serial += 1;
        let replace = first && branch.end > 0;
        if replace {
            self.navigation += 1;
        }
        branch.pending = Some(Load {
            serial: self.serial,
            first,
            replace,
        });
        branch.error = None;
        let cursor = if first { None } else { branch.next.clone() };
        self.flatten();
        Some((self.serial, cursor))
    }
    pub fn finish(&mut self, id: NodeId, serial: u64, result: Result<ChildPage, String>) -> bool {
        let Some(branch) = self.open.get_mut(&id) else {
            return false;
        };
        if branch
            .pending
            .as_ref()
            .is_none_or(|load| load.serial != serial)
        {
            return false;
        }
        let load = branch.pending.take().unwrap();
        match result {
            Ok(page) => {
                let mut old = Vec::new();
                if load.replace {
                    old = branch
                        .rows
                        .values()
                        .filter(|r| r.expandable)
                        .map(|r| r.node_id)
                        .collect();
                    branch.rows.clear();
                    branch.end = 0;
                }
                branch.insert(page.start, page.rows, page.next_cursor);
                if !old.is_empty() {
                    let retained: HashSet<_> = branch.rows.values().map(|r| r.node_id).collect();
                    for k in old {
                        if !retained.contains(&k) {
                            self.remove_branch(k);
                        }
                    }
                }
            }
            Err(e) => branch.error = Some((e, load.first)),
        }
        true
    }
    pub fn merge(&mut self, plan: Vec<(NodeId, ChildPage)>) {
        for (parent, page) in plan {
            let b = self.open.entry(parent).or_default();
            b.error = None;
            // A concurrent forward page still belongs at its original rank. A first
            // page started before this reveal must not remove the revealed row.
            if let Some(load) = &mut b.pending {
                load.replace = false;
            }
            b.insert(page.start, page.rows, page.next_cursor);
        }
    }

    /// Protect the current selection, the newly loaded page and their ancestors.
    /// Release oldest rows with no expanded descendants before collapsing a branch.
    pub fn trim(&mut self, parent: NodeId, target: Option<NodeId>) {
        let n: usize = self.open.values().map(|b| b.rows.len()).sum();
        if n <= LIMIT {
            return;
        }
        let mut needed = HashSet::new();
        let mut parents = HashMap::new();
        for (p, b) in &self.open {
            for r in b.rows.values() {
                if self.open.contains_key(&r.node_id) || Some(r.node_id) == target {
                    parents.insert(r.node_id, *p);
                }
            }
        }
        // A path can be as deep as the cache itself. Prefer the selected chain;
        // never keep a partial chain whose parent will be removed.
        for id in target.into_iter().chain([parent]) {
            let mut chain = Vec::new();
            let mut node = id;
            while node != WORKSPACE && !needed.contains(&node) {
                chain.push(node);
                let Some(&p) = parents.get(&node) else { break };
                node = p;
            }
            if needed.len() + chain.len() <= LIMIT {
                needed.extend(chain);
            }
        }
        if parent == WORKSPACE || needed.contains(&parent) {
            if let Some(b) = self.open.get(&parent) {
                for r in b.rows.values().rev().take(PAGE_SIZE) {
                    if needed.len() >= LIMIT {
                        break;
                    }
                    needed.insert(r.node_id);
                }
            }
        }
        let mut remove = n - LIMIT;
        let mut closed = Vec::new();
        let expanded: HashSet<_> = self.open.keys().copied().collect();
        for allow_collapse in [false, true] {
            for b in self.open.values_mut() {
                b.rows.retain(|_, r| {
                    if remove == 0 || needed.contains(&r.node_id) {
                        return true;
                    }
                    if expanded.contains(&r.node_id) {
                        if !allow_collapse {
                            return true;
                        }
                        closed.push(r.node_id);
                    }
                    remove -= 1;
                    false
                });
                if remove == 0 {
                    break;
                }
            }
            if remove == 0 {
                break;
            }
        }
        for id in closed {
            self.remove_branch(id);
        }
        self.hint = Some("已回收部分行，可从首页重载".into());
    }

    pub fn flatten(&mut self) {
        self.lines.clear();
        enum Step<'a> {
            Branch(NodeId, usize),
            Row(&'a Rc<ChildRow>, usize),
            Action(Line),
        }
        let mut stack = vec![Step::Branch(WORKSPACE, 0)];
        while let Some(step) = stack.pop() {
            match step {
                Step::Action(l) => self.lines.push(l),
                Step::Row(row, depth) => {
                    self.lines.push(Line::Node(row.clone(), depth));
                    if self.open.contains_key(&row.node_id) {
                        stack.push(Step::Branch(row.node_id, depth + 1))
                    }
                }
                Step::Branch(id, depth) => {
                    let Some(b) = self.open.get(&id) else {
                        continue;
                    };
                    let action = |text: String, first, enabled| {
                        Step::Action(Line::Action {
                            parent: id,
                            text,
                            first,
                            enabled,
                        })
                    };
                    if b.pending.is_some() {
                        stack.push(action("正在读取…".into(), false, false))
                    } else if let Some((e, first)) = &b.error {
                        stack.push(action(format!("重试 · {e}"), *first, true))
                    } else if b.next.is_some() {
                        stack.push(action("加载更多  ↓".into(), false, true))
                    } else if b.end == 0 {
                        stack.push(action("无匹配项目".into(), false, false))
                    }
                    for row in b.rows.values().rev() {
                        stack.push(Step::Row(row, depth))
                    }
                    if b.end != b.rows.len() {
                        stack.push(action("从首页重载".into(), true, b.pending.is_none()))
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiztree_diff_lib::types::Status;
    fn row(n: usize) -> ChildRow {
        ChildRow {
            node_id: n as NodeId,
            name: n.to_string(),
            expandable: true,
            status: Status::Modified,
            has_changes: true,
            changed_descendant_count: 0,
            child_count: 0,
            before: None,
            after: None,
            size_delta: 1,
            allocated_delta: 0,
        }
    }
    fn boundary(rank: usize) -> ChildCursor {
        ChildCursor {
            comparison: "tree".into(),
            parent: None,
            changes_only: false,
            sort: ChildSort::default(),
            rank,
            node: (rank + 1) as NodeId,
        }
    }
    fn page(start: usize, n: usize) -> ChildPage {
        ChildPage {
            start: start - 1,
            rows: (start..start + n).map(row).collect(),
            next_cursor: Some(boundary(start + n - 1)),
            total_children: 12_000,
        }
    }
    fn only_child(id: usize) -> ChildPage {
        ChildPage {
            start: 0,
            rows: vec![row(id)],
            next_cursor: None,
            total_children: 1,
        }
    }
    fn apply(t: &mut Tree, p: NodeId, start: usize, n: usize) {
        let first = start == 1 || !t.open.contains_key(&p);
        let (seq, _) = t.start(p, first).unwrap();
        assert!(t.finish(p, seq, Ok(page(start, n))));
        t.trim(p, None);
        t.flatten();
    }
    #[test]
    fn concurrent_loads_are_per_folder_and_closing_invalidates_only_that_folder() {
        let mut t = Tree::default();
        apply(&mut t, WORKSPACE, 1, 2);
        let (first, _) = t.start(1, true).unwrap();
        let (other, _) = t.start(2, true).unwrap();
        t.close(1);
        let (new, _) = t.start(1, true).unwrap();
        assert!(t.finish(2, other, Ok(only_child(5))));
        assert!(!t.finish(1, first, Ok(only_child(3))));
        assert!(t.finish(1, new, Ok(only_child(4))));
        t.flatten();
        assert_eq!(t.index(3), None);
        assert_eq!(t.index(4), Some(1));
        assert!(t.index(5).unwrap() > t.index(2).unwrap());
        t.close(1);
        assert_eq!(t.index(5), Some(2));
    }
    #[test]
    fn filter_or_new_comparison_invalidates_in_flight_even_if_keys_repeat() {
        let mut t = Tree::default();
        let (old, _) = t.start(WORKSPACE, true).unwrap();
        t.reset(false);
        apply(&mut t, WORKSPACE, 1, 1);
        assert!(!t.finish(WORKSPACE, old, Ok(page(10, 2))));
        assert!(t.index(1).is_some());
    }
    #[test]
    fn tail_jump_allows_first_then_forward_again() {
        let mut t = Tree::default();
        apply(&mut t, WORKSPACE, 1, 200);
        t.merge(vec![(
            WORKSPACE,
            ChildPage {
                start: 1000,
                rows: vec![row(1001)],
                next_cursor: None,
                total_children: 1001,
            },
        )]);
        t.flatten();
        assert!(t.index(1001).is_some());
        assert!(matches!(
            t.lines.first(),
            Some(Line::Action { first: true, .. })
        ));
        apply(&mut t, WORKSPACE, 1, 200);
        let (_, cursor) = t.start(WORKSPACE, false).unwrap();
        assert_eq!(cursor, Some(boundary(200)));
    }
    #[test]
    fn cache_eviction_preserves_forward_paging_and_current_ancestors() {
        let mut t = Tree::default();
        for start in (1..=10_600).step_by(200) {
            apply(&mut t, WORKSPACE, start, 200);
        }
        assert_eq!(t.open[&WORKSPACE].rows.len(), LIMIT);
        assert!(t.index(10600).is_some());
        assert!(t.index(1).is_none());
        let (id, cursor) = t.start(WORKSPACE, false).unwrap();
        assert_eq!(cursor, Some(boundary(10600)));
        assert!(t.finish(WORKSPACE, id, Ok(page(10601, 200))));
        t.trim(WORKSPACE, Some(601));
        t.flatten();
        assert!(t.index(601).is_some());
        assert!(t.index(10800).is_some());
        assert_eq!(t.open[&WORKSPACE].rows.len(), LIMIT);
    }

    #[test]
    fn reveal_and_next_page_merge_by_rank_in_either_order() {
        for reveal_first in [true, false] {
            let mut t = Tree::default();
            apply(&mut t, WORKSPACE, 1, 200);
            let (id, _) = t.start(WORKSPACE, false).unwrap();
            let reveal = |t: &mut Tree| {
                t.merge(vec![(
                    WORKSPACE,
                    ChildPage {
                        start: 800,
                        rows: vec![row(801)],
                        next_cursor: Some(boundary(801)),
                        total_children: 1200,
                    },
                )])
            };
            if reveal_first {
                reveal(&mut t);
            }
            assert!(t.finish(WORKSPACE, id, Ok(page(201, 200))));
            if !reveal_first {
                reveal(&mut t);
            }
            t.flatten();
            assert_eq!(t.open[&WORKSPACE].rows[&200].node_id, 201);
            assert_eq!(t.open[&WORKSPACE].rows[&800].node_id, 801);
            assert_eq!(t.start(WORKSPACE, false).unwrap().1, Some(boundary(801)));
        }
    }
    #[test]
    fn a_reload_requested_before_reveal_cannot_unselect_its_target() {
        let mut t = Tree::default();
        apply(&mut t, WORKSPACE, 1, 200);
        let (id, _) = t.start(WORKSPACE, true).unwrap();
        t.merge(vec![(
            WORKSPACE,
            ChildPage {
                start: 600,
                rows: vec![row(601)],
                next_cursor: None,
                total_children: 601,
            },
        )]);
        assert!(t.finish(WORKSPACE, id, Ok(page(1, 200))));
        t.flatten();
        assert!(t.index(601).is_some());
        assert!(t.start(WORKSPACE, false).is_none());
    }
    #[test]
    fn even_deep_expansion_cannot_exceed_budget() {
        let mut t = Tree::default();
        let mut parent = WORKSPACE;
        for i in 1..=LIMIT + 2 {
            let mut b = Branch::default();
            b.insert(0, vec![row(i)], None);
            t.open.insert(parent, b);
            parent = i as NodeId;
        }
        t.trim(parent, Some(9999));
        t.flatten();
        assert_eq!(t.index(9999), Some(9998));
        assert!(t.open.values().map(|b| b.rows.len()).sum::<usize>() <= LIMIT);
    }
}
