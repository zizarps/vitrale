//! Removal of temporary files of the current user.
//!
//! Each direct child of a location is one item, and it is removed whole or
//! left alone. An item stays if anything inside is recent, is a link, or
//! cannot be examined.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use optimizer_shared::CleanupReport;

use crate::EngineError;

const DAY: Duration = Duration::from_secs(86_400);

/// Kinds of files, with the days they must have been unused and whether they
/// are included by default.
pub const KINDS: &[(&str, u32, bool)] = &[
    ("temporary_files", 7, true),
    ("crash_dumps", 7, true),
    ("error_reports", 7, true),
    ("thumbnails", 30, false),
    ("shader_cache", 30, false),
];

/// Directories of one kind on this computer.
#[derive(Debug, Clone)]
struct Location {
    kind: &'static str,
    path: PathBuf,
}

fn locations() -> Vec<Location> {
    #[cfg(windows)]
    let (base, list): (_, &[(&str, &str)]) = (
        crate::windows::local_app_data(),
        &[
            ("temporary_files", "Temp"),
            ("crash_dumps", "CrashDumps"),
            ("error_reports", r"Microsoft\Windows\WER\ReportArchive"),
            ("error_reports", r"Microsoft\Windows\WER\ReportQueue"),
            ("shader_cache", "D3DSCache"),
            ("shader_cache", r"NVIDIA\DXCache"),
            ("shader_cache", r"AMD\DxCache"),
        ],
    );
    #[cfg(target_os = "linux")]
    let (base, list): (_, &[(&str, &str)]) = (
        crate::linux::user_directory("XDG_CACHE_HOME", ".cache"),
        &[
            ("thumbnails", "thumbnails/normal"),
            ("thumbnails", "thumbnails/large"),
            ("thumbnails", "thumbnails/x-large"),
            ("thumbnails", "thumbnails/xx-large"),
            ("thumbnails", "thumbnails/fail"),
            ("shader_cache", "mesa_shader_cache"),
            ("shader_cache", "mesa_shader_cache_db"),
            ("shader_cache", "nvidia/GLCache"),
        ],
    );
    #[cfg(not(any(windows, target_os = "linux")))]
    let (base, list): (Option<PathBuf>, &[(&str, &str)]) = (None, &[]);

    base.map_or_else(Vec::new, |base| {
        list.iter()
            .map(|&(kind, path)| Location {
                kind,
                path: base.join(path),
            })
            // A link in place of the directory would lead somewhere else.
            .filter(|location| is_real_directory(&base, &location.path))
            .collect()
    })
}

/// Whether every step from `base` to `path` is a directory and not a link.
fn is_real_directory(base: &Path, path: &Path) -> bool {
    path.ancestors()
        .take_while(|step| *step != base)
        .all(|step| fs::symlink_metadata(step).is_ok_and(|data| data.is_dir() && !is_link(&data)))
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

/// Last time a file was written or placed here. Extracted files keep an old
/// modification date, so the creation date counts too.
fn last_change(metadata: &fs::Metadata) -> io::Result<SystemTime> {
    let modified = metadata.modified()?;
    Ok(metadata
        .created()
        .map_or(modified, |created| created.max(modified)))
}

/// Size of an item, or `None` if it must be left alone.
fn removable_size(path: &Path, before: SystemTime) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = vec![path.to_owned()];
    while let Some(path) = pending.pop() {
        let metadata = fs::symlink_metadata(&path).ok()?;
        if is_link(&metadata) || last_change(&metadata).ok()? > before {
            return None;
        }
        if metadata.is_dir() {
            for entry in fs::read_dir(&path).ok()? {
                pending.push(entry.ok()?.path());
            }
        } else if metadata.is_file() {
            total = total.saturating_add(metadata.len());
        } else {
            // Sockets and pipes belong to running programs.
            return None;
        }
    }
    Some(total)
}

/// Removes an item. Renaming first fails if a program has it open, so a
/// directory in use is not left half deleted.
fn remove(path: &Path) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".removing");
    let renamed = path.with_file_name(name);
    if fs::symlink_metadata(&renamed).is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    fs::rename(path, &renamed)?;
    let result = if fs::symlink_metadata(&renamed)?.is_dir() {
        // The standard library does not follow links here, even if one
        // appears during the operation.
        fs::remove_dir_all(&renamed)
    } else {
        fs::remove_file(&renamed)
    };
    if result.is_err() {
        // Whatever could not be deleted gets its name back.
        let _ = fs::rename(&renamed, path);
    }
    result
}

fn process(locations: &[Location], kind: &(&str, u32, bool), delete: bool) -> CleanupReport {
    let (id, minimum_age_days, default) = *kind;
    let mut report = CleanupReport {
        id: id.to_owned(),
        default,
        locations: Vec::new(),
        minimum_age_days,
        items: 0,
        bytes: 0,
        skipped: 0,
        failed: 0,
    };
    let Some(before) = SystemTime::now().checked_sub(DAY * minimum_age_days) else {
        return report;
    };
    for location in locations.iter().filter(|location| location.kind == id) {
        report.locations.push(location.path.display().to_string());
        let Ok(entries) = fs::read_dir(&location.path) else {
            report.failed += 1;
            continue;
        };
        for entry in entries {
            let Ok(path) = entry.map(|entry| entry.path()) else {
                report.failed += 1;
                continue;
            };
            let Some(size) = removable_size(&path, before) else {
                report.skipped += 1;
                continue;
            };
            if delete && let Err(error) = remove(&path) {
                tracing::debug!(path = %path.display(), %error, "not removed");
                report.failed += 1;
                continue;
            }
            report.items += 1;
            report.bytes = report.bytes.saturating_add(size);
        }
    }
    report
}

fn run(
    locations: &[Location],
    ids: &[String],
    delete: bool,
) -> Result<Vec<CleanupReport>, EngineError> {
    let available = |id: &str| locations.iter().any(|location| location.kind == id);
    if let Some(unknown) = ids
        .iter()
        .find(|id| !KINDS.iter().any(|(kind, ..)| kind == id))
    {
        return Err(EngineError::UnknownItem(unknown.clone()));
    }
    Ok(KINDS
        .iter()
        .filter(|(id, _, default)| {
            available(id)
                && if ids.is_empty() {
                    // Looking shows everything; deleting only the safe set.
                    *default || !delete
                } else {
                    ids.iter().any(|chosen| chosen == id)
                }
        })
        .map(|kind| process(locations, kind, delete))
        .collect())
}

/// Measures what could be removed. An empty list means every kind.
pub fn scan(ids: &[String]) -> Result<Vec<CleanupReport>, EngineError> {
    run(&locations(), ids, false)
}

/// Permanently removes files. An empty list means the default kinds.
///
/// Everything is examined again; an earlier [`scan`] is not trusted.
pub fn clean(ids: &[String]) -> Result<Vec<CleanupReport>, EngineError> {
    crate::ensure_not_elevated()?;
    run(&locations(), ids, true)
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::*;

    fn write(path: &Path, age_days: u32) {
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, [0; 100]).expect("write");
        age(path, age_days);
    }

    /// Changes both dates where the system allows it.
    fn age(path: &Path, days: u32) {
        let time = SystemTime::now() - DAY * days;
        let times = fs::FileTimes::new().set_modified(time);
        #[cfg(windows)]
        let times = {
            use std::os::windows::fs::FileTimesExt;
            times.set_created(time)
        };
        let mut options = File::options();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES, and backup semantics to open directories.
            options.access_mode(0x100).custom_flags(0x0200_0000);
        }
        #[cfg(not(windows))]
        options.read(true);
        options
            .open(path)
            .and_then(|file| file.set_times(times))
            .expect("set times");
    }

    fn before(days: u32) -> SystemTime {
        SystemTime::now() - DAY * days
    }

    #[cfg(windows)]
    #[test]
    fn only_old_items_are_removed_and_whole() {
        let root = tempfile::tempdir().expect("tempdir");
        let path = root.path();
        write(&path.join("old.tmp"), 30);
        write(&path.join("new.tmp"), 0);
        write(&path.join("old").join("a"), 30);
        age(&path.join("old"), 30);
        write(&path.join("mixed").join("old"), 30);
        write(&path.join("mixed").join("new"), 1);
        age(&path.join("mixed"), 30);

        let locations = [Location {
            kind: "temporary_files",
            path: path.to_owned(),
        }];
        let scan = run(&locations, &[], false).expect("scan").remove(0);
        assert_eq!((scan.items, scan.bytes, scan.skipped), (2, 200, 2));
        assert!(path.join("old.tmp").exists());

        let clean = run(&locations, &[], true).expect("clean").remove(0);
        assert_eq!((clean.items, clean.bytes, clean.failed), (2, 200, 0));
        assert!(!path.join("old.tmp").exists() && !path.join("old").exists());
        assert!(path.join("new.tmp").exists() && path.join("mixed").join("old").exists());
    }

    #[test]
    fn recent_items_stay() {
        let root = tempfile::tempdir().expect("tempdir");
        write(&root.path().join("file"), 0);
        assert_eq!(removable_size(&root.path().join("file"), before(7)), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_in_use_is_reported_and_kept() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = tempfile::tempdir().expect("tempdir");
        let file = root.path().join("dir").join("open");
        write(&file, 30);
        age(&root.path().join("dir"), 30);
        let _open = File::options()
            .read(true)
            .share_mode(1)
            .open(&file)
            .expect("open");
        let locations = [Location {
            kind: "temporary_files",
            path: root.path().to_owned(),
        }];
        let report = run(&locations, &[], true).expect("clean").remove(0);
        assert_eq!((report.items, report.bytes, report.failed), (0, 0, 1));
        assert!(file.exists());
    }

    /// Creates a directory link. Junctions need no privileges on Windows.
    fn link(target: &Path, link: &Path) {
        #[cfg(windows)]
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([link, target])
                .output()
                .expect("mklink")
                .status
                .success()
        );
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).expect("symlink");
    }

    #[test]
    fn links_are_never_followed() {
        let root = tempfile::tempdir().expect("tempdir");
        let outside = root.path().join("outside");
        write(&outside.join("precious"), 30);
        let base = root.path().join("base");
        fs::create_dir_all(base.join("Temp").join("item")).expect("directory");
        link(&outside, &base.join("Temp").join("item").join("link"));
        // Every date passes, so only the link protects the target.
        let future = SystemTime::now() + DAY;
        assert_eq!(
            removable_size(&base.join("Temp").join("item"), future),
            None
        );
        assert!(removable_size(&outside, future).is_some());

        link(&outside, &base.join("Linked"));
        assert!(is_real_directory(&base, &base.join("Temp")));
        assert!(!is_real_directory(&base, &base.join("Linked")));
        assert!(!is_real_directory(&base, &base.join("Missing")));
        assert!(outside.join("precious").exists());
    }

    #[test]
    fn unknown_kinds_are_refused() {
        assert!(matches!(
            run(&[], &["C:/".to_owned()], true),
            Err(EngineError::UnknownItem(_))
        ));
    }
}
