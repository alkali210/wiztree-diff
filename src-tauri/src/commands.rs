use crate::{
    diff,
    runtime::{new_id, AppState},
    types::*,
};
use std::{collections::HashMap, path::Path};
use tauri::{Emitter, Manager, State};
fn emit(app: &tauri::AppHandle, summary: &JobSummary) {
    let _ = app.emit_to("main", "comparison-progress", summary);
}
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|error| ApiError::new("WORKER_ERROR", error.to_string()))?
}
#[tauri::command]
pub async fn start_comparison(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    before_path: String,
    after_path: String,
) -> Result<String> {
    let state = state.inner().clone();
    let id = new_id();
    let control = state.start_job(&id)?;
    let task_id = id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(summary) = state.run_import(
            task_id,
            control,
            Path::new(&before_path),
            Path::new(&after_path),
            |job| emit(&app, job),
        ) {
            emit(&app, &summary);
        }
    });
    Ok(id)
}
#[tauri::command]
pub async fn cancel_comparison(state: State<'_, AppState>, job_id: String) -> Result<()> {
    state.cancel_job(&job_id)
}
#[tauri::command]
pub async fn get_job(state: State<'_, AppState>, job_id: String) -> Result<JobSummary> {
    state.job(&job_id)
}
#[tauri::command]
pub async fn get_comparison(
    state: State<'_, AppState>,
    comparison_id: String,
) -> Result<ComparisonSummary> {
    Ok(state.comparison(&comparison_id)?.summary.clone())
}
#[tauri::command]
pub async fn list_children(
    state: State<'_, AppState>,
    comparison_id: String,
    parent_id: Option<String>,
    changes_only: bool,
    sort: ChildSort,
    cursor: Option<String>,
) -> Result<ChildPage> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        diff::list_children(
            &comparison,
            &comparison_id,
            parent_id.as_deref(),
            changes_only,
            sort,
            cursor.as_deref(),
        )
    })
    .await
}
#[tauri::command]
pub async fn locate_child_page(
    state: State<'_, AppState>,
    comparison_id: String,
    parent_id: Option<String>,
    target_node_id: String,
    changes_only: bool,
    sort: ChildSort,
) -> Result<Option<LocatedChildPage>> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        diff::locate_child_page(
            &comparison,
            &comparison_id,
            parent_id.as_deref(),
            &target_node_id,
            changes_only,
            sort,
        )
    })
    .await
}
#[tauri::command]
pub async fn get_details(
    state: State<'_, AppState>,
    comparison_id: String,
    node_id: String,
) -> Result<NodeDetails> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        diff::get_details(&comparison, &node_id)
    })
    .await
}
#[tauri::command]
pub async fn get_full_treemap(
    state: State<'_, AppState>,
    comparison_id: String,
    metric: Metric,
    mode: ChartMode,
    max_depth: u32,
) -> Result<FullTreemapData> {
    let state = state.inner().clone();
    let (comparison, id, control) = state.begin_layout(&comparison_id)?;
    blocking(move || state.render_layout(comparison, id, control, metric, mode, max_depth)).await
}
#[tauri::command]
pub async fn hit_test_treemap(
    state: State<'_, AppState>,
    comparison_id: String,
    layout_id: String,
    x: f64,
    y: f64,
) -> Result<Option<TreemapHit>> {
    let state = state.inner().clone();
    blocking(move || {
        let (comparison, layout) = state.layout(&comparison_id, &layout_id)?;
        layout.hit_test(&comparison, x, y)
    })
    .await
}
#[tauri::command]
pub async fn get_treemap_bounds(
    state: State<'_, AppState>,
    comparison_id: String,
    layout_id: String,
    node_id: String,
) -> Result<Option<TreemapRect>> {
    let state = state.inner().clone();
    blocking(move || {
        let (comparison, layout) = state.layout(&comparison_id, &layout_id)?;
        layout.get_bounds(&comparison, &node_id)
    })
    .await
}
#[tauri::command]
pub async fn release_treemap(
    state: State<'_, AppState>,
    comparison_id: String,
    layout_id: String,
) -> Result<()> {
    state.release_layout(&comparison_id, &layout_id)
}
#[tauri::command]
pub async fn list_roots(
    state: State<'_, AppState>,
    comparison_id: String,
    side: SnapshotSide,
    cursor: Option<String>,
) -> Result<RootPage> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        diff::list_roots(&comparison, &comparison_id, side, cursor.as_deref())
    })
    .await
}
#[tauri::command]
pub async fn list_extensions(
    state: State<'_, AppState>,
    comparison_id: String,
    parent_id: Option<String>,
    side: SnapshotSide,
    metric: Metric,
    cursor: Option<String>,
) -> Result<ExtensionPage> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        crate::file_extensions::list_extensions(
            &comparison,
            &comparison_id,
            parent_id.as_deref(),
            side,
            metric,
            cursor.as_deref(),
        )
    })
    .await
}
#[tauri::command]
pub async fn get_file_categories(
    state: State<'_, AppState>,
    comparison_id: String,
) -> Result<FileCategoriesData> {
    let state = state.inner().clone();
    blocking(move || {
        let comparison = state.comparison(&comparison_id)?;
        crate::file_categories::get_file_categories(&comparison)
    })
    .await
}
#[tauri::command]
pub async fn get_system_icons(
    state: State<'_, AppState>,
    keys: Vec<String>,
) -> Result<HashMap<String, String>> {
    let icons = state.icons.clone();
    let (resolved, missing) = icons.split_cached(&keys);
    if missing.is_empty() {
        return Ok(resolved);
    }
    blocking(move || Ok(icons.resolve_missing(&keys, missing, resolved))).await
}
pub fn install(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    app.manage(AppState::new());
    Ok(())
}
