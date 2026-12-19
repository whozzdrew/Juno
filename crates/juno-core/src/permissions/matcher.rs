use crate::error::{AppError, AppResult};
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PatternSpec {
    /// 0 = catch-all (`*`, `**`), 1 = partial wildcard, 2 = exact literal (no `*`).
    tier: u8,
    /// Count of non-`*` characters (higher = narrower pattern within the same tier).
    literal_len: usize,
}

pub(super) fn pattern_specificity(pattern: &str) -> PatternSpec {
    let (normalized, _) = normalize_url_for_match(pattern);
    let literal_len = normalized.chars().filter(|&c| c != '*').count();
    let tier = if !normalized.contains('*') {
        2
    } else if literal_len == 0 {
        0
    } else {
        1
    };
    PatternSpec { tier, literal_len }
}

/// True iff `allow` is at least as narrow as `ask` on scope, resource, AND action,
/// and strictly narrower on at least one of those three dimensions.
///
/// Ties and incomparable rules return `false` so `Ask` wins fail-safe.
pub(super) fn strictly_dominates(
    allow: (u8, PatternSpec, PatternSpec),
    ask: (u8, PatternSpec, PatternSpec),
) -> bool {
    let (as_, ar, aa) = allow;
    let (qs, qr, qa) = ask;
    as_ >= qs && ar >= qr && aa >= qa && (as_ > qs || ar > qr || aa > qa)
}

/// Parses and normalizes an optional RFC3339 expiration timestamp to canonical UTC.
pub(super) fn parse_and_normalize_expiry(raw: Option<&str>) -> AppResult<Option<String>> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation(
            "Invalid RFC3339 expires_at timestamp: cannot be empty",
        ));
    }
    let dt = DateTime::parse_from_rfc3339(trimmed)
        .map_err(|e| AppError::validation(format!("Invalid RFC3339 expires_at timestamp: {e}")))?;
    Ok(Some(dt.with_timezone(&Utc).to_rfc3339()))
}

/// Returns `true` if `raw` is already expired relative to `now_dt`.
/// Unparseable timestamps fail closed as expired (`true`).
pub(super) fn is_expired_rfc3339(raw: &str, now_dt: DateTime<Utc>) -> bool {
    match DateTime::parse_from_rfc3339(raw.trim()) {
        Ok(dt) => dt.with_timezone(&Utc) <= now_dt,
        Err(_) => true,
    }
}

/// Linear two-pointer `*` glob matcher (zero ReDoS risk).
/// `?` is intentionally treated as a literal character so URL query strings (`?id=123`) match exactly.
/// `*` is `0x2A` (never a UTF-8 continuation byte), so byte-level scanning is UTF-8 safe.
pub(super) fn glob_matches(pattern: &str, value: &str) -> bool {
    let (p, v) = (pattern.as_bytes(), value.as_bytes());
    let (mut pi, mut vi) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while vi < v.len() {
        if pi < p.len() && p[pi] == v[vi] && p[pi] != b'*' {
            pi += 1;
            vi += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_idx = Some(pi);
            pi += 1;
            match_idx = vi;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            vi = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

/// Matches a rule resource pattern against a requested resource string with URL scheme/host/default-port
/// normalization while preserving path/query/fragment case sensitivity.
///
/// Note: `*.evil.com` matches strings ending in `.evil.com` (not paths); rules blocking all paths
/// on subdomains should use `*.evil.com/*`.
pub(super) fn matches_resource(pattern: &str, value: &str) -> bool {
    let (norm_pat, alt_pat) = normalize_url_for_match(pattern);
    let (norm_val, alt_val) = normalize_url_for_match(value);

    if glob_matches(&norm_pat, &norm_val) {
        return true;
    }
    if let Some(ref pv) = alt_val
        && glob_matches(&norm_pat, pv)
    {
        return true;
    }
    if let Some(ref pp) = alt_pat {
        if glob_matches(pp, &norm_val) {
            return true;
        }
        if let Some(ref pv) = alt_val
            && glob_matches(pp, pv)
        {
            return true;
        }
    }
    false
}

/// Normalizes URL scheme and host casing, strips default ports (`http:80`, `https:443`, `ws:80`, `wss:443`),
/// and adds an implicit trailing `/` for empty/query/fragment paths on HTTP(S)/WS(S) URLs.
/// Returns `(primary, optional_without_trailing_slash)`.
pub(super) fn normalize_url_for_match(input: &str) -> (String, Option<String>) {
    let Some(sep) = input.find("://") else {
        return (input.to_owned(), None);
    };
    let scheme = &input[..sep];
    let mut scheme_chars = scheme.chars();
    let Some(first) = scheme_chars.next() else {
        return (input.to_owned(), None);
    };
    if !first.is_ascii_alphabetic()
        || !scheme_chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return (input.to_owned(), None);
    }

    let scheme_lc = scheme.to_ascii_lowercase();
    let rest = &input[sep + 3..];
    let tail_idx = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..tail_idx];
    let tail = &rest[tail_idx..];

    if authority.is_empty() {
        return (format!("{scheme_lc}://{tail}"), None);
    }

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((ui, hp)) => (Some(ui), hp),
        None => (None, authority),
    };

    let (host_raw, port_opt) = if hostport.starts_with('[') {
        if let Some(close) = hostport.find(']') {
            let host_part = &hostport[..=close];
            let after = &hostport[close + 1..];
            if let Some(port) = after.strip_prefix(':') {
                if port.is_empty() || port.bytes().all(|b| b.is_ascii_digit()) {
                    (host_part, Some(port))
                } else {
                    (hostport, None)
                }
            } else {
                (host_part, None)
            }
        } else {
            (hostport, None)
        }
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        if p.is_empty() || p.bytes().all(|b| b.is_ascii_digit()) {
            (h, Some(p))
        } else {
            (hostport, None)
        }
    } else {
        (hostport, None)
    };

    let host_lc = host_raw.to_ascii_lowercase();
    let keep_port = match (scheme_lc.as_str(), port_opt) {
        (_, None) | (_, Some("")) => None,
        ("http", Some("80"))
        | ("https", Some("443"))
        | ("ws", Some("80"))
        | ("wss", Some("443")) => None,
        (_, Some(p)) => Some(p),
    };

    let mut base = String::with_capacity(input.len() + 1);
    base.push_str(&scheme_lc);
    base.push_str("://");
    if let Some(ui) = userinfo {
        base.push_str(ui);
        base.push('@');
    }
    base.push_str(&host_lc);
    if let Some(p) = keep_port {
        base.push(':');
        base.push_str(p);
    }

    let is_web_scheme = matches!(scheme_lc.as_str(), "http" | "https" | "ws" | "wss");
    if is_web_scheme && (tail.is_empty() || tail.starts_with('?') || tail.starts_with('#')) {
        let with_slash = format!("{base}/{tail}");
        let no_slash = tail.is_empty().then_some(base);
        (with_slash, no_slash)
    } else {
        base.push_str(tail);
        (base, None)
    }
}
