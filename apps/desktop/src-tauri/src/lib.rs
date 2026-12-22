//! Tauri shell: exposes the building engine to the frontend over typed IPC.
//!
//! Protocol: the frontend sends [`hds_core::Command`] JSON to `execute` and
//! receives an [`hds_building::Update`] (snapshot + incremental scene patch).
//! All state lives in Rust; the frontend never mutates the model locally.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use hds_building::{Engine, ScenePatch, Snapshot, Update};
use hds_core::{Command, CoreError, Document};
use hds_project::{RecentEntry, RecentProjects, RecoveryInfo};
use serde::Serialize;
use tauri::{Manager, State};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(45);

struct AppState {
    engine: Mutex<Engine>,
    data_dir: PathBuf,
    /// Revision last written to the recovery file.
    autosaved_revision: Mutex<u64>,
    /// Error from opening a project passed on the command line.
    startup_error: Mutex<Option<String>>,
}

impl AppState {
    fn recent_file(&self) -> PathBuf {
        self.data_dir.join("recent.json")
    }
    fn remember(&self, path: &Path, name: &str) {
        let mut r = RecentProjects::load(&self.recent_file());
        r.touch(path, name);
        let _ = r.save(&self.recent_file());
    }
}

type CmdResult<T> = Result<T, String>;

fn lock<'a>(s: &'a State<AppState>) -> std::sync::MutexGuard<'a, Engine> {
    // A poisoned lock means a panic happened mid-command; the engine state is
    // still the last committed document, so continue with it.
    s.engine.lock().unwrap_or_else(|e| e.into_inner())
}

fn full_update(engine: &mut Engine) -> Update {
    let scene = engine.full_scene();
    Update { snapshot: engine.snapshot(), scene }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    update: Update,
    recovery: Option<RecoveryInfo>,
    recent: Vec<RecentEntry>,
    app_version: &'static str,
    startup_error: Option<String>,
}

#[tauri::command]
async fn bootstrap(state: State<'_, AppState>) -> CmdResult<Bootstrap> {
    let recovery = hds_project::read_recovery(&state.data_dir).map(|(i, _)| i);
    let mut recent = RecentProjects::load(&state.recent_file());
    recent.prune();
    let update = full_update(&mut lock(&state));
    let startup_error = state.startup_error.lock().unwrap_or_else(|e| e.into_inner()).take();
    Ok(Bootstrap { update, recovery, recent: recent.entries, app_version: APP_VERSION, startup_error })
}

#[tauri::command]
async fn new_project(state: State<'_, AppState>, name: Option<String>) -> CmdResult<Update> {
    let mut e = lock(&state);
    *e = Engine::new(Document::new(name.unwrap_or_else(|| "Untitled house".into())), None);
    hds_project::clear_recovery(&state.data_dir);
    Ok(full_update(&mut e))
}

#[tauri::command]
async fn open_project(state: State<'_, AppState>, path: String) -> CmdResult<Update> {
    let p = PathBuf::from(&path);
    let doc = hds_project::load(&p).map_err(|e| e.to_string())?;
    state.remember(&p, &doc.meta.name);
    let mut e = lock(&state);
    *e = Engine::new(doc, Some(p));
    hds_project::clear_recovery(&state.data_dir);
    Ok(full_update(&mut e))
}

#[tauri::command]
async fn save_project(state: State<'_, AppState>, path: Option<String>) -> CmdResult<Snapshot> {
    let mut e = lock(&state);
    let target = match path.map(PathBuf::from).or_else(|| e.path.clone()) {
        Some(p) if p.extension().is_some_and(|x| x == hds_project::EXTENSION) => p,
        Some(p) => p.with_extension(hds_project::EXTENSION),
        None => return Err("Choose where to save the project first.".into()),
    };
    e.touch_modified();
    hds_project::save(e.document(), &target, APP_VERSION).map_err(|e| e.to_string())?;
    e.mark_saved(target.clone());
    state.remember(&target, &e.document().meta.name);
    hds_project::clear_recovery(&state.data_dir);
    Ok(e.snapshot())
}

#[tauri::command]
async fn execute(state: State<'_, AppState>, command: Command) -> CmdResult<Option<Update>> {
    match lock(&state).execute(command) {
        Ok(u) => Ok(Some(u)),
        Err(CoreError::NoOp) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn undo(state: State<'_, AppState>) -> CmdResult<Option<Update>> {
    Ok(lock(&state).undo())
}

#[tauri::command]
async fn redo(state: State<'_, AppState>) -> CmdResult<Option<Update>> {
    Ok(lock(&state).redo())
}

#[tauri::command]
async fn full_scene(state: State<'_, AppState>) -> CmdResult<ScenePatch> {
    Ok(lock(&state).full_scene())
}

#[tauri::command]
async fn restore_recovery(state: State<'_, AppState>) -> CmdResult<Update> {
    let (info, doc) = hds_project::read_recovery(&state.data_dir).ok_or("No recovery data found.")?;
    let mut e = lock(&state);
    *e = Engine::new(doc, info.original_path.map(PathBuf::from));
    // Restored work is unsaved by definition: make one no-op-free mark.
    let mut u = full_update(&mut e);
    u.snapshot.dirty = true;
    Ok(u)
}

#[tauri::command]
async fn discard_recovery(state: State<'_, AppState>) -> CmdResult<()> {
    hds_project::clear_recovery(&state.data_dir);
    Ok(())
}

#[tauri::command]
async fn recent_projects(state: State<'_, AppState>) -> CmdResult<Vec<RecentEntry>> {
    let mut r = RecentProjects::load(&state.recent_file());
    r.prune();
    Ok(r.entries)
}

fn autosave_loop(app: tauri::AppHandle) {
    loop {
        std::thread::sleep(AUTOSAVE_INTERVAL);
        let state = app.state::<AppState>();
        let (doc, path, rev) = {
            let e = state.engine.lock().unwrap_or_else(|e| e.into_inner());
            if !e.is_dirty() {
                continue;
            }
            let snap_rev = e.snapshot().revision;
            if *state.autosaved_revision.lock().unwrap() == snap_rev {
                continue;
            }
            (e.document().clone(), e.path.clone(), snap_rev)
        };
        if hds_project::write_recovery(&state.data_dir, &doc, path.as_deref(), APP_VERSION).is_ok() {
            *state.autosaved_revision.lock().unwrap() = rev;
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| std::env::temp_dir().join("home-design-studio"));
            std::fs::create_dir_all(&data_dir)?;
            // A project file passed on the command line (file association on
            // Windows/Linux, or `home-design-studio house.hds`).
            let mut engine = Engine::new(Document::new("Untitled house"), None);
            let mut startup_error = None;
            if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) {
                let p = PathBuf::from(&arg);
                match hds_project::load(&p) {
                    Ok(doc) => {
                        let mut r = RecentProjects::load(&data_dir.join("recent.json"));
                        r.touch(&p, &doc.meta.name);
                        let _ = r.save(&data_dir.join("recent.json"));
                        engine = Engine::new(doc, Some(p));
                    }
                    Err(e) => startup_error = Some(format!("Could not open {arg}: {e}")),
                }
            }
            app.manage(AppState {
                engine: Mutex::new(engine),
                data_dir,
                autosaved_revision: Mutex::new(0),
                startup_error: Mutex::new(startup_error),
            });
            let handle = app.handle().clone();
            std::thread::spawn(move || autosave_loop(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            new_project,
            open_project,
            save_project,
            execute,
            undo,
            redo,
            full_scene,
            restore_recovery,
            discard_recovery,
            recent_projects
        ])
        .run(tauri::generate_context!())
        .expect("error while running Home Design Studio");
}
