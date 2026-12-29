use std::fs;
use std::io::Write;
use std::path::Path;

use crate::CoreError;

/// Replaces a file so that readers see either the old or the new content.
///
/// The new content is flushed to a temporary file in the same directory and
/// then renamed, so a crash or a full disk never leaves a truncated file.
pub(crate) fn write_atomic(path: &Path, content: &[u8]) -> Result<(), CoreError> {
    let directory = path
        .parent()
        .ok_or_else(|| CoreError::DataDirectory(path.display().to_string()))?;
    fs::create_dir_all(directory).map_err(CoreError::io(directory))?;
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(CoreError::io(directory))?;
    file.write_all(content).map_err(CoreError::io(path))?;
    file.as_file().sync_all().map_err(CoreError::io(path))?;
    file.persist(path)
        .map_err(|error| CoreError::io(path)(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_content_and_leaves_no_temporary_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("nested").join("file");
        write_atomic(&path, b"first").expect("first write");
        write_atomic(&path, b"second").expect("second write");
        assert_eq!(fs::read(&path).expect("read"), b"second");
        let parent = path.parent().expect("parent");
        assert_eq!(fs::read_dir(parent).expect("list").count(), 1);
    }

    #[test]
    fn failure_keeps_the_previous_state() {
        let directory = tempfile::tempdir().expect("tempdir");
        // The target is a directory with content, so it cannot be replaced.
        let path = directory.path().join("target");
        fs::create_dir(&path).expect("directory");
        fs::write(path.join("keep"), "x").expect("content");
        assert!(write_atomic(&path, b"new").is_err());
        assert_eq!(fs::read(path.join("keep")).expect("read"), b"x");
        assert_eq!(fs::read_dir(directory.path()).expect("list").count(), 1);
    }
}
