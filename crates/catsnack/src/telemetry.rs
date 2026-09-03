use chrono::{DateTime, SecondsFormat, Utc};
use file_rotate::{ContentLimit, FileRotate, compression::Compression, suffix::AppendCount};
use fs2::FileExt;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const CONFIG_BYTES_LIMIT: u64 = 1024 * 1024;
const DEFAULT_MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
const DEFAULT_MAX_FILES: usize = 5;

/// Best-effort record of one command invocation.
pub struct Session {
    destination: Option<Destination>,
    invocation: String,
    started: Instant,
}

#[derive(Clone)]
struct Destination {
    directory: PathBuf,
    max_file_bytes: usize,
    max_files: usize,
}

#[derive(Deserialize, Default)]
struct ConfigFile {
    telemetry: Option<TelemetryConfig>,
}

#[derive(Deserialize, Default)]
struct TelemetryConfig {
    mode: Option<Mode>,
    max_file_bytes: Option<usize>,
    max_files: Option<usize>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Off,
    Full,
}

impl Session {
    /// Attempts to start telemetry without changing command behavior on failure.
    pub fn start(arguments: &[OsString]) -> Self {
        let now = Utc::now();
        let invocation = invocation_id(now);
        let started = Instant::now();
        let Some(root) = config_root() else {
            return Self::disabled(invocation, started);
        };
        let Some(destination) = load_destination(&root) else {
            return Self::disabled(invocation, started);
        };
        let current_dir = std::env::current_dir().ok();
        let line = start_line(now, &invocation, current_dir.as_deref(), arguments);
        if write_event(&destination, line.as_bytes()).is_err() {
            return Self::disabled(invocation, started);
        }
        Self {
            destination: Some(destination),
            invocation,
            started,
        }
    }

    /// Attempts to record a normal command exit.
    pub fn finish(&self, exit_code: i32) {
        let Some(destination) = self.destination.as_ref() else {
            return;
        };
        let line = finish_line(
            Utc::now(),
            &self.invocation,
            exit_code,
            self.started.elapsed().as_millis(),
        );
        let _ = write_event(destination, line.as_bytes());
    }

    fn disabled(invocation: String, started: Instant) -> Self {
        Self {
            destination: None,
            invocation,
            started,
        }
    }
}

fn config_root() -> Option<PathBuf> {
    #[allow(deprecated)]
    std::env::home_dir().map(|home| home.join(".catsnack"))
}

fn load_destination(root: &Path) -> Option<Destination> {
    let mut file = File::open(root.join("config.toml")).ok()?;
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(CONFIG_BYTES_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > CONFIG_BYTES_LIMIT {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    let config: ConfigFile = toml::from_str(text).ok()?;
    let telemetry = config.telemetry?;
    if !matches!(telemetry.mode, Some(Mode::Full)) {
        return None;
    }
    let max_file_bytes = telemetry.max_file_bytes.unwrap_or(DEFAULT_MAX_FILE_BYTES);
    let max_files = telemetry.max_files.unwrap_or(DEFAULT_MAX_FILES);
    if max_file_bytes == 0 || max_files == 0 {
        return None;
    }
    Some(Destination {
        directory: root.join("telemetry"),
        max_file_bytes,
        max_files,
    })
}

fn write_event(destination: &Destination, line: &[u8]) -> io::Result<()> {
    create_private_directory(&destination.directory)?;
    let lock_path = destination.directory.join("commands.lock");
    let lock = open_private_append(&lock_path)?;
    lock.lock_exclusive()?;
    let result = write_event_locked(destination, line);
    let unlock = FileExt::unlock(&lock);
    result.and(unlock)
}

fn write_event_locked(destination: &Destination, line: &[u8]) -> io::Result<()> {
    let log_path = destination.directory.join("commands.log");
    prepare_rotation_paths(destination, &log_path)?;
    let open_options = private_append_options();
    let mut writer = FileRotate::new(
        &log_path,
        AppendCount::new(destination.max_files.saturating_sub(1)),
        ContentLimit::BytesSurpassed(destination.max_file_bytes),
        Compression::None,
        Some(open_options.clone()),
    );
    writer.write_all(line)?;
    writer.flush()?;
    let archives = writer.log_paths();
    drop(writer);
    set_private_file_permissions(&log_path)?;
    for archive in archives {
        set_private_file_permissions(&archive)?;
    }
    Ok(())
}

fn prepare_rotation_paths(destination: &Destination, log_path: &Path) -> io::Result<()> {
    let active_exists = match fs::symlink_metadata(log_path) {
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "telemetry log is not a regular file",
            ));
        }
        Ok(_) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };

    let mut seen_suffixes = BTreeSet::new();
    let mut archives = Vec::new();
    for entry in fs::read_dir(&destination.directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(suffix) = archive_suffix(name)? else {
            continue;
        };
        if !entry.file_type()?.is_file() || !seen_suffixes.insert(suffix) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "telemetry archive path is not a canonical regular file",
            ));
        }
        archives.push((suffix, entry.path()));
    }

    for (_, path) in archives
        .iter()
        .filter(|(suffix, _)| *suffix >= destination.max_files)
    {
        fs::remove_file(path)?;
    }
    if active_exists {
        set_private_file_permissions(log_path)?;
    }
    for (_, path) in archives
        .iter()
        .filter(|(suffix, _)| *suffix < destination.max_files)
    {
        set_private_file_permissions(path)?;
    }
    Ok(())
}

fn archive_suffix(name: &str) -> io::Result<Option<usize>> {
    let Some(mut suffix) = name.strip_prefix("commands.log.") else {
        return Ok(None);
    };
    if let Some(uncompressed) = suffix.strip_suffix(".gz") {
        suffix = uncompressed;
    }
    let Ok(number) = suffix.parse::<usize>() else {
        return Ok(None);
    };
    if number == 0 || number.to_string() != suffix {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "telemetry archive suffix is not canonical",
        ));
    }
    Ok(Some(number))
}

fn create_private_directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    set_private_directory_permissions(path)
}

fn open_private_append(path: &Path) -> io::Result<File> {
    let file = private_append_options().open(path)?;
    set_private_file_permissions(path)?;
    Ok(file)
}

fn private_append_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

#[cfg(unix)]
fn set_private_directory_permissions(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn set_private_directory_permissions(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn set_private_file_permissions(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_file_permissions(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn invocation_id(now: DateTime<Utc>) -> String {
    format!(
        "{}-{}",
        now.timestamp_nanos_opt().unwrap_or_default(),
        std::process::id()
    )
}

fn start_line(
    timestamp: DateTime<Utc>,
    invocation: &str,
    current_dir: Option<&Path>,
    arguments: &[OsString],
) -> String {
    let (cwd, cwd_lossy) = match current_dir {
        Some(path) => quote_os(path.as_os_str()),
        None => ("null".to_owned(), false),
    };
    let mut lossy = cwd_lossy;
    let argv = arguments
        .iter()
        .map(|argument| {
            let (quoted, argument_lossy) = quote_os(argument);
            lossy |= argument_lossy;
            quoted
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{} format=1 event=START invocation={} tool=catsnack version={} pid={} cwd={} argv=[{}] lossy={}\n",
        timestamp.to_rfc3339_opts(SecondsFormat::Millis, true),
        invocation,
        env!("CARGO_PKG_VERSION"),
        std::process::id(),
        cwd,
        argv,
        lossy,
    )
}

fn finish_line(
    timestamp: DateTime<Utc>,
    invocation: &str,
    exit_code: i32,
    duration_ms: u128,
) -> String {
    format!(
        "{} format=1 event=FINISH invocation={} exit={} duration_ms={}\n",
        timestamp.to_rfc3339_opts(SecondsFormat::Millis, true),
        invocation,
        exit_code,
        duration_ms,
    )
}

fn quote_os(value: &OsStr) -> (String, bool) {
    match value.to_str() {
        Some(value) => (quote(value), false),
        None => (quote(&value.to_string_lossy()), true),
    }
}

fn quote(value: &str) -> String {
    serde_json::to_string(value).expect("strings always serialize")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn event_lines_have_stable_escaped_text() {
        let timestamp = Utc
            .with_ymd_and_hms(2026, 8, 29, 18, 22, 1)
            .single()
            .expect("valid timestamp")
            + chrono::Duration::milliseconds(123);
        let arguments = vec![
            OsString::from("catsnack"),
            OsString::from("line\nbreak"),
            OsString::from("quote\"slash\\"),
        ];

        let start = start_line(
            timestamp,
            "123-7",
            Some(Path::new("working directory")),
            &arguments,
        );
        assert_eq!(
            start,
            format!(
                "2026-08-29T18:22:01.123Z format=1 event=START invocation=123-7 tool=catsnack version={} pid={} cwd=\"working directory\" argv=[\"catsnack\",\"line\\nbreak\",\"quote\\\"slash\\\\\"] lossy=false\n",
                env!("CARGO_PKG_VERSION"),
                std::process::id(),
            )
        );
        assert_eq!(
            finish_line(timestamp, "123-7", 2, 45),
            "2026-08-29T18:22:01.123Z format=1 event=FINISH invocation=123-7 exit=2 duration_ms=45\n"
        );
    }

    #[test]
    fn zero_retention_values_disable_telemetry() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(
            temp.path().join("config.toml"),
            "[telemetry]\nmode = \"full\"\nmax_file_bytes = 0\n",
        )
        .expect("configuration fixture");

        assert!(load_destination(temp.path()).is_none());

        fs::write(
            temp.path().join("config.toml"),
            "[telemetry]\nmode = \"full\"\nmax_files = 0\n",
        )
        .expect("configuration fixture");

        assert!(load_destination(temp.path()).is_none());
    }

    #[test]
    fn full_mode_uses_bounded_defaults() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(
            temp.path().join("config.toml"),
            "[telemetry]\nmode = \"full\"\n",
        )
        .expect("configuration fixture");

        let destination = load_destination(temp.path()).expect("enabled telemetry");
        assert_eq!(destination.max_file_bytes, DEFAULT_MAX_FILE_BYTES);
        assert_eq!(destination.max_files, DEFAULT_MAX_FILES);
    }

    #[test]
    fn oversized_configuration_disables_telemetry() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(
            temp.path().join("config.toml"),
            vec![b' '; CONFIG_BYTES_LIMIT as usize + 1],
        )
        .expect("oversized configuration fixture");

        assert!(load_destination(temp.path()).is_none());
    }

    #[test]
    fn complete_event_buffers_rotate_without_exceeding_the_file_count() {
        let temp = tempfile::tempdir().expect("temporary root");
        let destination = Destination {
            directory: temp.path().join("telemetry"),
            max_file_bytes: 10,
            max_files: 3,
        };

        for line in [
            &b"first-line\n"[..],
            &b"second-line\n"[..],
            &b"third-line\n"[..],
            &b"fourth-line\n"[..],
        ] {
            write_event(&destination, line).expect("event write");
        }

        let files: Vec<_> = fs::read_dir(&destination.directory)
            .expect("telemetry directory")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("commands.log")
            })
            .collect();
        assert!(files.len() <= destination.max_files);
        for file in files {
            let text = fs::read_to_string(file.path()).expect("text log");
            assert!(text.ends_with('\n'));
            assert_eq!(text.lines().count(), 1);
        }
    }

    #[test]
    fn one_file_retention_keeps_only_the_active_log() {
        let temp = tempfile::tempdir().expect("temporary root");
        let destination = Destination {
            directory: temp.path().join("telemetry"),
            max_file_bytes: 1,
            max_files: 1,
        };

        write_event(&destination, b"first\n").expect("first event");
        write_event(&destination, b"second\n").expect("second event");

        assert!(destination.directory.join("commands.log").is_file());
        assert!(!destination.directory.join("commands.log.1").exists());
    }

    #[test]
    fn very_large_file_count_does_not_expand_work_per_event() {
        let temp = tempfile::tempdir().expect("temporary root");
        let destination = Destination {
            directory: temp.path().join("telemetry"),
            max_file_bytes: 1024,
            max_files: usize::MAX,
        };

        write_event(&destination, b"one event\n").expect("event write");

        assert_eq!(
            fs::read_to_string(destination.directory.join("commands.log")).expect("active log"),
            "one event\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn non_unicode_os_strings_are_marked_lossy() {
        use std::os::unix::ffi::OsStringExt;

        let value = OsString::from_vec(vec![b'a', 0xff, b'b']);
        let (quoted, lossy) = quote_os(&value);

        assert_eq!(quoted, "\"a�b\"");
        assert!(lossy);
    }

    #[cfg(windows)]
    #[test]
    fn non_unicode_os_strings_are_marked_lossy() {
        use std::os::windows::ffi::OsStringExt;

        let value = OsString::from_wide(&[b'a' as u16, 0xd800, b'b' as u16]);
        let (quoted, lossy) = quote_os(&value);

        assert_eq!(quoted, "\"a�b\"");
        assert!(lossy);
    }

    #[cfg(unix)]
    #[test]
    fn telemetry_storage_has_private_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().expect("temporary root");
        let destination = Destination {
            directory: temp.path().join("telemetry"),
            max_file_bytes: 1,
            max_files: 2,
        };

        write_event(&destination, b"first event\n").expect("first event");
        write_event(&destination, b"second event\n").expect("second event");

        assert_eq!(
            fs::metadata(&destination.directory)
                .expect("telemetry directory")
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        for name in ["commands.lock", "commands.log", "commands.log.1"] {
            assert_eq!(
                fs::metadata(destination.directory.join(name))
                    .expect("telemetry file")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn existing_logs_are_hardened_when_telemetry_resumes() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().expect("temporary root");
        let destination = Destination {
            directory: temp.path().join("telemetry"),
            max_file_bytes: 1024,
            max_files: 2,
        };
        fs::create_dir(&destination.directory).expect("telemetry directory");
        for name in ["commands.log", "commands.log.1"] {
            let path = destination.directory.join(name);
            fs::write(&path, b"existing event\n").expect("existing telemetry file");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
                .expect("permissive fixture mode");
        }

        write_event(&destination, b"new event\n").expect("event write");

        for name in ["commands.log", "commands.log.1"] {
            assert_eq!(
                fs::metadata(destination.directory.join(name))
                    .expect("telemetry file")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }
}
