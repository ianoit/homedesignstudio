//! Crash and error log in the app data folder (`logs/home-design-studio.log`,
//! rotated at 1 MB). Panics and UI errors are written here so problems can be
//! reported; nothing leaves the computer.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG: OnceLock<PathBuf> = OnceLock::new();
const MAX_BYTES: u64 = 1 << 20;

/// Civil date and time (UTC) from Unix seconds.
fn timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's days-to-civil algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

pub fn path() -> Option<&'static Path> {
    LOG.get().map(PathBuf::as_path)
}

/// Append one entry. Never fails loudly: logging must not break the app.
pub fn write(kind: &str, message: &str) {
    let Some(file) = LOG.get() else { return };
    if std::fs::metadata(file)
        .map(|m| m.len() > MAX_BYTES)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(file, file.with_extension("log.1"));
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(
            f,
            "[{}] {kind} v{}: {}",
            timestamp(now),
            env!("CARGO_PKG_VERSION"),
            message.trim_end()
        );
    }
}

/// Start logging into `data_dir/logs` and record panics (then let the
/// default handler run as usual).
pub fn init(data_dir: &Path) {
    let dir = data_dir.join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let _ = LOG.set(dir.join("home-design-studio.log"));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        write("PANIC", &format!("{info}\n{bt}"));
        default(info);
    }));
}

#[cfg(test)]
mod tests {
    #[test]
    fn timestamps_are_civil_utc() {
        assert_eq!(super::timestamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(super::timestamp(1_798_000_000), "2026-12-23 04:26:40Z");
        assert_eq!(super::timestamp(951_782_400), "2000-02-29 00:00:00Z");
    }
}
