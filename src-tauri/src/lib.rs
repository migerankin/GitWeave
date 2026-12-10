//! GitWeave Tauri 后端入口：所有能力通过 Tauri Commands 暴露给前端。

pub mod branch;
pub mod cherry_pick;
pub mod executor;
pub mod git;
pub mod history;
pub mod merge;
pub mod model;
pub mod operations;
pub mod preview;
pub mod rebase;
pub mod repository;
pub mod reset;
pub mod revert;
pub mod status;
pub mod tag;
pub mod validator;

use std::path::PathBuf;

use tauri::Manager;

fn log_base(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
}

#[tauri::command]
fn open_repository(path: String) -> Result<model::RepoInfo, String> {
    repository::open(&path)
}

#[tauri::command]
fn load_graph(path: String) -> Result<model::Graph, String> {
    history::load_graph(&path)
}

#[tauri::command]
fn commit_detail(path: String, hash: String) -> Result<model::CommitDetail, String> {
    history::commit_detail(&path, &hash)
}

#[tauri::command]
fn plan_operation(
    path: String,
    request: model::OperationRequest,
) -> Result<model::OperationPlan, String> {
    operations::plan(&path, &request)
}

#[tauri::command]
fn execute_operation(
    app: tauri::AppHandle,
    path: String,
    request: model::OperationRequest,
    allow_dangerous: bool,
) -> Result<model::ExecuteResult, String> {
    Ok(executor::execute(
        &log_base(&app),
        &path,
        &request,
        allow_dangerous,
    ))
}

#[tauri::command]
fn undo_last(app: tauri::AppHandle, path: String) -> Result<model::ExecuteResult, String> {
    Ok(executor::undo(&log_base(&app), &path))
}

#[tauri::command]
fn operation_log(
    app: tauri::AppHandle,
    path: String,
) -> Result<Vec<model::OperationRecord>, String> {
    Ok(executor::records(&log_base(&app), &path))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            open_repository,
            load_graph,
            commit_detail,
            plan_operation,
            execute_operation,
            undo_last,
            operation_log
        ])
        .run(tauri::generate_context!())
        .expect("GitWeave 启动失败");
}
