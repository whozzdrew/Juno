use juno_core::security::SecretRedactor;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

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

pub fn init_logging(logs_dir: &Path, redactor: Arc<SecretRedactor>) -> Option<WorkerGuard> {
    if std::fs::create_dir_all(logs_dir).is_err() {
        return None;
    }

    let file_appender = tracing_appender::rolling::daily(logs_dir, "juno.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let writer = RedactingMakeWriter {
        inner: non_blocking,
        redactor: redactor.clone(),
    };

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(writer)
        .try_init();

    // Install secret-redacted panic hook recording crashes to rotating log dir.
    let panic_redactor = redactor;
    let panic_dir = logs_dir.to_path_buf();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = panic_redactor.redact(&info.to_string());
        tracing::error!(target: "juno::panic", "{msg}");
        let crash_path = panic_dir.join("panic.log");
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(crash_path)
        {
            let _ = writeln!(file, "[{}] {msg}", chrono::Utc::now().to_rfc3339());
        }
        default_hook(info);
    }));

    Some(guard)
}
