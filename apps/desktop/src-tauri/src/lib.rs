//! Tauri shell: exposes the building engine to the frontend over typed IPC.
//!
//! Protocol: the frontend sends [`hds_core::Command`] JSON to `execute` and
//! receives an [`hds_building::Update`] (snapshot + incremental scene patch).
//! All state lives in Rust; the frontend never mutates the model locally.
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use hds_assets::library::{AssetEntry, AssetPatch, ImportMeta, ImportOutcome, Library};
use hds_assets::{ConverterInfo, Converters, ImportOptions};
use hds_building::{Engine, Snapshot, Update};
use hds_core::{Command, CoreError, Document, LevelId};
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
    /// The local asset library (app data folder).
    library: Mutex<Option<Library>>,
    /// Model converters found on this computer (Blender, Assimp).
    converters: Mutex<Converters>,
}

/// Binary IPC payload: JSON with meshes moved to a binary section
/// (see `hds_geometry::mesh::encode_binary`).
fn bin<T: Serialize>(value: &T) -> CmdResult<tauri::ipc::Response> {
    hds_geometry::mesh::encode_binary(value)
        .map(tauri::ipc::Response::new)
        .map_err(|e| e.to_string())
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
    Update {
        snapshot: engine.snapshot(),
        scene,
    }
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
    let pending = state
        .pending_open
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(p) = pending {
        match hds_project::load(&p) {
            Ok(l) => {
                state.remember(&p, &l.doc.meta.name);
                *lock(&state) = Engine::with_assets(l.doc, Some(p), l.assets);
            }
            Err(e) => startup_error = Some(format!("Could not open {}: {e}", p.display())),
        }
    }
    let mut recent = RecentProjects::load(&state.recent_file());
    recent.prune();
    let update = full_update(&mut lock(&state));
    state
        .ui_ready
        .store(true, std::sync::atomic::Ordering::SeqCst);
    bin(&Bootstrap {
        update,
        recovery,
        recent: recent.entries,
        app_version: APP_VERSION,
        startup_error,
    })
}

#[tauri::command]
async fn new_project(
    state: State<'_, AppState>,
    name: Option<String>,
) -> CmdResult<tauri::ipc::Response> {
    let mut e = lock(&state);
    *e = Engine::new(
        Document::new(name.unwrap_or_else(|| "Untitled house".into())),
        None,
    );
    hds_project::clear_recovery(&state.data_dir);
    bin(&full_update(&mut e))
}

#[tauri::command]
async fn open_project(state: State<'_, AppState>, path: String) -> CmdResult<tauri::ipc::Response> {
    let p = PathBuf::from(&path);
    let l = hds_project::load(&p).map_err(|e| e.to_string())?;
    state.remember(&p, &l.doc.meta.name);
    let mut e = lock(&state);
    *e = Engine::with_assets(l.doc, Some(p), l.assets);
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
    hds_project::save(e.document(), e.assets(), &target, APP_VERSION).map_err(|e| e.to_string())?;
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
    let (info, l) = hds_project::read_recovery(&state.data_dir).ok_or("No recovery data found.")?;
    let mut e = lock(&state);
    *e = Engine::with_assets(l.doc, info.original_path.map(PathBuf::from), l.assets);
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

// ---------------------------------------------------------------- assets

fn with_library<T>(
    state: &State<AppState>,
    f: impl FnOnce(&mut Library) -> Result<T, hds_assets::AssetError>,
) -> CmdResult<T> {
    let mut guard = state.library.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Library::open(&state.data_dir.join("library")).map_err(|e| e.to_string())?);
    }
    f(guard.as_mut().expect("library opened")).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryState {
    entries: Vec<AssetEntry>,
    folders: Vec<String>,
    categories: Vec<&'static str>,
    converters: Vec<ConverterInfo>,
    /// File extensions the import dialog offers.
    extensions: Vec<String>,
}

fn library_state(state: &State<AppState>) -> CmdResult<LibraryState> {
    let converters = state
        .converters
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let mut extensions: Vec<String> = hds_assets::NATIVE_FORMATS
        .iter()
        .map(|s| s.to_string())
        .collect();
    for (found, list) in [
        (
            converters.blender.is_some(),
            hds_assets::convert::BLENDER_FORMATS,
        ),
        (
            converters.assimp.is_some(),
            hds_assets::convert::ASSIMP_FORMATS,
        ),
    ] {
        if found {
            extensions.extend(list.iter().map(|s| s.to_string()));
        }
    }
    // Offered so the app can explain the SketchUp export workflow.
    extensions.push("skp".into());
    extensions.sort();
    extensions.dedup();
    with_library(state, |lib| {
        Ok(LibraryState {
            entries: lib.entries().to_vec(),
            folders: lib.folders(),
            categories: hds_assets::library::CATEGORIES.to_vec(),
            converters: converters.info(),
            extensions,
        })
    })
}

#[tauri::command]
async fn library_list(state: State<'_, AppState>) -> CmdResult<LibraryState> {
    library_state(&state)
}

/// Look for converters again (after installing Blender, say).
#[tauri::command]
async fn library_detect_converters(state: State<'_, AppState>) -> CmdResult<LibraryState> {
    *state.converters.lock().unwrap_or_else(|e| e.into_inner()) = Converters::detect();
    library_state(&state)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    path: String,
    outcome: Option<ImportOutcome>,
    error: Option<String>,
}

#[tauri::command]
async fn library_import(
    state: State<'_, AppState>,
    paths: Vec<String>,
    meta: ImportMeta,
) -> CmdResult<Vec<ImportResult>> {
    let opts = ImportOptions {
        units: meta.units.unwrap_or_default(),
        converters: state
            .converters
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone(),
    };
    let mut out = Vec::new();
    for p in paths {
        let r = with_library(&state, |lib| {
            lib.import(std::path::Path::new(&p), &opts, meta.clone())
        });
        out.push(match r {
            Ok(o) => ImportResult {
                path: p,
                outcome: Some(o),
                error: None,
            },
            Err(e) => ImportResult {
                path: p,
                outcome: None,
                error: Some(e),
            },
        });
    }
    Ok(out)
}

#[tauri::command]
async fn library_update(
    state: State<'_, AppState>,
    id: String,
    patch: AssetPatch,
) -> CmdResult<AssetEntry> {
    with_library(&state, |lib| lib.update(&id, patch))
}

#[tauri::command]
async fn library_delete(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    with_library(&state, |lib| lib.delete(&id))
}

#[tauri::command]
async fn library_add_folder(state: State<'_, AppState>, name: String) -> CmdResult<LibraryState> {
    with_library(&state, |lib| lib.add_folder(&name))?;
    library_state(&state)
}

#[tauri::command]
async fn library_rename_folder(
    state: State<'_, AppState>,
    from: String,
    to: Option<String>,
) -> CmdResult<LibraryState> {
    with_library(&state, |lib| lib.rename_folder(&from, to.as_deref()))?;
    library_state(&state)
}

#[tauri::command]
async fn library_thumbnail(
    state: State<'_, AppState>,
    id: String,
) -> CmdResult<tauri::ipc::Response> {
    with_library(&state, |lib| lib.thumbnail(&id)).map(tauri::ipc::Response::new)
}

/// Place a library asset in the project (copies its data into the project).
#[tauri::command]
async fn place_asset(
    state: State<'_, AppState>,
    id: String,
    level: LevelId,
    position: [f64; 2],
    rotation: f64,
) -> CmdResult<tauri::ipc::Response> {
    let (entry, model) = with_library(&state, |lib| {
        let entry = lib.entry(&id).cloned().ok_or_else(|| {
            hds_assets::AssetError::Parse("asset not found in the library".into())
        })?;
        let model = lib.model(&id)?;
        lib.touch(&id)?;
        Ok((entry, model))
    })?;
    let mut e = lock(&state);
    // A model already in the project keeps its data (and its size there).
    let model = match e.assets().get(&id) {
        Some(m) if e.document().assets.contains_key(&id) => m.clone(),
        _ => {
            let m = std::sync::Arc::new(model);
            e.insert_asset(id.clone(), m.clone());
            m
        }
    };
    let cmd = hds_building::assets::place_command(
        &entry,
        &model,
        level,
        hds_geometry::DVec2::new(position[0], position[1]),
        rotation,
    );
    match e.execute(cmd) {
        Ok(u) => bin(&Some(u)),
        Err(err) => Err(err.to_string()),
    }
}

/// Image bytes of an imported model's texture (`asset:<id>/<file>`).
#[tauri::command]
async fn asset_texture(
    state: State<'_, AppState>,
    asset: String,
    file: String,
) -> CmdResult<tauri::ipc::Response> {
    let e = lock(&state);
    let m = e
        .assets()
        .get(&asset)
        .ok_or("This model's data is not loaded.")?;
    let t = m
        .textures
        .iter()
        .find(|t| t.file == file)
        .ok_or("Texture not found.")?;
    Ok(tauri::ipc::Response::new(t.bytes.clone()))
}

/// Sites the app may open in the system browser. Downloads happen there,
/// under the site's own terms and sign-in; the app never scrapes them.
const EXTERNAL_SITES: &[&str] = &[
    "https://3dwarehouse.sketchup.com/",
    "https://help.sketchup.com/",
    "https://www.blender.org/",
    "https://github.com/assimp/",
    "https://polyhaven.com/",
    "https://sketchfab.com/",
];

#[tauri::command]
async fn open_external(url: String) -> CmdResult<()> {
    if !EXTERNAL_SITES.iter().any(|s| url.starts_with(s))
        || url.chars().any(|c| c.is_whitespace() || c == '"')
    {
        return Err("This address cannot be opened from the app.".into());
    }
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open the browser: {e}"))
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
        let (doc, assets, path, rev) = {
            let e = state.engine.lock().unwrap_or_else(|e| e.into_inner());
            if !e.is_dirty() {
                continue;
            }
            let snap_rev = e.snapshot().revision;
            if *state.autosaved_revision.lock().unwrap() == snap_rev {
                continue;
            }
            (
                e.document().clone(),
                e.assets().clone(),
                e.path.clone(),
                snap_rev,
            )
        };
        if hds_project::write_recovery(&state.data_dir, &doc, &assets, path.as_deref(), APP_VERSION)
            .is_ok()
        {
            *state.autosaved_revision.lock().unwrap() = rev;
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("home-design-studio"));
            std::fs::create_dir_all(&data_dir)?;
            // A project file passed on the command line (file association
            // on Windows/Linux, or `home-design-studio house.hds`).
            let pending = std::env::args()
                .skip(1)
                .find(|a| !a.starts_with('-'))
                .map(PathBuf::from);
            app.manage(AppState {
                engine: Mutex::new(Engine::new(Document::new("Untitled house"), None)),
                data_dir,
                autosaved_revision: Mutex::new(0),
                pending_open: Mutex::new(pending),
                ui_ready: std::sync::atomic::AtomicBool::new(false),
                library: Mutex::new(None),
                converters: Mutex::new(Converters::detect()),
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
            recent_projects,
            library_list,
            library_detect_converters,
            library_import,
            library_update,
            library_delete,
            library_add_folder,
            library_rename_folder,
            library_thumbnail,
            place_asset,
            asset_texture,
            open_external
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
