//! Conversion workflow for formats without a native importer (FBX, 3DS,
//! PLY, USD, Alembic, .blend, …): a locally installed converter turns the
//! file into GLB, which the native glTF importer then reads. Nothing is
//! downloaded or uploaded; only tools already on this computer are used.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::AssetError;

/// Formats Blender's bundled importers read.
pub const BLENDER_FORMATS: &[&str] = &[
    "fbx", "3ds", "ply", "usd", "usda", "usdc", "usdz", "abc", "blend", "x3d", "wrl",
];
/// Formats the Assimp command line tool reads (subset worth offering).
pub const ASSIMP_FORMATS: &[&str] = &[
    "fbx", "3ds", "ply", "x", "lwo", "lws", "ase", "ifc", "ms3d", "cob", "ac", "off", "3mf", "x3d",
    "blend",
];

const TIMEOUT: Duration = Duration::from_secs(300);

/// A converter found (or not) on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct ConverterInfo {
    pub name: String,
    pub path: Option<String>,
    pub formats: Vec<String>,
    pub website: String,
}

#[derive(Debug, Clone, Default)]
pub struct Converters {
    pub blender: Option<PathBuf>,
    pub assimp: Option<PathBuf>,
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

fn search_path(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    // Apps started from the Finder/Dock get a minimal PATH.
    for extra in [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/bin",
        "/snap/bin",
    ] {
        dirs.push(PathBuf::from(extra));
    }
    dirs.into_iter()
        .map(|d| d.join(exe(name)))
        .find(|p| p.is_file())
}

impl Converters {
    /// Look for Blender and Assimp. `HDS_BLENDER` / `HDS_ASSIMP` override
    /// the search (an empty value disables that converter).
    pub fn detect() -> Self {
        let pick = |var: &str, find: &dyn Fn() -> Option<PathBuf>| match std::env::var_os(var) {
            Some(v) if v.is_empty() => None,
            Some(v) => Some(PathBuf::from(v)).filter(|p| p.is_file()),
            None => find(),
        };
        Self {
            blender: pick("HDS_BLENDER", &find_blender),
            assimp: pick("HDS_ASSIMP", &|| search_path("assimp")),
        }
    }

    pub fn info(&self) -> Vec<ConverterInfo> {
        vec![
            ConverterInfo {
                name: "Blender".into(),
                path: self.blender.as_ref().map(|p| p.display().to_string()),
                formats: BLENDER_FORMATS.iter().map(|s| s.to_string()).collect(),
                website: "https://www.blender.org/download/".into(),
            },
            ConverterInfo {
                name: "Assimp".into(),
                path: self.assimp.as_ref().map(|p| p.display().to_string()),
                formats: ASSIMP_FORMATS.iter().map(|s| s.to_string()).collect(),
                website: "https://github.com/assimp/assimp".into(),
            },
        ]
    }

    pub fn can_convert(ext: &str) -> bool {
        BLENDER_FORMATS.contains(&ext) || ASSIMP_FORMATS.contains(&ext)
    }

    /// Convert `src` to a GLB inside `out_dir`. Returns the GLB path and the
    /// name of the tool used. Tries Blender first, then Assimp.
    pub fn convert(&self, src: &Path, out_dir: &Path) -> Result<(PathBuf, String), AssetError> {
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let out = out_dir.join("converted.glb");
        let mut errors = Vec::new();
        if let Some(b) = self
            .blender
            .as_ref()
            .filter(|_| BLENDER_FORMATS.contains(&ext.as_str()))
        {
            match run_blender(b, src, &out) {
                Ok(()) => return Ok((out, "Blender".into())),
                Err(e) => errors.push(format!("Blender: {e}")),
            }
        }
        if let Some(a) = self
            .assimp
            .as_ref()
            .filter(|_| ASSIMP_FORMATS.contains(&ext.as_str()))
        {
            match run_assimp(a, src, &out) {
                Ok(()) => return Ok((out, "Assimp".into())),
                Err(e) => errors.push(format!("Assimp: {e}")),
            }
        }
        if errors.is_empty() {
            Err(AssetError::NoConverter(ext))
        } else {
            Err(AssetError::Converter(errors.join("; ")))
        }
    }
}

fn find_blender() -> Option<PathBuf> {
    if let Some(p) = search_path("blender") {
        return Some(p);
    }
    let mut candidates: Vec<PathBuf> = vec![PathBuf::from(
        "/Applications/Blender.app/Contents/MacOS/Blender",
    )];
    if let Some(home) = std::env::var_os("HOME") {
        candidates
            .push(PathBuf::from(home).join("Applications/Blender.app/Contents/MacOS/Blender"));
    }
    for root in [
        "C:\\Program Files\\Blender Foundation",
        "C:\\Program Files (x86)\\Blender Foundation",
    ] {
        if let Ok(rd) = std::fs::read_dir(root) {
            let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            dirs.sort();
            dirs.reverse(); // newest version first
            candidates.extend(dirs.into_iter().map(|d| d.join("blender.exe")));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Python run inside Blender: import with the right operator, export GLB.
const BLENDER_SCRIPT: &str = r#"
import bpy, sys, os
src, dst = sys.argv[sys.argv.index('--') + 1:][:2]
ext = os.path.splitext(src)[1].lower().lstrip('.')
if ext == 'blend':
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    def first(*names, **kw):
        for n in names:
            mod, op = n.split('.')
            fn = getattr(getattr(bpy.ops, mod), op)
            try:
                fn(**kw)
                return
            except (AttributeError, RuntimeError) as e:
                last = e
        raise RuntimeError('no importer for .%s (%s)' % (ext, last))
    if ext == 'fbx': first('wm.fbx_import', 'import_scene.fbx', filepath=src)
    elif ext == 'ply': first('wm.ply_import', 'import_mesh.ply', filepath=src)
    elif ext in ('usd', 'usda', 'usdc', 'usdz'): first('wm.usd_import', filepath=src)
    elif ext == 'abc': first('wm.alembic_import', filepath=src)
    elif ext in ('x3d', 'wrl'): first('import_scene.x3d', filepath=src)
    elif ext == '3ds': first('import_scene.max3ds', 'import_scene.autodesk_3ds', filepath=src)
    else: raise RuntimeError('unsupported .%s' % ext)
if not any(o.type == 'MESH' for o in bpy.context.scene.objects):
    raise RuntimeError('the file contains no meshes')
bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB', export_apply=True, export_cameras=False, export_lights=False, export_animations=False)
"#;

fn run_blender(blender: &Path, src: &Path, out: &Path) -> Result<(), String> {
    let mut cmd = Command::new(blender);
    cmd.args([
        "--background",
        "--factory-startup",
        "--python-exit-code",
        "3",
        "--python-expr",
        BLENDER_SCRIPT,
        "--",
    ])
    .arg(src)
    .arg(out);
    run(cmd, out)
}

fn run_assimp(assimp: &Path, src: &Path, out: &Path) -> Result<(), String> {
    let mut cmd = Command::new(assimp);
    cmd.arg("export").arg(src).arg(out).arg("-fglb2");
    run(cmd, out)
}

fn run(mut cmd: Command, out: &Path) -> Result<(), String> {
    let log = out.with_extension("log");
    let log_file = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log_file);
    let mut child = cmd.spawn().map_err(|e| format!("could not start ({e})"))?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timed out after 5 minutes".into());
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    if status.success() && out.is_file() {
        return Ok(());
    }
    let tail = std::fs::read_to_string(&log).unwrap_or_default();
    let tail: Vec<&str> = tail.lines().filter(|l| !l.trim().is_empty()).collect();
    let msg = tail
        .iter()
        .rev()
        .take(3)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join(" | ");
    Err(if msg.is_empty() {
        format!("failed ({status})")
    } else {
        msg
    })
}
