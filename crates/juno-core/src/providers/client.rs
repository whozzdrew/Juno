use super::types::{
    CompletionRequest, DiscoveredModel, PricingSource, ProviderKind, StreamResult, UsageStats,
};
use crate::error::{AppError, AppResult};
use crate::security::SecretRedactor;
use futures_util::StreamExt;
use reqwest::Client;
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);

pub fn build_http_client(timeout: Duration) -> AppResult<Client> {
    Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("Juno/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AppError::internal(format!("Failed to build HTTP client: {e}")))
}

fn effective_url(kind: ProviderKind, base_url: &str, path: &str) -> String {
    let base = if base_url.trim().is_empty() {
        kind.default_base_url()
    } else {
        base_url.trim().trim_end_matches('/')
    };
    format!("{base}{path}")
}

fn map_http_error(
    kind: ProviderKind,
    status: reqwest::StatusCode,
    body: &str,
    redactor: &SecretRedactor,
) -> AppError {
    let safe_body = redactor.redact(&body.chars().take(400).collect::<String>());
    let label = kind.label();
    match status.as_u16() {
        401 | 403 => AppError::permission_denied(format!(
            "{label} rejected credentials (HTTP {}). Check your API key in Settings → AI Providers. {safe_body}",
            status.as_u16()
        )),
        404 => AppError::not_found(format!(
            "{label} endpoint or model not found (HTTP 404). Verify base URL and model ID. {safe_body}"
        )),
        429 => AppError::rate_limited(format!(
            "{label} rate limit reached (HTTP 429). Retry shortly or select a fallback model. {safe_body}"
        )),
        408 | 504 => AppError::timeout(format!(
            "{label} request timed out (HTTP {}).",
            status.as_u16()
        )),
        s if s >= 500 => AppError::network(format!("{label} server error (HTTP {s}). {safe_body}")),
        s => AppError::network(format!("{label} returned HTTP {s}: {safe_body}")),
    }
}

fn map_reqwest_error(
    kind: ProviderKind,
    err: reqwest::Error,
    redactor: &SecretRedactor,
) -> AppError {
    let safe = redactor.redact(&err.to_string());
    if err.is_timeout() {
        return AppError::timeout(format!("{} request timed out: {safe}", kind.label()));
    }
    if err.is_connect() && kind == ProviderKind::Ollama {
        return AppError::network(format!(
            "Ollama is offline or unreachable. Start Ollama locally (e.g. `ollama serve`) and verify the base URL. Details: {safe}"
        ));
    }
    AppError::network(format!("{} network error: {safe}", kind.label()))
}

pub async fn discover_models(
    kind: ProviderKind,
    base_url: &str,
    api_key: Option<&SecretString>,
    redactor: &SecretRedactor,
) -> AppResult<(Vec<DiscoveredModel>, i64)> {
    let client = build_http_client(DISCOVERY_TIMEOUT)?;
    let start = Instant::now();

    let (url, mut req) = match kind {
        ProviderKind::Ollama => {
            let u = effective_url(kind, base_url, "/api/tags");
            (u.clone(), client.get(u))
        }
        ProviderKind::Anthropic => {
            let u = effective_url(kind, base_url, "/v1/models");
            let mut r = client
                .get(u.clone())
                .header("anthropic-version", "2023-06-01");
            if let Some(k) = api_key {
                r = r.header("x-api-key", k.expose_secret());
            }
            (u, r)
        }
        ProviderKind::Gemini => {
            let mut u = effective_url(kind, base_url, "/models");
            if let Some(k) = api_key {
                let sep = if u.contains('?') { '&' } else { '?' };
                u = format!("{u}{sep}key={}", k.expose_secret());
            }
            (u.clone(), client.get(u))
        }
        ProviderKind::Openai
        | ProviderKind::Openrouter
        | ProviderKind::NvidiaNim
        | ProviderKind::CustomOpenai => {
            let u = effective_url(kind, base_url, "/models");
            let mut r = client.get(u.clone());
            if let Some(k) = api_key {
                r = r.bearer_auth(k.expose_secret());
            }
            (u, r)
        }
    };

    if kind == ProviderKind::Openrouter {
        req = req.header("X-Title", "Juno Desktop");
    }

    let _ = url;
    let resp = req
        .send()
        .await
        .map_err(|e| map_reqwest_error(kind, e, redactor))?;
    let latency_ms = start.elapsed().as_millis() as i64;
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| map_reqwest_error(kind, e, redactor))?;
    if !status.is_success() {
        return Err(map_http_error(kind, status, &text, redactor));
    }

    let json: Value = serde_json::from_str(&text)
        .map_err(|e| AppError::network(format!("Invalid JSON from {}: {e}", kind.label())))?;

    let models = match kind {
        ProviderKind::Ollama => parse_ollama_models(&json),
        ProviderKind::Gemini => parse_gemini_models(&json),
        _ => parse_openai_like_models(&json, kind),
    };
    Ok((models, latency_ms))
}

fn parse_ollama_models(json: &Value) -> Vec<DiscoveredModel> {
    let Some(arr) = json.get("models").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|m| {
            let key = m.get("name").and_then(Value::as_str)?;
            Some(DiscoveredModel {
                model_key: key.to_owned(),
                display_name: key.to_owned(),
                context_window: None,
                supports_tools: false,
                supports_vision: key.contains("llava") || key.contains("vision"),
                supports_reasoning: key.contains("r1") || key.contains("think"),
                supports_streaming: true,
                supports_structured_output: true,
                input_cost_per_mtok: None,
                output_cost_per_mtok: None,
                pricing_source: PricingSource::Unknown,
            })
        })
        .collect()
}

fn parse_gemini_models(json: &Value) -> Vec<DiscoveredModel> {
    let Some(arr) = json.get("models").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|m| {
            let raw_name = m.get("name").and_then(Value::as_str)?;
            let methods = m
                .get("supportedGenerationMethods")
                .and_then(Value::as_array);
            let supports_gen = methods
                .map(|list| list.iter().any(|v| v.as_str() == Some("generateContent")))
                .unwrap_or(true);
            if !supports_gen {
                return None;
            }
            let key = raw_name.strip_prefix("models/").unwrap_or(raw_name);
            let display = m.get("displayName").and_then(Value::as_str).unwrap_or(key);
            Some(DiscoveredModel {
                model_key: key.to_owned(),
                display_name: display.to_owned(),
                context_window: m.get("inputTokenLimit").and_then(Value::as_i64),
                supports_tools: true,
                supports_vision: true,
                supports_reasoning: key.contains("thinking") || key.contains("2.5"),
                supports_streaming: true,
                supports_structured_output: true,
                input_cost_per_mtok: None,
                output_cost_per_mtok: None,
                pricing_source: PricingSource::Unknown,
            })
        })
        .collect()
}

fn parse_openai_like_models(json: &Value, kind: ProviderKind) -> Vec<DiscoveredModel> {
    let Some(arr) = json.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|m| {
            let key = m.get("id").and_then(Value::as_str)?;
            let display = m
                .get("display_name")
                .or_else(|| m.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(key);
            let ctx = m
                .get("context_length")
                .or_else(|| m.get("context_window"))
                .and_then(Value::as_i64);

            // OpenRouter exposes per-token string prices.
            let (in_cost, out_cost, source) = if let Some(pricing) = m.get("pricing") {
                let pin = pricing
                    .get("prompt")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(|p| p * 1_000_000.0);
                let pout = pricing
                    .get("completion")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(|p| p * 1_000_000.0);
                if pin.is_some() || pout.is_some() {
                    (pin, pout, PricingSource::Provider)
                } else {
                    (None, None, PricingSource::Unknown)
                }
            } else {
                (None, None, PricingSource::Unknown)
            };

            let lower = key.to_ascii_lowercase();
            let supports_vision = lower.contains("vision")
                || lower.contains("gpt-4o")
                || lower.contains("gpt-5")
                || lower.contains("claude-3")
                || lower.contains("claude-4")
                || lower.contains("gemini")
                || m.get("architecture")
                    .and_then(|a| a.get("modality"))
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.contains("image"));
            let supports_tools = matches!(
                kind,
                ProviderKind::Openai | ProviderKind::Anthropic | ProviderKind::Openrouter
            ) || lower.contains("instruct");
            let supports_reasoning = lower.starts_with("o1")
                || lower.starts_with("o3")
                || lower.starts_with("o4")
                || lower.contains("thinking")
                || lower.contains("r1");

            Some(DiscoveredModel {
                model_key: key.to_owned(),
                display_name: display.to_owned(),
                context_window: ctx,
                supports_tools,
                supports_vision,
                supports_reasoning,
                supports_streaming: true,
                supports_structured_output: matches!(
                    kind,
                    ProviderKind::Openai | ProviderKind::Openrouter
                ),
                input_cost_per_mtok: in_cost,
                output_cost_per_mtok: out_cost,
                pricing_source: source,
            })
        })
        .collect()
}

/// Streams a chat completion from any of the 7 supported providers.
/// Invokes `on_delta` for every text chunk received from the real remote/local server.
pub async fn stream_completion<F>(
    kind: ProviderKind,
    base_url: &str,
    api_key: Option<&SecretString>,
    req: &CompletionRequest,
    cancel: &CancellationToken,
    redactor: &SecretRedactor,
    mut on_delta: F,
) -> AppResult<StreamResult>
where
    F: FnMut(&str),
{
    let client = build_http_client(DEFAULT_TIMEOUT)?;
    let start = Instant::now();

    let (http_req, is_ndjson) = match kind {
        ProviderKind::Anthropic => {
            let key = api_key.ok_or_else(|| {
                AppError::secret_missing("Anthropic API key is missing from OS credential storage")
            })?;
            let url = effective_url(kind, base_url, "/v1/messages");
            let body = build_anthropic_body(req);
            (
                client
                    .post(url)
                    .header("x-api-key", key.expose_secret())
                    .header("anthropic-version", "2023-06-01")
                    .json(&body),
                false,
            )
        }
        ProviderKind::Gemini => {
            let key = api_key.ok_or_else(|| {
                AppError::secret_missing(
                    "Google Gemini API key is missing from OS credential storage",
                )
            })?;
            let path = format!(
                "/models/{}:streamGenerateContent?alt=sse&key={}",
                req.model_key,
                key.expose_secret()
            );
            let url = effective_url(kind, base_url, &path);
            let body = build_gemini_body(req);
            (client.post(url).json(&body), false)
        }
        ProviderKind::Ollama => {
            let url = effective_url(kind, base_url, "/api/chat");
            let body = build_ollama_body(req);
            (client.post(url).json(&body), true)
        }
        ProviderKind::Openai
        | ProviderKind::Openrouter
        | ProviderKind::NvidiaNim
        | ProviderKind::CustomOpenai => {
            let url = effective_url(kind, base_url, "/chat/completions");
            let body = build_openai_body(kind, req);
            let mut r = client.post(url).json(&body);
            if let Some(k) = api_key {
                r = r.bearer_auth(k.expose_secret());
            }
            if kind == ProviderKind::Openrouter {
                r = r.header("X-Title", "Juno Desktop");
            }
            (r, false)
        }
    };

    let resp = tokio::select! {
        _ = cancel.cancelled() => {
            return Err(AppError::cancelled("Generation cancelled by user"));
        }
        res = http_req.send() => res.map_err(|e| map_reqwest_error(kind, e, redactor))?,
    };

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(map_http_error(kind, status, &body, redactor));
    }

    let mut byte_stream = resp.bytes_stream();
    let mut buffer = String::new();
    let mut content = String::new();
    let mut usage = UsageStats::default();
    let mut first_token_ms: Option<i64> = None;
    let mut finished_reason: Option<String> = None;

    loop {
        let next_chunk = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(AppError::cancelled(format!(
                    "Generation cancelled after {} chars",
                    content.len()
                )).with_details(json!({ "partial_content": content })));
            }
            item = byte_stream.next() => item,
        };

        let Some(chunk_res) = next_chunk else {
            break;
        };
        let chunk = chunk_res.map_err(|e| {
            map_reqwest_error(kind, e, redactor).with_details(json!({ "partial_content": content }))
        })?;
        buffer.push_str(&String::from_utf8_lossy(&chunk));

        while let Some(newline_pos) = buffer.find('\n') {
            let line = buffer[..newline_pos].trim_end_matches('\r').to_owned();
            buffer.drain(..=newline_pos);

            if is_ndjson {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                    if let Some(err_msg) = val.get("error").and_then(Value::as_str) {
                        return Err(AppError::network(redactor.redact(err_msg))
                            .with_details(json!({ "partial_content": content })));
                    }
                    if let Some(delta) = val
                        .get("message")
                        .and_then(|m| m.get("content"))
                        .and_then(Value::as_str)
                        && !delta.is_empty()
                    {
                        if first_token_ms.is_none() {
                            first_token_ms = Some(start.elapsed().as_millis() as i64);
                        }
                        content.push_str(delta);
                        on_delta(delta);
                    }
                    if val.get("done").and_then(Value::as_bool) == Some(true) {
                        if let Some(in_tok) = val.get("prompt_eval_count").and_then(Value::as_i64) {
                            usage.input_tokens = in_tok.max(0);
                        }
                        if let Some(out_tok) = val.get("eval_count").and_then(Value::as_i64) {
                            usage.output_tokens = out_tok.max(0);
                        }
                        finished_reason = Some("stop".to_owned());
                    }
                }
                continue;
            }

            let Some(data) = line.strip_prefix("data:") else {
                continue;
            };
            let payload = data.trim();
            if payload.is_empty() || payload == "[DONE]" {
                continue;
            }
            let Ok(val) = serde_json::from_str::<Value>(payload) else {
                continue;
            };
            if let Some(delta) = extract_sse_delta(kind, &val, &mut usage, &mut finished_reason)
                && !delta.is_empty()
            {
                if first_token_ms.is_none() {
                    first_token_ms = Some(start.elapsed().as_millis() as i64);
                }
                content.push_str(&delta);
                on_delta(&delta);
            }
        }
    }

    let duration_ms = start.elapsed().as_millis() as i64;
    let latency_ms = first_token_ms.unwrap_or(duration_ms);

    Ok(StreamResult {
        content,
        usage,
        latency_ms,
        duration_ms,
        finished_reason,
    })
}

fn extract_sse_delta(
    kind: ProviderKind,
    val: &Value,
    usage: &mut UsageStats,
    finished_reason: &mut Option<String>,
) -> Option<String> {
    match kind {
        ProviderKind::Anthropic => match val.get("type").and_then(Value::as_str) {
            Some("message_start") => {
                if let Some(u) = val.get("message").and_then(|m| m.get("usage")) {
                    usage.input_tokens = u
                        .get("input_tokens")
                        .and_then(Value::as_i64)
                        .unwrap_or(usage.input_tokens)
                        .max(0);
                    usage.cached_tokens = u
                        .get("cache_read_input_tokens")
                        .and_then(Value::as_i64)
                        .unwrap_or(usage.cached_tokens)
                        .max(0);
                }
                None
            }
            Some("content_block_delta") => val
                .get("delta")
                .and_then(|d| d.get("text"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            Some("message_delta") => {
                if let Some(u) = val.get("usage") {
                    usage.output_tokens = u
                        .get("output_tokens")
                        .and_then(Value::as_i64)
                        .unwrap_or(usage.output_tokens)
                        .max(0);
                }
                if let Some(r) = val
                    .get("delta")
                    .and_then(|d| d.get("stop_reason"))
                    .and_then(Value::as_str)
                {
                    *finished_reason = Some(r.to_owned());
                }
                None
            }
            _ => None,
        },
        ProviderKind::Gemini => {
            if let Some(u) = val.get("usageMetadata") {
                usage.input_tokens = u
                    .get("promptTokenCount")
                    .and_then(Value::as_i64)
                    .unwrap_or(usage.input_tokens)
                    .max(0);
                usage.output_tokens = u
                    .get("candidatesTokenCount")
                    .and_then(Value::as_i64)
                    .unwrap_or(usage.output_tokens)
                    .max(0);
                usage.cached_tokens = u
                    .get("cachedContentTokenCount")
                    .and_then(Value::as_i64)
                    .unwrap_or(usage.cached_tokens)
                    .max(0);
            }
            if let Some(r) = val
                .get("candidates")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|c| c.get("finishReason"))
                .and_then(Value::as_str)
            {
                *finished_reason = Some(r.to_owned());
            }
            val.get("candidates")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(Value::as_array)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .collect::<String>()
                })
        }
        _ => {
            if let Some(u) = val.get("usage") {
                if let Some(inp) = u.get("prompt_tokens").and_then(Value::as_i64) {
                    usage.input_tokens = inp.max(0);
                }
                if let Some(outp) = u.get("completion_tokens").and_then(Value::as_i64) {
                    usage.output_tokens = outp.max(0);
                }
                if let Some(cached) = u
                    .get("prompt_tokens_details")
                    .and_then(|d| d.get("cached_tokens"))
                    .and_then(Value::as_i64)
                {
                    usage.cached_tokens = cached.max(0);
                }
                if let Some(cost) = u.get("cost").and_then(Value::as_f64)
                    && cost.is_finite()
                    && cost >= 0.0
                {
                    usage.confirmed_cost_usd = Some(cost);
                }
            }
            let choice = val
                .get("choices")
                .and_then(Value::as_array)
                .and_then(|a| a.first());
            if let Some(r) = choice
                .and_then(|c| c.get("finish_reason"))
                .and_then(Value::as_str)
            {
                *finished_reason = Some(r.to_owned());
            }
            choice
                .and_then(|c| c.get("delta"))
                .and_then(|d| d.get("content"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        }
    }
}

fn build_openai_body(kind: ProviderKind, req: &CompletionRequest) -> Value {
    let mut messages = Vec::new();
    if let Some(sys) = req.system_prompt.as_deref()
        && !sys.trim().is_empty()
    {
        messages.push(json!({ "role": "system", "content": sys }));
    }
    for m in &req.messages {
        if m.images.is_empty() {
            messages.push(json!({ "role": m.role, "content": m.content }));
        } else {
            let mut parts = vec![json!({ "type": "text", "text": m.content })];
            for img in &m.images {
                parts.push(json!({
                    "type": "image_url",
                    "image_url": {
                        "url": format!("data:{};base64,{}", img.mime_type, img.data_base64)
                    }
                }));
            }
            messages.push(json!({ "role": m.role, "content": parts }));
        }
    }
    let mut body = json!({
        "model": req.model_key,
        "messages": messages,
        "stream": true,
    });
    if matches!(kind, ProviderKind::Openai | ProviderKind::Openrouter) {
        body["stream_options"] = json!({ "include_usage": true });
    }
    if let Some(temp) = req.temperature {
        body["temperature"] = json!(temp);
    }
    if let Some(max_tok) = req.max_tokens {
        body["max_tokens"] = json!(max_tok);
    }
    if let Some(effort) = req.reasoning_mode.as_deref()
        && matches!(effort, "low" | "medium" | "high")
        && kind == ProviderKind::Openai
    {
        body["reasoning_effort"] = json!(effort);
    }
    body
}

fn build_anthropic_body(req: &CompletionRequest) -> Value {
    let mut messages = Vec::new();
    for m in &req.messages {
        if m.role == "system" {
            continue;
        }
        let role = if m.role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        if m.images.is_empty() {
            messages.push(json!({ "role": role, "content": m.content }));
        } else {
            let mut blocks = vec![json!({ "type": "text", "text": m.content })];
            for img in &m.images {
                blocks.push(json!({
                    "type": "image",
                    "source": {
                        "type": "base64",
                        "media_type": img.mime_type,
                        "data": img.data_base64
                    }
                }));
            }
            messages.push(json!({ "role": role, "content": blocks }));
        }
    }
    let mut body = json!({
        "model": req.model_key,
        "max_tokens": req.max_tokens.unwrap_or(4096),
        "messages": messages,
        "stream": true,
    });
    if let Some(sys) = req.system_prompt.as_deref()
        && !sys.trim().is_empty()
    {
        body["system"] = json!(sys);
    }
    if let Some(temp) = req.temperature {
        body["temperature"] = json!(temp);
    }
    body
}

fn build_gemini_body(req: &CompletionRequest) -> Value {
    let mut contents = Vec::new();
    for m in &req.messages {
        if m.role == "system" {
            continue;
        }
        let role = if m.role == "assistant" {
            "model"
        } else {
            "user"
        };
        let mut parts = vec![json!({ "text": m.content })];
        for img in &m.images {
            parts.push(json!({
                "inline_data": {
                    "mime_type": img.mime_type,
                    "data": img.data_base64
                }
            }));
        }
        contents.push(json!({ "role": role, "parts": parts }));
    }
    let mut body = json!({ "contents": contents });
    if let Some(sys) = req.system_prompt.as_deref()
        && !sys.trim().is_empty()
    {
        body["systemInstruction"] = json!({ "parts": [{ "text": sys }] });
    }
    let mut gen_cfg = serde_json::Map::new();
    if let Some(temp) = req.temperature {
        gen_cfg.insert("temperature".to_owned(), json!(temp));
    }
    if let Some(max_tok) = req.max_tokens {
        gen_cfg.insert("maxOutputTokens".to_owned(), json!(max_tok));
    }
    if !gen_cfg.is_empty() {
        body["generationConfig"] = Value::Object(gen_cfg);
    }
    body
}

fn build_ollama_body(req: &CompletionRequest) -> Value {
    let mut messages = Vec::new();
    if let Some(sys) = req.system_prompt.as_deref()
        && !sys.trim().is_empty()
    {
        messages.push(json!({ "role": "system", "content": sys }));
    }
    for m in &req.messages {
        let mut obj = json!({ "role": m.role, "content": m.content });
        if !m.images.is_empty() {
            let imgs: Vec<&str> = m.images.iter().map(|i| i.data_base64.as_str()).collect();
            obj["images"] = json!(imgs);
        }
        messages.push(obj);
    }
    let mut body = json!({
        "model": req.model_key,
        "messages": messages,
        "stream": true,
    });
    if let Some(temp) = req.temperature {
        body["options"] = json!({ "temperature": temp });
    }
    body
}
