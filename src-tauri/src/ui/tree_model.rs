//! Paged tree state. A load belongs to one expanded branch, not to the selected row.
use super::{ChildPage, ChildRow, ChildSort, LocatedChildPage};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
};

pub const LIMIT: usize = 10_000;
struct Load {
    serial: u64,
    start: usize,
    replace: bool,
}

#[derive(Default)]
pub struct Branch {
    rows: BTreeMap<usize, Rc<ChildRow>>,
    next: Option<String>,
    // Position after the last page even if some rows have since been evicted.
    end: usize,
    pending: Option<Load>,
    error: Option<(String, bool)>,
}
impl Branch {
    fn insert(&mut self, start: usize, rows: Vec<ChildRow>, next: Option<String>) {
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
        parent: String,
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
    pub open: HashMap<String, Branch>,
    serial: u64,
    pub navigation: u64,
    pub scroll: gpui::UniformListScrollHandle,
    pub horizontal: gpui::ScrollHandle,
    pub restore: HashSet<String>,
    pub hint: Option<String>,
}
impl Tree {
    pub fn reset(&mut self, keep_folders: bool) {
        self.navigation += 1;
        if keep_folders {
            let mut restore: HashSet<_> = self
                .open
                .keys()
                .filter(|k| !k.is_empty())
                .cloned()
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
    pub fn index(&self, id: &str) -> Option<usize> {
        self.lines
            .iter()
            .position(|l| l.node().is_some_and(|r| r.node_id == id))
    }
    pub fn close(&mut self, id: &str) {
        self.navigation += 1;
        self.remove_branch(id);
        self.flatten();
    }
    fn remove_branch(&mut self, id: &str) {
        let mut stack = vec![id.to_owned()];
        while let Some(parent) = stack.pop() {
            self.restore.remove(&parent);
            if let Some(branch) = self.open.remove(&parent) {
                stack.extend(
                    branch
                        .rows
                        .values()
                        .filter(|r| self.open.contains_key(&r.node_id))
                        .map(|r| r.node_id.clone()),
                );
            }
        }
    }
    pub fn start(&mut self, id: &str, first: bool) -> Option<(u64, Option<String>)> {
        let branch = self.open.entry(id.into()).or_default();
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
            start: if first { 0 } else { branch.end },
            replace,
        });
        branch.error = None;
        let cursor = if first { None } else { branch.next.clone() };
        self.flatten();
        Some((self.serial, cursor))
    }
    pub fn finish(&mut self, id: &str, serial: u64, result: Result<ChildPage, String>) -> bool {
        let Some(branch) = self.open.get_mut(id) else {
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
                        .map(|r| r.node_id.clone())
                        .collect();
                    branch.rows.clear();
                    branch.end = 0;
                }
                branch.insert(load.start, page.rows, page.next_cursor);
                if !old.is_empty() {
                    let retained: HashSet<_> =
                        branch.rows.values().map(|r| r.node_id.clone()).collect();
                    for k in old {
                        if !retained.contains(&k) {
                            self.remove_branch(&k);
                        }
                    }
                }
            }
            Err(e) => branch.error = Some((e, load.start == 0)),
        }
        true
    }
    pub fn merge(&mut self, plan: Vec<(String, LocatedChildPage)>) {
        for (parent, page) in plan {
            let b = self.open.entry(parent).or_default();
            b.error = None;
            // A concurrent forward page still belongs at its original rank. A first
            // page started before this reveal must not remove the revealed row.
            if let Some(load) = &mut b.pending {
                load.replace = false;
            }
            b.insert(page.start as usize, page.rows, page.next_cursor);
        }
    }

    /// Protect the current selection, the newly loaded page and their ancestors.
    /// Release oldest rows with no expanded descendants before collapsing a branch.
    pub fn trim(&mut self, parent: &str, target: Option<&str>) {
        let n: usize = self.open.values().map(|b| b.rows.len()).sum();
        if n <= LIMIT {
            return;
        }
        let mut needed = HashSet::new();
        let mut parents = HashMap::new();
        for (p, b) in &self.open {
            for r in b.rows.values() {
                if self.open.contains_key(&r.node_id) || Some(r.node_id.as_str()) == target {
                    parents.insert(r.node_id.clone(), p.clone());
                }
            }
        }
        // A path can be as deep as the cache itself. Prefer the selected chain;
        // never keep a partial chain whose parent will be removed.
        for id in target.into_iter().chain([parent]) {
            let mut chain = Vec::new();
            let mut node = id;
            while !node.is_empty() && !needed.contains(node) {
                chain.push(node.to_owned());
                let Some(p) = parents.get(node) else { break };
                node = p;
            }
            if needed.len() + chain.len() <= LIMIT {
                needed.extend(chain);
            }
        }
        if parent.is_empty() || needed.contains(parent) {
            if let Some(b) = self.open.get(parent) {
                for r in b.rows.values().rev().take(200) {
                    if needed.len() >= LIMIT {
                        break;
                    }
                    needed.insert(r.node_id.clone());
                }
            }
        }
        let mut remove = n - LIMIT;
        let mut closed = Vec::new();
        let expanded: HashSet<_> = self.open.keys().cloned().collect();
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
                        closed.push(r.node_id.clone());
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
            self.remove_branch(&id);
        }
        self.hint = Some("已回收部分行，可从首页重载".into());
    }

    pub fn flatten(&mut self) {
        self.lines.clear();
        enum Step<'a> {
            Branch(&'a str, usize),
            Row(&'a Rc<ChildRow>, usize),
            Action(Line),
        }
        let mut stack = vec![Step::Branch("", 0)];
        while let Some(step) = stack.pop() {
            match step {
                Step::Action(l) => self.lines.push(l),
                Step::Row(row, depth) => {
                    self.lines.push(Line::Node(row.clone(), depth));
                    if self.open.contains_key(&row.node_id) {
                        stack.push(Step::Branch(&row.node_id, depth + 1))
                    }
                }
                Step::Branch(id, depth) => {
                    let Some(b) = self.open.get(id) else { continue };
                    let action = |text: String, first, enabled| {
                        Step::Action(Line::Action {
                            parent: id.into(),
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
            node_id: format!("n{n}"),
            name: n.to_string(),
            expandable: true,
            status: Status::Modified,
            has_changes: true,
            changed_descendant_count: 0,
            child_count: 0,
            before: None,
            after: None,
            size_delta: "1".into(),
            allocated_delta: "0".into(),
        }
    }
    fn page(start: usize, n: usize) -> ChildPage {
        ChildPage {
            rows: (start..start + n).map(row).collect(),
            next_cursor: Some((start + n).to_string()),
            total_children: 12_000,
        }
    }
    fn apply(t: &mut Tree, p: &str, start: usize, n: usize) {
        let first = start == 1 || !t.open.contains_key(p);
        let (seq, _) = t.start(p, first).unwrap();
        assert!(t.finish(p, seq, Ok(page(start, n))));
        t.trim(p, None);
        t.flatten();
    }
    #[test]
    fn concurrent_loads_are_per_folder_and_closing_invalidates_only_that_folder() {
        let mut t = Tree::default();
        apply(&mut t, "", 1, 2);
        let (first, _) = t.start("n1", true).unwrap();
        let (other, _) = t.start("n2", true).unwrap();
        t.close("n1");
        let (new, _) = t.start("n1", true).unwrap();
        assert!(t.finish("n2", other, Ok(page(5, 1))));
        assert!(!t.finish("n1", first, Ok(page(3, 1))));
        assert!(t.finish("n1", new, Ok(page(4, 1))));
        t.flatten();
        assert_eq!(t.index("n3"), None);
        assert_eq!(t.index("n4"), Some(1));
        assert!(t.index("n5").unwrap() > t.index("n2").unwrap());
        t.close("n1");
        assert_eq!(t.index("n5"), Some(2));
    }
    #[test]
    fn filter_or_new_comparison_invalidates_in_flight_even_if_keys_repeat() {
        let mut t = Tree::default();
        let (old, _) = t.start("", true).unwrap();
        t.reset(false);
        apply(&mut t, "", 1, 1);
        assert!(!t.finish("", old, Ok(page(10, 2))));
        assert!(t.index("n1").is_some());
    }
    #[test]
    fn tail_jump_allows_first_then_forward_again() {
        let mut t = Tree::default();
        apply(&mut t, "", 1, 200);
        t.merge(vec![(
            "".into(),
            LocatedChildPage {
                start: 1000,
                rows: vec![row(1001)],
                next_cursor: None,
                total_children: 1001,
            },
        )]);
        t.flatten();
        assert!(t.index("n1001").is_some());
        assert!(matches!(
            t.lines.first(),
            Some(Line::Action { first: true, .. })
        ));
        apply(&mut t, "", 1, 200);
        let (_, cursor) = t.start("", false).unwrap();
        assert_eq!(cursor.as_deref(), Some("201"));
    }
    #[test]
    fn cache_eviction_preserves_forward_paging_and_current_ancestors() {
        let mut t = Tree::default();
        for start in (1..=10_600).step_by(200) {
            apply(&mut t, "", start, 200);
        }
        assert_eq!(t.open[""].rows.len(), LIMIT);
        assert!(t.index("n10600").is_some());
        assert!(t.index("n1").is_none());
        let (id, cursor) = t.start("", false).unwrap();
        assert_eq!(cursor.as_deref(), Some("10601"));
        assert!(t.finish("", id, Ok(page(10601, 200))));
        t.trim("", Some("n601"));
        t.flatten();
        assert!(t.index("n601").is_some());
        assert!(t.index("n10800").is_some());
        assert_eq!(t.open[""].rows.len(), LIMIT);
    }

    #[test]
    fn reveal_and_next_page_merge_by_rank_in_either_order() {
        for reveal_first in [true, false] {
            let mut t = Tree::default();
            apply(&mut t, "", 1, 200);
            let (id, _) = t.start("", false).unwrap();
            let reveal = |t: &mut Tree| {
                t.merge(vec![(
                    "".into(),
                    LocatedChildPage {
                        start: 800,
                        rows: vec![row(801)],
                        next_cursor: Some("802".into()),
                        total_children: 1200,
                    },
                )])
            };
            if reveal_first {
                reveal(&mut t);
            }
            assert!(t.finish("", id, Ok(page(201, 200))));
            if !reveal_first {
                reveal(&mut t);
            }
            t.flatten();
            assert_eq!(t.open[""].rows[&200].node_id, "n201");
            assert_eq!(t.open[""].rows[&800].node_id, "n801");
            assert_eq!(t.start("", false).unwrap().1.as_deref(), Some("802"));
        }
    }
    #[test]
    fn a_reload_requested_before_reveal_cannot_unselect_its_target() {
        let mut t = Tree::default();
        apply(&mut t, "", 1, 200);
        let (id, _) = t.start("", true).unwrap();
        t.merge(vec![(
            "".into(),
            LocatedChildPage {
                start: 600,
                rows: vec![row(601)],
                next_cursor: None,
                total_children: 601,
            },
        )]);
        assert!(t.finish("", id, Ok(page(1, 200))));
        t.flatten();
        assert!(t.index("n601").is_some());
        assert!(t.start("", false).is_none());
    }
    #[test]
    fn even_deep_expansion_cannot_exceed_budget() {
        let mut t = Tree::default();
        let mut parent = String::new();
        for i in 1..=LIMIT + 2 {
            let mut b = Branch::default();
            b.insert(0, vec![row(i)], None);
            t.open.insert(parent, b);
            parent = format!("n{i}");
        }
        t.trim(&parent, Some("n9999"));
        t.flatten();
        assert_eq!(t.index("n9999"), Some(9998));
        assert!(t.open.values().map(|b| b.rows.len()).sum::<usize>() <= LIMIT);
    }
}
