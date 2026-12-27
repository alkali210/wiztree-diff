/// One-based index in an immutable comparison. The storage layer reserves 0 for the workspace.
pub type NodeId = u32;
pub const PAGE_SIZE: usize = 200;

#[derive(Debug, Clone)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub source: Option<String>,
    pub record: Option<u64>,
    pub column: Option<String>,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            source: None,
            record: None,
            column: None,
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        Self::new("IO_ERROR", e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Added,
    Removed,
    Modified,
    Unchanged,
    TypeChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Metric {
    Size,
    Allocated,
}

impl Metric {
    pub fn select<T>(self, size: T, allocated: T) -> T {
        match self {
            Self::Size => size,
            Self::Allocated => allocated,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChildSortBy {
    #[default]
    Name,
    Before,
    After,
    Delta,
    Kind,
    BeforeModified,
    AfterModified,
    Attributes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChildSort {
    pub by: ChildSortBy,
    pub direction: SortDirection,
    pub metric: Metric,
}

impl Default for ChildSort {
    fn default() -> Self {
        Self {
            by: ChildSortBy::Name,
            direction: SortDirection::Asc,
            metric: Metric::Size,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartMode {
    Before,
    After,
    Delta,
}

#[derive(Debug, Clone)]
pub struct SideValue {
    pub kind: NodeKind,
    pub size: u64,
    pub allocated: u64,
    pub modified: Option<String>,
    pub attributes: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChildRow {
    pub node_id: NodeId,
    pub name: String,
    pub expandable: bool,
    pub status: Status,
    pub has_changes: bool,
    pub changed_descendant_count: u64,
    pub child_count: u64,
    pub before: Option<SideValue>,
    pub after: Option<SideValue>,
    pub size_delta: i128,
    pub allocated_delta: i128,
}

/// The first row of the requested page, bound to its comparison and ordering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildCursor {
    pub comparison: String,
    pub parent: Option<NodeId>,
    pub changes_only: bool,
    pub sort: ChildSort,
    pub rank: usize,
    pub node: NodeId,
}

#[derive(Debug, Clone)]
pub struct ChildPage {
    pub start: usize,
    pub rows: Vec<ChildRow>,
    pub next_cursor: Option<ChildCursor>,
    pub total_children: u64,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: String,
    pub kind: NodeKind,
    pub size: u64,
    pub allocated: u64,
    pub modified: Option<String>,
    pub attributes: Option<String>,
    pub files: Option<String>,
    pub folders: Option<String>,
    pub mft: Option<String>,
    pub parent_mft: Option<String>,
    pub accessed: Option<String>,
    pub created: Option<String>,
    pub direct_size: Option<String>,
    pub direct_allocated: Option<String>,
    pub drive_capacity: Option<String>,
    pub free_space: Option<String>,
    pub used_space: Option<String>,
    pub reserved_space: Option<String>,
    pub hardlink_count: u64,
}

#[derive(Debug, Clone)]
pub struct NodeDetails {
    pub node_id: NodeId,
    pub parent_id: Option<NodeId>,
    pub before: Option<Entry>,
    pub after: Option<Entry>,
    pub size_delta: i128,
    pub allocated_delta: i128,
}

#[derive(Debug, Clone)]
pub struct Root {
    pub node_id: NodeId,
    pub path: String,
    pub kind: NodeKind,
    pub size: u64,
    pub allocated: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapshotSide {
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCursor {
    pub comparison: String,
    pub side: SnapshotSide,
    pub rank: usize,
    pub node: NodeId,
}

#[derive(Debug, Clone)]
pub struct RootPage {
    pub number: usize,
    pub previous_cursor: Option<RootCursor>,
    pub rows: Vec<Root>,
    pub next_cursor: Option<RootCursor>,
    pub total_roots: u64,
}

#[derive(Debug, Clone)]
pub struct SourceSummary {
    pub path: String,
    pub description: Option<String>,
    pub rows: u64,
    pub files: u64,
    pub folders: u64,
    pub root_count: u64,
    pub size: u64,
    pub allocated: u64,
}

#[derive(Debug, Clone, Default)]
pub struct StatusCounts {
    pub added: u64,
    pub removed: u64,
    pub modified: u64,
    pub unchanged: u64,
    pub type_changed: u64,
}

#[derive(Debug, Clone)]
pub struct Counts {
    pub files: StatusCounts,
    pub folders: StatusCounts,
}

#[derive(Debug, Clone)]
pub struct SnapshotOrderWarning {
    pub before_time: String,
    pub after_time: String,
}

#[derive(Debug, Clone)]
pub struct ComparisonSummary {
    pub comparison_id: String,
    pub before: SourceSummary,
    pub after: SourceSummary,
    pub statuses: Counts,
    pub warnings: Vec<String>,
    pub order_warning: Option<SnapshotOrderWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeValue {
    pub size: u64,
    pub allocated: u64,
    pub files: u64,
}

impl From<[u64; 3]> for TypeValue {
    fn from([size, allocated, files]: [u64; 3]) -> Self {
        Self {
            size,
            allocated,
            files,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionItem {
    pub extension: String,
    pub size: u64,
    pub allocated: u64,
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionCursor {
    pub comparison: String,
    pub parent: Option<NodeId>,
    pub side: SnapshotSide,
    pub metric: Metric,
    pub rank: usize,
    pub weight: u64,
    pub extension: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionPage {
    pub number: usize,
    pub previous_cursor: Option<ExtensionCursor>,
    pub rows: Vec<ExtensionItem>,
    pub next_cursor: Option<ExtensionCursor>,
    pub total_extensions: u64,
    pub total: TypeValue,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TreemapRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub struct TreemapLabel {
    pub node_id: NodeId,
    pub name: String,
    pub path: String,
    pub kind: NodeKind,
    pub weight: u64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug)]
pub struct FullTreemapData {
    pub layout_id: String,
    pub comparison_id: String,
    pub rgba: Vec<u8>,
    pub atlas_width: u32,
    pub atlas_height: u32,
    pub file_count: u64,
    pub visible_file_count: u64,
    pub rendered_block_count: u64,
    pub max_depth: u32,
    pub added_file_count: u64,
    pub weight_total: u64,
    pub positive_total: u64,
    pub negative_total: u64,
    pub net_delta: i128,
    pub exported_total: i128,
    pub labels: Vec<TreemapLabel>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Directory,
}

#[derive(Debug, Clone)]
pub struct TreemapHit {
    pub node_id: NodeId,
    pub name: String,
    pub path: String,
    pub extension: String,
    pub weight: u64,
    pub value: i128,
    pub status: Status,
    pub has_changes: bool,
    pub kind: NodeKind,
    pub collapsed: bool,
    pub rect: TreemapRect,
}

#[derive(Debug, Clone)]
pub struct FileCategoryItem {
    pub category: String,
    pub before: TypeValue,
    pub after: TypeValue,
}

#[derive(Debug, Clone)]
pub struct FileCategoriesData {
    pub items: Vec<FileCategoryItem>,
    pub before: TypeValue,
    pub after: TypeValue,
    pub warnings: Vec<String>,
}
