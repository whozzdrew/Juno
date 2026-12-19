use regex::Regex;
use secrecy::{ExposeSecret, SecretString};
use std::sync::{LazyLock, RwLock};

static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"(?i)(Bearer\s+)[A-Za-z0-9\-._~+/]+=*").expect("bearer regex"),
            "${1}[REDACTED]",
        ),
        (
            Regex::new(r"(?i)(Authorization\s*:\s*(?:Basic|Token|Bearer)?\s*)[^\r\n,;]+")
                .expect("auth header regex"),
            "${1}[REDACTED]",
        ),
        (
            Regex::new(r"\bsk-(?:proj-|ant-|or-)?[A-Za-z0-9_\-]{12,}\b").expect("sk regex"),
            "[REDACTED_KEY]",
        ),
        (
            Regex::new(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{16,}\b").expect("gh regex"),
            "[REDACTED_GH_TOKEN]",
        ),
        (
            Regex::new(r"\bgithub_pat_[A-Za-z0-9_]{20,}\b").expect("gh pat regex"),
            "[REDACTED_GH_PAT]",
        ),
        (
            Regex::new(r"\bxox[baprs]-[A-Za-z0-9\-]{10,}\b").expect("slack regex"),
            "[REDACTED_SLACK_TOKEN]",
        ),
        (
            Regex::new(r"\bAIza[0-9A-Za-z\-_]{20,}\b").expect("google key regex"),
            "[REDACTED_GOOGLE_KEY]",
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

    /// Registers a runtime secret value so future log lines and summaries mask it verbatim.
    pub fn register_secret(&self, secret: &SecretString) {
        let exposed = secret.expose_secret();
        if exposed.len() < 6 {
            return;
        }
        if let Ok(mut list) = self.registered.write()
            && !list.iter().any(|s| s.expose_secret() == exposed)
        {
            list.push(SecretString::from(exposed.to_owned()));
        }
    }

    /// Removes a previously registered secret value (e.g., when deleted from Keychain).
    pub fn unregister_secret(&self, secret: &str) {
        if let Ok(mut list) = self.registered.write() {
            list.retain(|s| s.expose_secret() != secret);
        }
    }

    /// Returns a redacted copy safe for logs, audit summaries, and diagnostic bundles.
    pub fn redact(&self, input: &str) -> String {
        let mut out = input.to_owned();
        if let Ok(list) = self.registered.read() {
            for secret in list.iter() {
                let raw = secret.expose_secret();
                if !raw.is_empty() && out.contains(raw) {
                    out = out.replace(raw, "[REDACTED_SECRET]");
                }
            }
        }
        for (regex, replacement) in PATTERNS.iter() {
            out = regex.replace_all(&out, *replacement).into_owned();
        }
        out
    }
}
