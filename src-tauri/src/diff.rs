use crate::{store::Comparison, types::*};
use std::cmp::Ordering;

fn parent_number(comparison: &Comparison, parent: Option<NodeId>) -> Result<NodeId> {
    let Some(node) = parent else {
        return Ok(0);
    };
    comparison.check_node(node)?;
    if !comparison.node(node).expandable {
        return Err(ApiError::new("INVALID_PARENT", "文件节点不能展开"));
    }
    Ok(node)
}

fn side(comparison: &Comparison, id: NodeId, index: usize) -> Option<SideValue> {
    comparison.entry(id, index).map(|entry| SideValue {
        kind: entry.kind,
        size: entry.size,
        allocated: entry.allocated,
        modified: comparison.entry_field(entry, 0).map(str::to_owned),
        attributes: comparison.entry_field(entry, 1).map(str::to_owned),
    })
}
fn deltas(comparison: &Comparison, id: NodeId) -> (i128, i128) {
    (
        metric_delta(comparison, id, Metric::Size),
        metric_delta(comparison, id, Metric::Allocated),
    )
}
fn child(comparison: &Comparison, id: NodeId) -> ChildRow {
    let node = comparison.node(id);
    let (size_delta, allocated_delta) = deltas(comparison, id);
    ChildRow {
        node_id: id,
        name: comparison.name(id).into(),
        expandable: node.expandable,
        status: node.status,
        has_changes: node.has_changes,
        changed_descendant_count: node.changed_descendant_count as u64,
        child_count: comparison.children(id).len() as u64,
        before: side(comparison, id, 0),
        after: side(comparison, id, 1),
        size_delta,
        allocated_delta,
    }
}
fn invalid_cursor() -> ApiError {
    ApiError::new("INVALID_CURSOR", "分页游标范围或排序键无效")
}

// Pages refer to immutable, ordered node slices. The boundary node validates
// the position without retaining a copy of a root's potentially long path.
fn check_boundary(nodes: &[NodeId], rank: usize, node: NodeId) -> Result<()> {
    if !rank.is_multiple_of(PAGE_SIZE) || nodes.get(rank) != Some(&node) {
        return Err(invalid_cursor());
    }
    Ok(())
}

pub fn list_roots(
    comparison: &Comparison,
    comparison_id: &str,
    side: SnapshotSide,
    cursor: Option<&RootCursor>,
) -> Result<RootPage> {
    comparison.check_id(comparison_id)?;
    let index = match side {
        SnapshotSide::Before => 0,
        SnapshotSide::After => 1,
    };
    let roots = &comparison.roots[index];
    let start = if let Some(c) = cursor {
        if c.comparison != comparison_id || c.side != side {
            return Err(invalid_cursor());
        }
        check_boundary(roots, c.rank, c.node)?;
        c.rank
    } else {
        0
    };
    let end = (start + PAGE_SIZE).min(roots.len());
    let rows = roots[start..end]
        .iter()
        .map(|&id| {
            let entry = comparison
                .entry(id, index)
                .expect("root belongs to its snapshot");
            Root {
                node_id: id,
                path: comparison.path(id, index),
                kind: entry.kind,
                size: entry.size,
                allocated: entry.allocated,
            }
        })
        .collect();
    let cursor_at = |rank: usize| RootCursor {
        comparison: comparison_id.into(),
        side,
        rank,
        node: roots[rank],
    };
    Ok(RootPage {
        number: start / PAGE_SIZE + 1,
        rows,
        previous_cursor: start.checked_sub(PAGE_SIZE).map(cursor_at),
        next_cursor: (end < roots.len()).then(|| cursor_at(end)),
        total_roots: roots.len() as u64,
    })
}

fn default_cmp(comparison: &Comparison, a: NodeId, b: NodeId) -> Ordering {
    let (na, nb) = (comparison.node(a), comparison.node(b));
    nb.expandable
        .cmp(&na.expandable)
        .then_with(|| comparison.basename(a).cmp(comparison.basename(b)))
        .then(a.cmp(&b))
}

fn apply_direction(order: Ordering, direction: SortDirection) -> Ordering {
    match direction {
        SortDirection::Asc => order,
        SortDirection::Desc => order.reverse(),
    }
}

fn cmp_opt<T>(
    a: Option<T>,
    b: Option<T>,
    direction: SortDirection,
    cmp: impl FnOnce(T, T) -> Ordering,
) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => apply_direction(cmp(x, y), direction),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn side_metric(comparison: &Comparison, id: NodeId, side: usize, metric: Metric) -> Option<u64> {
    comparison
        .entry(id, side)
        .map(|entry| metric.select(entry.size, entry.allocated))
}

fn metric_delta(comparison: &Comparison, id: NodeId, metric: Metric) -> i128 {
    let after = side_metric(comparison, id, 1, metric).unwrap_or(0) as i128;
    let before = side_metric(comparison, id, 0, metric).unwrap_or(0) as i128;
    after - before
}

fn kind_key(comparison: &Comparison, id: NodeId) -> (u8, &str) {
    let node = comparison.node(id);
    if node.status == Status::TypeChanged {
        return if comparison
            .entry(id, 0)
            .is_some_and(|e| e.kind == NodeKind::Directory)
        {
            (0, "")
        } else {
            (1, "")
        };
    }
    let current = comparison.entry(id, 1).or_else(|| comparison.entry(id, 0));
    if current.is_some_and(|e| e.kind == NodeKind::Directory) {
        return (2, "");
    }
    let base = comparison.basename(id);
    match base.rfind('.') {
        Some(i) if i + 1 < base.len() => (4, &base[i + 1..]),
        _ => (3, ""),
    }
}

fn parse_datetime(text: &str) -> Option<[u16; 6]> {
    let trimmed = text.trim();
    let (date, time) = match trimmed.split_once([' ', 'T']) {
        Some((d, t)) => (d, Some(t.trim())),
        None => (trimmed, None),
    };
    let sep = if date.contains('/') {
        '/'
    } else if date.contains('-') {
        '-'
    } else {
        return None;
    };
    let mut date_parts = date.split(sep);
    let parse_part = |part: &str, max_len: usize| -> Option<u16> {
        if part.is_empty() || part.len() > max_len || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let year = parse_part(date_parts.next()?, 4)?;
    let month = parse_part(date_parts.next()?, 2)?;
    let day = parse_part(date_parts.next()?, 2)?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (hour, minute, second) = if let Some(clock) = time {
        let mut clock_parts = clock.split(':');
        let h = parse_part(clock_parts.next()?, 2)?;
        let m = parse_part(clock_parts.next()?, 2)?;
        let s = match clock_parts.next() {
            Some(sec) => parse_part(sec, 2)?,
            None => 0,
        };
        if clock_parts.next().is_some() || h > 23 || m > 59 || s > 59 {
            return None;
        }
        (h, m, s)
    } else {
        (0, 0, 0)
    };
    Some([year, month, day, hour, minute, second])
}

fn sorted_children(comparison: &Comparison, children: &[NodeId], sort: ChildSort) -> Vec<NodeId> {
    let mut ordered = children.to_vec();
    match sort.by {
        ChildSortBy::Name => {
            ordered.sort_unstable_by(|&a, &b| {
                let (na, nb) = (comparison.node(a), comparison.node(b));
                nb.expandable
                    .cmp(&na.expandable)
                    .then_with(|| {
                        apply_direction(
                            comparison.basename(a).cmp(comparison.basename(b)),
                            sort.direction,
                        )
                    })
                    .then(a.cmp(&b))
            });
        }
        ChildSortBy::Before | ChildSortBy::After => {
            let side = usize::from(sort.by == ChildSortBy::After);
            ordered.sort_unstable_by(|&a, &b| {
                cmp_opt(
                    side_metric(comparison, a, side, sort.metric),
                    side_metric(comparison, b, side, sort.metric),
                    sort.direction,
                    |x, y| x.cmp(&y),
                )
                .then_with(|| default_cmp(comparison, a, b))
            });
        }
        ChildSortBy::Delta => {
            ordered.sort_unstable_by(|&a, &b| {
                apply_direction(
                    metric_delta(comparison, a, sort.metric).cmp(&metric_delta(
                        comparison,
                        b,
                        sort.metric,
                    )),
                    sort.direction,
                )
                .then_with(|| default_cmp(comparison, a, b))
            });
        }
        ChildSortBy::Kind => {
            ordered.sort_unstable_by(|&a, &b| {
                apply_direction(
                    kind_key(comparison, a).cmp(&kind_key(comparison, b)),
                    sort.direction,
                )
                .then_with(|| default_cmp(comparison, a, b))
            });
        }
        ChildSortBy::BeforeModified | ChildSortBy::AfterModified => {
            let side = usize::from(sort.by == ChildSortBy::AfterModified);
            let mut keyed: Vec<_> = children
                .iter()
                .map(|&id| {
                    let raw = comparison
                        .entry(id, side)
                        .and_then(|e| comparison.entry_field(e, 0));
                    (raw.map(|text| (parse_datetime(text), text)), id)
                })
                .collect();
            keyed.sort_unstable_by(|(ka, a), (kb, b)| {
                cmp_opt(*ka, *kb, sort.direction, |(da, ta), (db, tb)| {
                    match (da, db) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        (Some(_), None) => Ordering::Less,
                        (None, Some(_)) => Ordering::Greater,
                        (None, None) => ta.cmp(tb),
                    }
                })
                .then_with(|| default_cmp(comparison, *a, *b))
            });
            for (dst, (_, id)) in ordered.iter_mut().zip(keyed) {
                *dst = id;
            }
        }
        ChildSortBy::Attributes => {
            let attr = |id: NodeId| {
                comparison
                    .entry(id, 1)
                    .and_then(|e| comparison.entry_field(e, 1))
                    .or_else(|| {
                        comparison
                            .entry(id, 0)
                            .and_then(|e| comparison.entry_field(e, 1))
                    })
            };
            ordered.sort_unstable_by(|&a, &b| {
                cmp_opt(attr(a), attr(b), sort.direction, |x, y| x.cmp(y))
                    .then_with(|| default_cmp(comparison, a, b))
            });
        }
    }
    ordered
}

fn child_page(
    comparison: &Comparison,
    parent: Option<NodeId>,
    changes_only: bool,
    sort: ChildSort,
    children: &[NodeId],
    start: usize,
) -> ChildPage {
    let end = (start + PAGE_SIZE).min(children.len());
    let rows = children[start..end]
        .iter()
        .map(|&id| child(comparison, id))
        .collect();
    let next_cursor = (end < children.len()).then(|| ChildCursor {
        comparison: comparison.summary.comparison_id.clone(),
        parent,
        changes_only,
        sort,
        rank: end,
        node: children[end],
    });
    ChildPage {
        start,
        rows,
        next_cursor,
        total_children: children.len() as u64,
    }
}

pub fn list_children(
    comparison: &Comparison,
    comparison_id: &str,
    parent: Option<NodeId>,
    changes_only: bool,
    sort: ChildSort,
    cursor: Option<&ChildCursor>,
) -> Result<ChildPage> {
    comparison.check_id(comparison_id)?;
    let parent_id = parent_number(comparison, parent)?;
    let base = if changes_only {
        comparison.changed_children(parent_id)
    } else {
        comparison.children(parent_id)
    };
    let owned;
    let children = if sort.by == ChildSortBy::Name && sort.direction == SortDirection::Asc {
        base
    } else {
        owned = sorted_children(comparison, base, sort);
        &owned
    };
    let start = if let Some(c) = cursor {
        if c.comparison != comparison_id
            || c.parent != parent
            || c.changes_only != changes_only
            || c.sort != sort
        {
            return Err(invalid_cursor());
        }
        check_boundary(children, c.rank, c.node)?;
        c.rank
    } else {
        0
    };
    Ok(child_page(
        comparison,
        parent,
        changes_only,
        sort,
        children,
        start,
    ))
}

/// Resolve the page containing `target_id` under `parent` in the requested order.
pub fn locate_child_page(
    comparison: &Comparison,
    comparison_id: &str,
    parent: Option<NodeId>,
    target_id: NodeId,
    changes_only: bool,
    sort: ChildSort,
) -> Result<Option<ChildPage>> {
    comparison.check_id(comparison_id)?;
    let parent_id = parent_number(comparison, parent)?;
    comparison.check_node(target_id)?;
    if comparison.node(target_id).parent != parent_id {
        return Ok(None);
    }
    let base = if changes_only {
        comparison.changed_children(parent_id)
    } else {
        comparison.children(parent_id)
    };
    let Ok(base_pos) = base.binary_search_by(|&id| default_cmp(comparison, id, target_id)) else {
        return Ok(None);
    };
    let owned;
    let (children, position) =
        if sort.by == ChildSortBy::Name && sort.direction == SortDirection::Asc {
            (base, base_pos)
        } else {
            owned = sorted_children(comparison, base, sort);
            let pos = owned
                .iter()
                .position(|&id| id == target_id)
                .expect("target verified in base");
            (&owned[..], pos)
        };
    let start = (position / PAGE_SIZE) * PAGE_SIZE;
    Ok(Some(child_page(
        comparison,
        parent,
        changes_only,
        sort,
        children,
        start,
    )))
}

pub fn get_details(comparison: &Comparison, id: NodeId) -> Result<NodeDetails> {
    comparison.check_node(id)?;
    let entry = |index| {
        comparison.entry(id, index).map(|e| {
            let [modified, attributes, files, folders, mft, parent_mft, accessed, created,
                direct_size, direct_allocated, drive_capacity, free_space, used_space, reserved_space] =
                comparison.entry_details(e).map(|v| v.map(str::to_owned));
            Entry {
                path: comparison.path(id, index),
                kind: e.kind,
                size: e.size,
                allocated: e.allocated,
                modified,
                attributes,
                files,
                folders,
                mft,
                parent_mft,
                accessed,
                created,
                direct_size,
                direct_allocated,
                drive_capacity,
                free_space,
                used_space,
                reserved_space,
                hardlink_count: u64::from(e.hardlink_count),
            }
        })
    };
    let (size_delta, allocated_delta) = deltas(comparison, id);
    let parent = comparison.node(id).parent;
    Ok(NodeDetails {
        node_id: id,
        parent_id: (parent != 0).then_some(parent),
        before: entry(0),
        after: entry(1),
        size_delta,
        allocated_delta,
    })
}
