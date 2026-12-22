//! Finding files referenced by a model (textures, `.mtl`, `.bin`) and
//! unpacking ZIP/KMZ downloads safely.
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use crate::AssetError;

/// Largest total size unpacked from one archive (zip-bomb guard).
const MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;

/// Resolves paths relative to the folder of the main model file.
pub struct Files {
    pub base: PathBuf,
    /// Folder that bounds lookups (the unpacked archive or the model's folder).
    pub root: PathBuf,
}

impl Files {
    pub fn new(main: &Path) -> Self {
        let base = main.parent().map(Path::to_path_buf).unwrap_or_default();
        Self {
            root: base.clone(),
            base,
        }
    }

    pub fn with_root(main: &Path, root: &Path) -> Self {
        Self {
            base: main.parent().map(Path::to_path_buf).unwrap_or_default(),
            root: root.to_path_buf(),
        }
    }

    /// Read a referenced file. Tries the path as written, URL-decoded,
    /// case-insensitively, then by file name anywhere under the root (texture
    /// folders are often renamed when models are zipped).
    pub fn read(&self, reference: &str) -> Option<Vec<u8>> {
        let r = clean_reference(reference);
        if r.is_empty() {
            return None;
        }
        let rel = Path::new(&r);
        let candidates = if rel.is_absolute() {
            vec![rel.to_path_buf()]
        } else {
            vec![self.base.join(rel), self.root.join(rel)]
        };
        for c in &candidates {
            if let Some(p) = normalize_within(c, &self.root, rel.is_absolute()) {
                if p.is_file() {
                    return fs::read(p).ok();
                }
            }
        }
        let name = rel.file_name()?.to_string_lossy().to_lowercase();
        find_by_name(&self.root, &name, 0).and_then(|p| fs::read(p).ok())
    }
}

/// Strip `file://`, URL-decode, unify separators.
pub fn clean_reference(r: &str) -> String {
    let r = r.trim();
    let r = r
        .strip_prefix("file:///")
        .or_else(|| r.strip_prefix("file://"))
        .unwrap_or(r);
    let r = percent_decode(r).replace('\\', "/");
    // Windows absolute paths from the exporting machine are useless here;
    // keep only the file name so the by-name search can find it.
    if r.len() > 2 && r.as_bytes()[1] == b':' {
        return r.rsplit('/').next().unwrap_or("").to_string();
    }
    r
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolve `.`/`..` lexically. Relative references must stay under `root`.
fn normalize_within(p: &Path, root: &Path, absolute_ok: bool) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    if absolute_ok || out.starts_with(root) {
        Some(out)
    } else {
        None
    }
}

fn find_by_name(dir: &Path, lower_name: &str, depth: usize) -> Option<PathBuf> {
    if depth > 6 {
        return None;
    }
    let entries: Vec<_> = fs::read_dir(dir).ok()?.flatten().collect();
    for e in &entries {
        let p = e.path();
        if p.is_file()
            && p.file_name()
                .is_some_and(|n| n.to_string_lossy().to_lowercase() == lower_name)
        {
            return Some(p);
        }
    }
    for e in &entries {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_by_name(&p, lower_name, depth + 1) {
                return Some(f);
            }
        }
    }
    None
}

/// A temporary folder removed when dropped.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> std::io::Result<Self> {
        let p = std::env::temp_dir().join(format!("{prefix}-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&p)?;
        Ok(Self(p))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Unpack a ZIP/KMZ into `dest`. Entries that would escape `dest` are
/// skipped; total size and entry count are bounded.
pub fn unzip(bytes: &[u8], dest: &Path) -> Result<Vec<PathBuf>, AssetError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| AssetError::Parse(format!("not a valid ZIP archive ({e})")))?;
    if zip.len() > MAX_ENTRIES {
        return Err(AssetError::Parse(format!(
            "the archive has too many files ({})",
            zip.len()
        )));
    }
    let mut total = 0u64;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| AssetError::Parse(e.to_string()))?;
        let Some(name) = f.enclosed_name() else {
            continue;
        };
        let target = dest.join(name);
        if f.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        total += f.size();
        if total > MAX_UNPACKED {
            return Err(AssetError::Parse(
                "the archive is too large to unpack (over 2 GB)".into(),
            ));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut buf = Vec::with_capacity(f.size().min(64 << 20) as usize);
        (&mut f).take(MAX_UNPACKED).read_to_end(&mut buf)?;
        fs::write(&target, buf)?;
        out.push(target);
    }
    Ok(out)
}

/// All files under a folder (depth-limited).
pub fn walk(dir: &Path) -> Vec<PathBuf> {
    fn go(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 8 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                go(&p, depth + 1, out);
            } else {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    go(dir, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_cleaned() {
        assert_eq!(
            clean_reference("file:///C:/Users/x/My%20Tex.jpg"),
            "My Tex.jpg"
        );
        assert_eq!(clean_reference("tex%20a/b.png"), "tex a/b.png");
        assert_eq!(clean_reference("sub\\a.png"), "sub/a.png");
        assert_eq!(clean_reference("100%"), "100%");
    }

    #[test]
    fn lookups_stay_inside_the_root_and_find_renamed_folders() {
        let t = TempDir::new("hds-files-test").unwrap();
        fs::create_dir_all(t.path().join("model/textures")).unwrap();
        fs::write(t.path().join("model/textures/Wood.JPG"), b"x").unwrap();
        fs::write(t.path().join("model/m.dae"), b"").unwrap();
        let f = Files::with_root(&t.path().join("model/m.dae"), t.path());
        assert_eq!(f.read("textures/Wood.JPG").as_deref(), Some(&b"x"[..]));
        assert_eq!(
            f.read("chair/wood.jpg").as_deref(),
            Some(&b"x"[..]),
            "found by name"
        );
        assert!(
            f.read("../../../../etc/hosts").is_none() || cfg!(windows),
            "no escaping the root"
        );
    }
}
