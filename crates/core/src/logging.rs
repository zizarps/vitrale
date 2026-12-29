use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Mutex;

use tracing::level_filters::LevelFilter;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::{CoreError, Engine, FileLogLevel};

const FILE_NAME: &str = "optimizer.log";
const PREVIOUS_NAME: &str = "optimizer.previous.log";
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Starts structured logging: `console` goes to standard error and the
/// configured level goes to a JSON Lines file.
///
/// Call it once per process, after opening the engine.
pub fn init_logging(engine: &Engine, console: LevelFilter) -> Result<(), CoreError> {
    let level = match engine.config().logging.file {
        FileLogLevel::Off => LevelFilter::OFF,
        FileLogLevel::Warn => LevelFilter::WARN,
        FileLogLevel::Info => LevelFilter::INFO,
        FileLogLevel::Debug => LevelFilter::DEBUG,
    };
    let file = if level == LevelFilter::OFF {
        None
    } else {
        let directory = engine.paths().log_directory();
        fs::create_dir_all(&directory).map_err(CoreError::io(&directory))?;
        prune_logs(&directory, MAX_BYTES).map_err(CoreError::io(&directory))?;
        let path = directory.join(FILE_NAME);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(CoreError::io(&path))?;
        Some(
            tracing_subscriber::fmt::layer()
                .json()
                .with_writer(Mutex::new(file))
                .with_filter(level),
        )
    };
    tracing_subscriber::registry()
        .with(file)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(io::stderr)
                .with_filter(console),
        )
        .try_init()
        .map_err(|error| CoreError::Logging(error.to_string()))
}

/// Keeps at most two files: the current one is rotated when it exceeds `max_bytes`.
fn prune_logs(directory: &Path, max_bytes: u64) -> io::Result<()> {
    let current = directory.join(FILE_NAME);
    match fs::metadata(&current) {
        Ok(metadata) if metadata.len() > max_bytes => {
            fs::rename(&current, directory.join(PREVIOUS_NAME))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_keeps_two_files() {
        let directory = tempfile::tempdir().expect("tempdir");
        let current = directory.path().join(FILE_NAME);
        prune_logs(directory.path(), 4).expect("missing file");
        for content in ["first!", "second!"] {
            fs::write(&current, content).expect("write");
            prune_logs(directory.path(), 4).expect("rotate");
            assert!(!current.exists());
        }
        let previous = fs::read_to_string(directory.path().join(PREVIOUS_NAME)).expect("previous");
        assert_eq!(previous, "second!");
        fs::write(&current, "ok").expect("write");
        prune_logs(directory.path(), 4).expect("small file");
        assert!(current.exists());
    }
}
