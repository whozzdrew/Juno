use regex::Regex;
use secrecy::{ExposeSecret, SecretString};
use std::sync::{LazyLock, RwLock};

/// Minimum byte length for registered runtime secrets (redacts short tokens like `"pw1"` or `"鍵"`
/// while avoiding noisy 1–2 byte ASCII matches such as `"a"` or `"no"`).
const MIN_REGISTERED_SECRET_BYTES: usize = 3;

static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        // Authorization header first (plain, JSON-quoted, escaped JSON; preserves surrounding keys).
        (
            Regex::new(r#"(?i)((?:\\?["'])?Authorization(?:\\?["'])?\s*:\s*(?:\\?["'])?(?:Basic|Token|Bearer)?\s*)[^\s\r\n\\"',]+"#)
                .expect("auth header regex"),
            "${1}[REDACTED]",
        ),
        // Bare Bearer tokens (includes `:` and `;` inside opaque token strings).
        (
            Regex::new(r#"(?i)(Bearer\s+)[^\s\r\n\\"',]+"#).expect("bearer regex"),
            "${1}[REDACTED]",
        ),
        // URL userinfo credentials (`scheme://user:pass@host`).
        (
            Regex::new(r"(://[^:/\s@]+:)([^@/\s]+)(@)").expect("url cred regex"),
            "${1}[REDACTED]${3}",
        ),
        // Sensitive query parameters (excludes generic `key=` to avoid prose false positives).
        (
            Regex::new(r#"(?i)([?&](?:api_key|access_token|auth_token|client_secret|secret)=)[^&\s\r\n"']+"#)
                .expect("query secret regex"),
            "${1}[REDACTED]",
        ),
        // Note: Rust `regex` lacks lookbehind, so capture `(^|[^A-Za-z0-9])` to defeat `_` bypasses.
        (
            Regex::new(r"(^|[^A-Za-z0-9])(sk-(?:proj-|ant-|or-|svcacct-)?[A-Za-z0-9_\-]{12,})")
                .expect("sk regex"),
            "${1}[REDACTED_KEY]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])((?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{16,})")
                .expect("gh regex"),
            "${1}[REDACTED_GH_TOKEN]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])(github_pat_[A-Za-z0-9_]{20,})").expect("gh pat regex"),
            "${1}[REDACTED_GH_PAT]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])(xox[baprs]-[A-Za-z0-9\-]{10,})").expect("slack regex"),
            "${1}[REDACTED_SLACK_TOKEN]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])(AIza[0-9A-Za-z\-_]{20,})").expect("google key regex"),
            "${1}[REDACTED_GOOGLE_KEY]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])((?:AKIA|ASIA)[0-9A-Z]{16})").expect("aws key regex"),
            "${1}[REDACTED_AWS_KEY]",
        ),
        (
            Regex::new(r"(^|[^A-Za-z0-9])(nvapi-[A-Za-z0-9_\-]{12,})").expect("nvidia key regex"),
            "${1}[REDACTED_NVIDIA_KEY]",
        ),
    ]
});

/// Redacts well-known API key/token patterns plus any registered runtime secret values.
#[derive(Default)]
pub struct SecretRedactor {
    registered: RwLock<Vec<SecretString>>,
}

impl SecretRedactor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a runtime secret value (>= 3 bytes) so logs and summaries mask it longest-first.
    pub fn register_secret(&self, secret: &SecretString) {
        let exposed = secret.expose_secret();
        if exposed.len() < MIN_REGISTERED_SECRET_BYTES {
            return;
        }
        let mut list = self.registered.write().unwrap_or_else(|e| e.into_inner());
        if !list.iter().any(|s| s.expose_secret() == exposed) {
            list.push(SecretString::from(exposed.to_owned()));
            list.sort_by_key(|s| std::cmp::Reverse(s.expose_secret().len()));
        }
    }

    /// Removes a previously registered secret value (e.g., when deleted from Keychain).
    pub fn unregister_secret(&self, secret: &str) {
        let mut list = self.registered.write().unwrap_or_else(|e| e.into_inner());
        list.retain(|s| s.expose_secret() != secret);
    }

    /// Returns a redacted copy safe for logs, audit summaries, and diagnostic bundles.
    pub fn redact(&self, input: &str) -> String {
        let mut out = input.to_owned();
        let list = self.registered.read().unwrap_or_else(|e| e.into_inner());
        for secret in list.iter() {
            let raw = secret.expose_secret();
            if !raw.is_empty() && out.contains(raw) {
                out = out.replace(raw, "[REDACTED_SECRET]");
            }
        }
        drop(list);
        for (regex, replacement) in PATTERNS.iter() {
            out = regex.replace_all(&out, *replacement).into_owned();
        }
        out
    }
}
