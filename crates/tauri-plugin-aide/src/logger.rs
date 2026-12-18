//! The logger behind the [`log`] crate: a rotating file, the console, and the
//! user interface.

use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use aide_core::{
    logging::{LogBuffer, LogLevel, LogRecord},
    protocol::EVENT_LOG,
};
use log::{Level, LevelFilter, Log, Metadata, Record};
use tauri::{AppHandle, Emitter, Runtime};

const MAX_FILE_SIZE: u64 = 5 * 1024 * 1024;
/// Log files kept in total.
const FILES: usize = 3;
/// Crates below aIDE that only log when something is wrong; what they say
/// about every event would drown the rest, or cause the next event.
const QUIET: &[&str] = &[
    "tauri", "wry", "tao", "muda", "zbus", "tracing", "polling", "async_io",
];

thread_local! {
    /// Set while a record goes out, as that may log again.
    static LOGGING: Cell<bool> = const { Cell::new(false) };
}

/// `app.log`, which moves on to `app.1.log` and so on when it gets too big.
struct RotatingFile {
    path: PathBuf,
    file: File,
    size: u64,
    max_size: u64,
}

impl RotatingFile {
    fn open(path: PathBuf, max_size: u64) -> io::Result<Self> {
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(Self {
            path,
            file,
            size,
            max_size,
        })
    }

    fn write_line(&mut self, line: &str) -> io::Result<()> {
        let length = line.len() as u64 + 1;
        if self.size > 0 && self.size + length > self.max_size {
            self.rotate()?;
        }
        self.size += length;
        writeln!(self.file, "{line}")
    }

    fn rotate(&mut self) -> io::Result<()> {
        let numbered = |number: usize| match number {
            0 => self.path.clone(),
            _ => self.path.with_extension(format!("{number}.log")),
        };
        for number in (1..FILES).rev() {
            let from = numbered(number - 1);
            if from.exists() {
                fs::rename(from, numbered(number))?;
            }
        }
        *self = Self::open(self.path.clone(), self.max_size)?;
        Ok(())
    }
}

struct Output {
    buffer: LogBuffer,
    file: Option<RotatingFile>,
    next_sequence: u64,
}

type Emit = Box<dyn Fn(&LogRecord) + Send + Sync>;

struct Shared {
    output: Mutex<Output>,
    level: LevelFilter,
    console: bool,
    emit: Emit,
}

/// Access to what was logged.
#[derive(Clone)]
pub struct Logger {
    shared: Arc<Shared>,
    path: Option<PathBuf>,
}

impl Logger {
    fn new(file: PathBuf, level: LevelFilter, console: bool, emit: Emit) -> Self {
        let opened = RotatingFile::open(file.clone(), MAX_FILE_SIZE)
            .inspect_err(|error| {
                eprintln!("Could not open the log file {}: {error}", file.display())
            })
            .ok();
        let path = opened.is_some().then_some(file);
        let output = Output {
            buffer: LogBuffer::default(),
            file: opened,
            next_sequence: 1,
        };
        Self {
            shared: Arc::new(Shared {
                output: Mutex::new(output),
                level,
                console,
                emit,
            }),
            path,
        }
    }

    fn output(&self) -> MutexGuard<'_, Output> {
        self.shared
            .output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The log file, if it could be opened.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn records(&self) -> Vec<LogRecord> {
        self.output().buffer.records().cloned().collect()
    }

    pub fn write(&self, level: LogLevel, logger: &str, message: String) {
        if LOGGING.replace(true) {
            return;
        }
        let record = {
            let mut output = self.output();
            let record = LogRecord {
                sequence: output.next_sequence,
                level,
                timestamp: chrono::Utc::now(),
                logger: logger.to_owned(),
                message,
            };
            output.next_sequence += 1;
            let line = record.to_line();
            if self.shared.console {
                // There may be no console, which is no reason to panic.
                let _ = writeln!(io::stderr(), "{line}");
            }
            if let Some(file) = &mut output.file
                && let Err(error) = file.write_line(&line)
            {
                let _ = writeln!(io::stderr(), "Could not write to the log file: {error}");
            }
            output.buffer.push(record.clone());
            record
        };
        (self.shared.emit)(&record);
        LOGGING.set(false);
    }
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let root = metadata
            .target()
            .split([':', '_'])
            .next()
            .unwrap_or_default();
        let quiet = QUIET.contains(&root) && !metadata.target().starts_with("tauri_plugin_aide");
        metadata.level() <= self.shared.level && (!quiet || metadata.level() <= Level::Warn)
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            self.write(
                LogLevel::of(record),
                record.target(),
                record.args().to_string(),
            );
        }
    }

    fn flush(&self) {}
}

/// Starts logging to `<directory>/<application>.log`.
pub fn init<R: Runtime>(
    app: &AppHandle<R>,
    directory: &Path,
    application: &str,
    level: LevelFilter,
    console: bool,
) -> Logger {
    let handle = app.clone();
    let emit = Box::new(move |record: &LogRecord| {
        // Fails while there is no window yet; it gets the records at start.
        let _ = handle.emit(EVENT_LOG, record);
    });
    let file = directory.join(format!("{application}.log"));
    let logger = Logger::new(file, level, console, emit);
    if log::set_boxed_logger(Box::new(logger.clone())).is_ok() {
        log::set_max_level(level);
    } else {
        eprintln!("The application has its own logger; aIDE only logs its user interface");
    }
    if let Some(path) = logger.path() {
        log::info!("Configured logger to log to file {}", path.display());
    }
    logger
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logger(directory: &Path) -> Logger {
        Logger::new(
            directory.join("app.log"),
            LevelFilter::Debug,
            false,
            Box::new(|_| {}),
        )
    }

    fn log(logger: &Logger, level: Level, target: &str) {
        logger.log(
            &Record::builder()
                .level(level)
                .target(target)
                .args(format_args!("text"))
                .build(),
        );
    }

    #[test]
    fn records_go_to_the_file_and_the_buffer() {
        let directory = tempfile::tempdir().unwrap();
        let logger = logger(directory.path());
        log(&logger, Level::Info, "demo");
        log(&logger, Level::Trace, "demo");
        logger.write(LogLevel::Critical, "ui", "bad".into());
        let records = logger.records();
        assert_eq!(
            records.iter().map(|r| r.sequence).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(records[1].level, LogLevel::Critical);
        let text = fs::read_to_string(logger.path().unwrap()).unwrap();
        assert!(
            text.contains("demo - text\n") && text.contains("critical"),
            "{text}"
        );
    }

    #[test]
    fn libraries_below_only_warn() {
        let directory = tempfile::tempdir().unwrap();
        let logger = logger(directory.path());
        log(&logger, Level::Info, "tauri::manager");
        log(&logger, Level::Info, "wry");
        assert!(logger.records().is_empty());
        log(&logger, Level::Warn, "tauri::manager");
        log(&logger, Level::Info, "tauri_plugin_aide::window");
        assert_eq!(logger.records().len(), 2);
    }

    #[test]
    fn logging_while_logging_is_dropped() {
        let directory = tempfile::tempdir().unwrap();
        let logger = Logger::new(
            directory.path().join("app.log"),
            LevelFilter::Trace,
            false,
            Box::new(|_| LOGGING.with(|logging| assert!(logging.get()))),
        );
        log(&logger, Level::Info, "demo");
        log(&logger, Level::Info, "demo");
        assert_eq!(logger.records().len(), 2);
    }

    #[test]
    fn the_file_rotates() {
        let directory = tempfile::tempdir().unwrap();
        let mut file = RotatingFile::open(directory.path().join("app.log"), 10).unwrap();
        for line in ["one long", "two long", "three long", "four long"] {
            file.write_line(line).unwrap();
        }
        let read = |name: &str| fs::read_to_string(directory.path().join(name)).unwrap();
        assert_eq!(read("app.log"), "four long\n");
        assert_eq!(read("app.1.log"), "three long\n");
        assert_eq!(read("app.2.log"), "two long\n");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), FILES);
    }
}
