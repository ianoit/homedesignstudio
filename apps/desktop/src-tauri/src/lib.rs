//! Tauri shell: exposes the building engine to the frontend over typed IPC.
//!
//! Protocol: the frontend sends [`hds_core::Command`] JSON to `execute` and
//! receives an [`hds_building::Update`] (snapshot + incremental scene patch).
//! All state lives in Rust; the frontend never mutates the model locally.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use hds_building::{Engine, Snapshot, Update};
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
    /// Project to open once the UI has started (command line, or a file
    /// opened from Finder before the window was ready).
    pending_open: Mutex<Option<PathBuf>>,
    /// Set by `bootstrap`; later file-open requests go to the UI as events.
    ui_ready: std::sync::atomic::AtomicBool,
}

/// Binary IPC payload: JSON with meshes moved to a binary section
/// (see `hds_geometry::mesh::encode_binary`).
fn bin<T: Serialize>(value: &T) -> CmdResult<tauri::ipc::Response> {
    hds_geometry::mesh::encode_binary(value).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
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
async fn bootstrap(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let recovery = hds_project::read_recovery(&state.data_dir).map(|(i, _)| i);
    let mut startup_error = None;
    let pending = state.pending_open.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(p) = pending {
        match hds_project::load(&p) {
            Ok(doc) => {
                state.remember(&p, &doc.meta.name);
                *lock(&state) = Engine::new(doc, Some(p));
            }
            Err(e) => startup_error = Some(format!("Could not open {}: {e}", p.display())),
        }
    }
    let mut recent = RecentProjects::load(&state.recent_file());
    recent.prune();
    let update = full_update(&mut lock(&state));
    state.ui_ready.store(true, std::sync::atomic::Ordering::SeqCst);
    bin(&Bootstrap { update, recovery, recent: recent.entries, app_version: APP_VERSION, startup_error })
}

#[tauri::command]
async fn new_project(state: State<'_, AppState>, name: Option<String>) -> CmdResult<tauri::ipc::Response> {
    let mut e = lock(&state);
    *e = Engine::new(Document::new(name.unwrap_or_else(|| "Untitled house".into())), None);
    hds_project::clear_recovery(&state.data_dir);
    bin(&full_update(&mut e))
}

#[tauri::command]
async fn open_project(state: State<'_, AppState>, path: String) -> CmdResult<tauri::ipc::Response> {
    let p = PathBuf::from(&path);
    let doc = hds_project::load(&p).map_err(|e| e.to_string())?;
    state.remember(&p, &doc.meta.name);
    let mut e = lock(&state);
    *e = Engine::new(doc, Some(p));
    hds_project::clear_recovery(&state.data_dir);
    bin(&full_update(&mut e))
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
async fn execute(state: State<'_, AppState>, command: Command) -> CmdResult<tauri::ipc::Response> {
    match lock(&state).execute(command) {
        Ok(u) => bin(&Some(u)),
        Err(CoreError::NoOp) => bin(&None::<Update>),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
async fn undo(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let u = lock(&state).undo();
    bin(&u)
}

#[tauri::command]
async fn redo(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let u = lock(&state).redo();
    bin(&u)
}

#[tauri::command]
async fn full_scene(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let s = lock(&state).full_scene();
    bin(&s)
}

#[tauri::command]
async fn restore_recovery(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    let (info, doc) = hds_project::read_recovery(&state.data_dir).ok_or("No recovery data found.")?;
    let mut e = lock(&state);
    *e = Engine::new(doc, info.original_path.map(PathBuf::from));
    // Restored work is unsaved by definition: make one no-op-free mark.
    let mut u = full_update(&mut e);
    u.snapshot.dirty = true;
    bin(&u)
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

/// Open a project requested by the OS: before the UI is up it is loaded at
/// bootstrap; afterwards the UI is asked (so it can protect unsaved work).
#[cfg_attr(not(any(target_os = "macos", target_os = "ios")), allow(dead_code))]
fn request_open(app: &tauri::AppHandle, path: PathBuf) {
    use tauri::Emitter;
    let state = app.state::<AppState>();
    if state.ui_ready.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = app.emit("hds://open-file", path.display().to_string());
    } else {
        *state.pending_open.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    }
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
            // A project file passed on the command line (file association
            // on Windows/Linux, or `home-design-studio house.hds`).
            let pending = std::env::args().skip(1).find(|a| !a.starts_with('-')).map(PathBuf::from);
            app.manage(AppState {
                engine: Mutex::new(Engine::new(Document::new("Untitled house"), None)),
                data_dir,
                autosaved_revision: Mutex::new(0),
                pending_open: Mutex::new(pending),
                ui_ready: std::sync::atomic::AtomicBool::new(false),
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
        .build(tauri::generate_context!())
        .expect("error while building Home Design Studio")
        .run(|_app, _event| {
            // macOS delivers files opened from Finder ("Open With", double
            // click on a .hds file) as an event rather than as arguments.
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = _event {
                for path in urls.iter().filter_map(|u| u.to_file_path().ok()) {
                    request_open(_app, path);
                }
            }
        });
}
