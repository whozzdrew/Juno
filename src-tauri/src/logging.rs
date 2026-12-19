use juno_core::security::SecretRedactor;
use juno_core::settings::LogLevel;
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, RwLock};
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Registry, fmt::MakeWriter, reload};

const PANIC_LOG_MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStatus {
    pub active_level: String,
    pub env_override: bool,
}

pub type LogFilterHandle = reload::Handle<EnvFilter, Registry>;

/// Holds the rotating file appender guard and reloadable tracing filter handle.
pub struct LogController {
    _guard: Option<WorkerGuard>,
    filter: Option<LogFilterHandle>,
    env_override: bool,
    active_level: RwLock<String>,
}

impl LogController {
    #[cfg(test)]
    pub fn for_testing(
        filter: LogFilterHandle,
        initial_level: LogLevel,
        env_override: bool,
    ) -> Self {
        Self {
            _guard: None,
            filter: Some(filter),
            env_override,
            active_level: RwLock::new(if env_override {
                "RUST_LOG".to_owned()
            } else {
                initial_level.as_str().to_owned()
            }),
        }
    }

    /// Dynamically reloads the active `EnvFilter` unless overridden by `RUST_LOG`.
    pub fn apply_level(&self, level: LogLevel) -> Result<bool, String> {
        if self.env_override {
            tracing::info!(
                requested = level.as_str(),
                "RUST_LOG is set; saved log_level will apply when RUST_LOG is unset"
            );
            return Ok(false);
        }
        let Some(ref filter) = self.filter else {
            return Ok(false);
        };
        filter
            .reload(EnvFilter::new(level.as_str()))
            .map_err(|e| format!("Failed to reload log filter: {e}"))?;
        let mut active = self.active_level.write().unwrap_or_else(|e| e.into_inner());
        *active = level.as_str().to_owned();
        Ok(true)
    }

    pub fn status(&self) -> LogStatus {
        let active_level = self
            .active_level
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        LogStatus {
            active_level,
            env_override: self.env_override,
        }
    }
}

/// `MakeWriter` wrapper ensuring every line written to disk passes through `SecretRedactor`.
#[derive(Clone)]
struct RedactingMakeWriter {
    inner: NonBlocking,
    redactor: Arc<SecretRedactor>,
}

struct RedactingWriter {
    inner: NonBlocking,
    redactor: Arc<SecretRedactor>,
    buf: Vec<u8>,
}

impl<'a> MakeWriter<'a> for RedactingMakeWriter {
    type Writer = RedactingWriter;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter {
            inner: self.inner.clone(),
            redactor: self.redactor.clone(),
            buf: Vec::new(),
        }
    }
}

impl Write for RedactingWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.buf.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&self.buf);
        let safe = self.redactor.redact(&text);
        let mut inner = self.inner.clone();
        inner.write_all(safe.as_bytes())?;
        inner.flush()?;
        self.buf.clear();
        Ok(())
    }
}

impl Drop for RedactingWriter {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

pub fn init_logging(
    logs_dir: &Path,
    redactor: Arc<SecretRedactor>,
    initial_level: LogLevel,
) -> LogController {
    let env_raw = std::env::var("RUST_LOG")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let (filter, env_override, active_label) = if let Some(raw) = env_raw {
        match EnvFilter::try_from_default_env() {
            Ok(env_filter) => (
                env_filter,
                true,
                format!("RUST_LOG={}", redactor.redact(&raw)),
            ),
            Err(_) => (
                EnvFilter::new(initial_level.as_str()),
                false,
                initial_level.as_str().to_owned(),
            ),
        }
    } else {
        (
            EnvFilter::new(initial_level.as_str()),
            false,
            initial_level.as_str().to_owned(),
        )
    };

    if std::fs::create_dir_all(logs_dir).is_err() {
        return LogController {
            _guard: None,
            filter: None,
            env_override,
            active_level: RwLock::new(active_label),
        };
    }

    let file_appender = tracing_appender::rolling::daily(logs_dir, "juno.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let writer = RedactingMakeWriter {
        inner: non_blocking,
        redactor: redactor.clone(),
    };

    let (filter_layer, filter_handle) = reload::Layer::new(filter);
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(writer);
    let initialized = tracing_subscriber::registry()
        .with(filter_layer)
        .with(fmt_layer)
        .try_init()
        .is_ok();

    // Install secret-redacted panic hook writing panic.log FIRST (with 256 KiB rotation).
    // Never forward raw PanicHookInfo to the default hook because panic payloads may carry secrets.
    let panic_redactor = redactor;
    let panic_dir = logs_dir.to_path_buf();
    std::panic::set_hook(Box::new(move |info| {
        let msg = panic_redactor.redact(&info.to_string());
        write_panic_log(&panic_dir, &msg);
        tracing::error!(target: "juno::panic", "{msg}");
        let _ = writeln!(io::stderr(), "Juno panic (redacted): {msg}");
    }));

    LogController {
        _guard: Some(guard),
        filter: initialized.then_some(filter_handle),
        env_override,
        active_level: RwLock::new(active_label),
    }
}

fn write_panic_log(logs_dir: &Path, redacted_msg: &str) {
    let crash_path = logs_dir.join("panic.log");
    if let Ok(meta) = std::fs::metadata(&crash_path)
        && meta.len() > PANIC_LOG_MAX_BYTES
    {
        let rotated = logs_dir.join("panic.log.old");
        let _ = std::fs::rename(&crash_path, rotated);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(crash_path)
    {
        let _ = writeln!(file, "[{}] {redacted_msg}", chrono::Utc::now().to_rfc3339());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Clone, Default)]
    struct BufMakeWriter(Arc<Mutex<Vec<u8>>>);

    struct BufWriter(Arc<Mutex<Vec<u8>>>);

    impl<'a> MakeWriter<'a> for BufMakeWriter {
        type Writer = BufWriter;

        fn make_writer(&'a self) -> Self::Writer {
            BufWriter(self.0.clone())
        }
    }

    impl Write for BufWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn reload_layer_updates_filter_dynamically_and_respects_env_override() {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let (filter_layer, handle) = reload::Layer::new(EnvFilter::new("warn"));
        let subscriber = tracing_subscriber::registry().with(filter_layer).with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(BufMakeWriter(buf.clone())),
        );
        let controller = LogController::for_testing(handle.clone(), LogLevel::Warn, false);

        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!("hidden-before-reload");
            tracing::warn!("visible-warn");
            assert_eq!(controller.apply_level(LogLevel::Debug), Ok(true));
            tracing::debug!("visible-after-reload");
        });

        let logged = String::from_utf8(buf.lock().expect("lock").clone()).expect("utf8");
        assert!(!logged.contains("hidden-before-reload"));
        assert!(logged.contains("visible-warn"));
        assert!(logged.contains("visible-after-reload"));
        assert_eq!(controller.status().active_level, "debug");

        let env_controller = LogController::for_testing(handle, LogLevel::Info, true);
        assert_eq!(env_controller.apply_level(LogLevel::Debug), Ok(false));
        assert!(env_controller.status().env_override);
    }

    #[test]
    fn write_panic_log_rotates_past_cap() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let path = dir.path().join("panic.log");
        std::fs::write(&path, vec![b'x'; (PANIC_LOG_MAX_BYTES as usize) + 16]).expect("seed");
        write_panic_log(dir.path(), "boom-after-cap");
        assert!(dir.path().join("panic.log.old").exists());
        let fresh = std::fs::read_to_string(&path).expect("read fresh");
        assert!(fresh.contains("boom-after-cap"));
    }
}
