use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Replaces a file so that readers see either the old or the new content.
///
/// The new content is flushed to a temporary file in the same directory and
/// then renamed, so a crash or a full disk never leaves a truncated file.
pub fn write_atomic(path: &Path, content: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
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
