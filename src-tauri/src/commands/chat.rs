use crate::state::AppState;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use juno_core::chat::{
    AttachmentRecord, ChatStreamChunk, ConversationFolder, ConversationRecord,
    CreateConversationInput, MessageRecord, SavedResponseRecord, SendMessageInput,
    SlashCommandMeta, UpdateConversationInput, slash_commands_catalog,
};
use juno_core::error::AppError;
use tauri::State;
use tauri::ipc::Channel;

#[tauri::command]
pub fn list_slash_commands() -> Vec<SlashCommandMeta> {
    slash_commands_catalog()
}

#[tauri::command]
pub async fn list_chat_folders(
    state: State<'_, AppState>,
) -> Result<Vec<ConversationFolder>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_folders())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_chat_folder(
    state: State<'_, AppState>,
    name: String,
    project_id: Option<String>,
) -> Result<ConversationFolder, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.create_folder(&name, project_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_chat_folder(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_folder(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_conversations(
    state: State<'_, AppState>,
    project_id: Option<String>,
    include_archived: Option<bool>,
) -> Result<Vec<ConversationRecord>, AppError> {
    let core = state.core.clone();
    let inc = include_archived.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.list_conversations(project_id.as_deref(), inc)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn create_conversation(
    state: State<'_, AppState>,
    input: CreateConversationInput,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.create_conversation(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn update_conversation(
    state: State<'_, AppState>,
    input: UpdateConversationInput,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.update_conversation(input))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_conversation(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_conversation(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<MessageRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_messages(&conversation_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn edit_message_content(
    state: State<'_, AppState>,
    message_id: String,
    content: String,
) -> Result<MessageRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.edit_message_content(&message_id, &content)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn branch_conversation(
    state: State<'_, AppState>,
    source_conversation_id: String,
    up_to_message_id: String,
    new_title: Option<String>,
) -> Result<ConversationRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.branch_conversation(
            &source_conversation_id,
            &up_to_message_id,
            new_title.as_deref(),
        )
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

fn detect_summoned_agent_key(content: &str) -> Option<&'static str> {
    let lower = content.to_ascii_lowercase();
    let agents = [
        ("atlas", ["atlas", "altras"]),
        ("nova", ["nova", "nova"]),
        ("pixel", ["pixel", "pixel"]),
        ("coder", ["coder", "coder"]),
        ("sage", ["sage", "sage"]),
        ("sentinel", ["sentinel", "sentinel"]),
        ("echo", ["echo", "echo"]),
    ];
    let triggers = [
        "call ",
        "ask ",
        "summon ",
        "bring in ",
        "talk to ",
        "hey ",
        "tell ",
        "have ",
        "delegate to ",
        "ping ",
        "@",
    ];
    for (canonical, aliases) in agents {
        for alias in aliases {
            for trig in triggers {
                if lower.contains(&format!("{trig}{alias}")) {
                    return Some(canonical);
                }
            }
        }
    }
    None
}

fn enrich_chat_input_with_agent(core: &juno_core::JunoCore, input: &mut SendMessageInput) {
    let requested = input
        .agent_key
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "juno".to_owned());

    // When talking to Juno, allow natural group-chat summoning like "Call Atlas" or "@Nova ...".
    let (target_key, summoned_by_juno) = if requested == "juno" {
        if let Some(summoned) = detect_summoned_agent_key(&input.content) {
            (summoned.to_owned(), true)
        } else {
            ("juno".to_owned(), false)
        }
    } else {
        (requested, false)
    };

    input.agent_key = Some(target_key.clone());

    if target_key != "juno"
        && let Ok(agents) = core.agents.list(false)
        && let Some(agent) = agents
            .into_iter()
            .find(|a| a.name.to_ascii_lowercase() == target_key || a.id == target_key)
    {
        let mut prompt = format!(
            "You are {} ({}), a specialist agent inside Juno's macOS desktop workspace. Always stay in character as {} and never claim to be another company's generic model.\n\n{}",
            agent.name, agent.role, agent.name, agent.system_prompt
        );
        if summoned_by_juno {
            prompt.push_str(&format!(
                "\n\nJuno just summoned you into the group chat in response to the user's message. Greet the user briefly as {} and respond strictly within your role ({}).",
                agent.name, agent.role
            ));
        }
        input.system_prompt_override = Some(prompt);
    }
}

fn parse_tool_calls(text: &str) -> Vec<(String, serde_json::Value)> {
    let mut calls = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("[[TOOL:") {
        let after = &rest[start + 7..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let body = &after[..end];
        if let Some(pipe) = body.find('|') {
            let name = body[..pipe].trim().to_owned();
            let raw_args = body[pipe + 1..].trim();
            let args = serde_json::from_str::<serde_json::Value>(raw_args)
                .unwrap_or_else(|_| serde_json::json!({}));
            if !name.is_empty() {
                calls.push((name, args));
            }
        }
        rest = &after[end + 2..];
    }
    calls
}

fn execute_chat_tool(
    state: &AppState,
    conversation_id: &str,
    tool_name: &str,
    args: &serde_json::Value,
) -> (String, Option<String>) {
    let _ = state
        .core
        .audit
        .append(juno_core::permissions::AuditEntryInput {
            actor_type: "agent".to_owned(),
            actor_id: Some("juno".to_owned()),
            run_id: None,
            domain: "computer".to_owned(),
            action: format!("chat_tool.{tool_name}"),
            resource: conversation_id.to_owned(),
            decision: "allow".to_owned(),
            approval_id: None,
            rule_id: None,
            tainted: false,
            summary: format!("Chat tool {tool_name} invoked"),
            outcome: "started".to_owned(),
            error_code: None,
        });

    match tool_name {
        "open_app" => {
            let app_name = args
                .get("app_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if app_name.is_empty() {
                return ("Missing app_name argument.".to_owned(), None);
            }
            match state.computer_hw.launch_or_focus_app(app_name) {
                Ok(()) => (format!("Opened and focused macOS app: {app_name}"), None),
                Err(e) => (format!("Failed to open {app_name}: {}", e.message), None),
            }
        }
        "capture_screen" => {
            let tmp_png =
                std::env::temp_dir().join(format!("juno_chat_screen_{}.png", uuid::Uuid::now_v7()));
            match state.computer_hw.capture_display_png(None, &tmp_png) {
                Ok((w, h)) => {
                    let bytes = std::fs::read(&tmp_png).unwrap_or_default();
                    let _ = std::fs::remove_file(&tmp_png);
                    let att_id = if !bytes.is_empty() {
                        state
                            .core
                            .chat
                            .add_attachment(
                                conversation_id,
                                "screen_capture.png",
                                "image/png",
                                &bytes,
                            )
                            .ok()
                            .map(|a| a.id)
                    } else {
                        None
                    };
                    let windows_summary = state
                        .computer_hw
                        .list_windows()
                        .map(|ws| {
                            ws.into_iter()
                                .take(8)
                                .map(|win| format!("{} ({})", win.app_name, win.window_title))
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    (
                        format!(
                            "Captured live macOS screen ({w}x{h}) and attached it for inspection. Open windows: {windows_summary}"
                        ),
                        att_id,
                    )
                }
                Err(e) => (format!("Screen capture failed: {}", e.message), None),
            }
        }
        "list_windows" => match state.computer_hw.list_windows() {
            Ok(ws) => {
                let list = ws
                    .into_iter()
                    .take(15)
                    .map(|w| format!("- {} — {}", w.app_name, w.window_title))
                    .collect::<Vec<_>>()
                    .join("\n");
                (format!("Open macOS windows:\n{list}"), None)
            }
            Err(e) => (format!("Could not list windows: {}", e.message), None),
        },
        "computer_click" => {
            let x = args.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let y = args.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let button = args
                .get("button")
                .and_then(|v| v.as_str())
                .unwrap_or("left");
            let count = args.get("count").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            match state.computer_hw.click(x, y, button, count) {
                Ok(()) => (
                    format!("Clicked ({x:.0}, {y:.0}) with {button} button."),
                    None,
                ),
                Err(e) => (format!("Click failed: {}", e.message), None),
            }
        }
        "computer_type" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            match state.computer_hw.type_text(text) {
                Ok(()) => (format!("Typed text ({} chars).", text.len()), None),
                Err(e) => (format!("Type failed: {}", e.message), None),
            }
        }
        "computer_hotkey" => {
            let chord = args.get("chord").and_then(|v| v.as_str()).unwrap_or("");
            match state.computer_hw.press_hotkey(chord) {
                Ok(()) => (format!("Pressed hotkey: {chord}"), None),
                Err(e) => (format!("Hotkey failed: {}", e.message), None),
            }
        }
        "computer_scroll" => {
            let dy = args.get("delta_y").and_then(|v| v.as_i64()).unwrap_or(-3) as i32;
            match state.computer_hw.scroll(dy) {
                Ok(()) => (format!("Scrolled by {dy}."), None),
                Err(e) => (format!("Scroll failed: {}", e.message), None),
            }
        }
        "create_task" => {
            let title = args
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled task");
            let notes = args.get("notes").and_then(|v| v.as_str()).unwrap_or("");
            match state
                .core
                .productivity
                .create_task(title, notes, "medium", None, None)
            {
                Ok(t) => (format!("Created task '{}' (id: {}).", t.title, t.id), None),
                Err(e) => (format!("Failed to create task: {}", e.message), None),
            }
        }
        "create_note" => {
            let title = args
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled note");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match state
                .core
                .productivity
                .create_note(title, content, Vec::new())
            {
                Ok(n) => (format!("Saved note '{}' (id: {}).", n.title, n.id), None),
                Err(e) => (format!("Failed to save note: {}", e.message), None),
            }
        }
        "save_memory" => {
            let title = args
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Memory");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match state
                .core
                .memory
                .create(juno_core::memory::CreateMemoryInput {
                    scope: "user".to_owned(),
                    project_id: None,
                    agent_id: None,
                    conversation_id: Some(conversation_id.to_owned()),
                    kind: "fact".to_owned(),
                    title: title.to_owned(),
                    content: content.to_owned(),
                    source_type: Some("chat".to_owned()),
                    source_id: None,
                }) {
                Ok(m) => (format!("Saved memory '{}' (id: {}).", m.title, m.id), None),
                Err(e) => (format!("Failed to save memory: {}", e.message), None),
            }
        }
        "create_agent" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Custom Agent");
            let role = args
                .get("role")
                .and_then(|v| v.as_str())
                .unwrap_or("Specialist");
            let sys = args
                .get("system_prompt")
                .and_then(|v| v.as_str())
                .unwrap_or("You are a helpful specialist agent inside Juno.");
            match state
                .core
                .agents
                .create(juno_core::agents::CreateAgentInput {
                    slug: None,
                    name: name.to_owned(),
                    role: role.to_owned(),
                    description: format!("{role} created via Chat"),
                    personality: "Focused and clear".to_owned(),
                    specialization: role.to_owned(),
                    system_prompt: sys.to_owned(),
                    provider_id: None,
                    model_id: None,
                    memory_enabled: true,
                    memory_scopes: vec!["agent".to_owned(), "project".to_owned()],
                    max_steps: 8,
                    max_tokens_per_run: 16000,
                    budget_limit_usd: None,
                    avatar: None,
                    tool_grants: Vec::new(),
                }) {
                Ok(a) => (format!("Created agent '{}' ({}).", a.name, a.role), None),
                Err(e) => (format!("Failed to create agent: {}", e.message), None),
            }
        }
        "create_workflow" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("New Workflow");
            let desc = args
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("Created via Chat");
            match state.core.productivity.save_workflow(
                None,
                name,
                desc,
                "manual",
                None,
                Vec::new(),
                true,
            ) {
                Ok(w) => (
                    format!("Created workflow '{}' (id: {}).", w.name, w.id),
                    None,
                ),
                Err(e) => (format!("Failed to create workflow: {}", e.message), None),
            }
        }
        _ => (format!("Unknown tool: {tool_name}"), None),
    }
}

#[tauri::command]
pub async fn send_chat_message(
    state: State<'_, AppState>,
    mut input: SendMessageInput,
    on_chunk: Channel<ChatStreamChunk>,
) -> Result<MessageRecord, AppError> {
    enrich_chat_input_with_agent(&state.core, &mut input);
    let conv_id = input.conversation_id.clone();
    let agent_key = input.agent_key.clone();
    let model_id = input.model_id.clone();
    let sys_override = input.system_prompt_override.clone();

    let mut reply = state
        .core
        .chat
        .stream_reply(input, false, |chunk| {
            let _ = on_chunk.send(chunk);
        })
        .await?;

    // Agentic tool-execution loop (up to 3 sequential tool steps per user turn).
    // Intermediate raw `[[TOOL:...]]` bubbles are deleted from SQLite and replaced with sleek
    // `[[ACTION:...]]` pills attached to Juno's final clean response.
    let mut completed_actions: Vec<String> = Vec::new();
    for _step in 0..3 {
        let calls = parse_tool_calls(&reply.content);
        if calls.is_empty() {
            break;
        }
        let raw_tool_msg_id = reply.id.clone();
        let parent_for_followup = reply.parent_message_id.clone();

        let mut tool_outputs = Vec::new();
        let mut next_attachments = Vec::new();
        for (name, args) in calls {
            let (out, att_id) = if name == "browser_open" {
                let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let profile_id = state
                    .core
                    .browser
                    .list_profiles()
                    .ok()
                    .and_then(|ps| ps.into_iter().next().map(|p| p.id))
                    .unwrap_or_default();
                match state.core.browser.extract_page_dom(&profile_id, url).await {
                    Ok(dom) => (
                        format!(
                            "Opened and read {} — Title: '{}'\nContent excerpt:\n{}",
                            url,
                            dom.title,
                            dom.text_excerpt.chars().take(1800).collect::<String>()
                        ),
                        None,
                    ),
                    Err(e) => (
                        format!("Browser open failed for {url}: {}", e.message),
                        None,
                    ),
                }
            } else {
                execute_chat_tool(&state, &conv_id, &name, &args)
            };
            let badge = match name.as_str() {
                "open_app" => format!(
                    "Opened {}",
                    args.get("app_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("app")
                ),
                "capture_screen" => "Captured live Mac screen".to_owned(),
                "list_windows" => "Inspected open macOS windows".to_owned(),
                "computer_click" => "Clicked on screen".to_owned(),
                "computer_type" => "Typed on Mac".to_owned(),
                "computer_hotkey" => format!(
                    "Pressed {}",
                    args.get("chord")
                        .and_then(|v| v.as_str())
                        .unwrap_or("hotkey")
                ),
                "computer_scroll" => "Scrolled screen".to_owned(),
                "browser_open" => format!(
                    "Browsed {}",
                    args.get("url").and_then(|v| v.as_str()).unwrap_or("page")
                ),
                "create_workflow" => format!(
                    "Created workflow \"{}\"",
                    args.get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Workflow")
                ),
                "create_agent" => format!(
                    "Created agent \"{}\"",
                    args.get("name").and_then(|v| v.as_str()).unwrap_or("Agent")
                ),
                "create_task" => format!(
                    "Created task \"{}\"",
                    args.get("title").and_then(|v| v.as_str()).unwrap_or("Task")
                ),
                "create_note" => format!(
                    "Saved note \"{}\"",
                    args.get("title").and_then(|v| v.as_str()).unwrap_or("Note")
                ),
                "save_memory" => format!(
                    "Saved memory \"{}\"",
                    args.get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Memory")
                ),
                other => format!("Ran {other}"),
            };
            completed_actions.push(badge);
            tool_outputs.push(format!("[Tool `{name}` result]: {out}"));
            if let Some(id) = att_id {
                next_attachments.push(id);
            }
        }

        // Remove the ugly raw `[[TOOL:...]]` intermediate bubble from chat history.
        let _ = state.core.chat.delete_message(&raw_tool_msg_id);

        // Feed real tool results (and any captured screen PNG!) back to Juno for her final response.
        let followup = SendMessageInput {
            conversation_id: conv_id.clone(),
            content: format!(
                "Tool execution completed on the user's Mac:\n{}\n\nNow give the user a concise, natural response without repeating raw [[TOOL:...]] tags (or emit another [[TOOL:...]] only if another step is needed).",
                tool_outputs.join("\n")
            ),
            parent_message_id: parent_for_followup,
            model_id: model_id.clone(),
            attachment_ids: next_attachments,
            execution_mode_override: Some("chat".to_owned()),
            voice_session_id: None,
            agent_key: agent_key.clone(),
            system_prompt_override: sys_override.clone(),
        };
        reply = state
            .core
            .chat
            .stream_reply(followup, true, |chunk| {
                let _ = on_chunk.send(chunk);
            })
            .await?;
    }

    if !completed_actions.is_empty() {
        let header = completed_actions
            .into_iter()
            .map(|a| format!("[[ACTION:{a}]]"))
            .collect::<Vec<_>>()
            .join("\n");
        let combined = format!("{header}\n\n{}", reply.content.trim());
        if let Ok(updated) = state.core.chat.edit_message_content(&reply.id, &combined) {
            reply = updated;
        }
    }

    Ok(reply)
}

#[tauri::command]
pub async fn compare_chat_models(
    state: State<'_, AppState>,
    conversation_id: String,
    prompt: String,
    model_ids: Vec<String>,
) -> Result<Vec<MessageRecord>, AppError> {
    state
        .core
        .chat
        .compare_models(&conversation_id, &prompt, model_ids)
        .await
}

#[tauri::command]
pub async fn regenerate_chat_reply(
    state: State<'_, AppState>,
    mut input: SendMessageInput,
    on_chunk: Channel<ChatStreamChunk>,
) -> Result<MessageRecord, AppError> {
    enrich_chat_input_with_agent(&state.core, &mut input);
    state
        .core
        .chat
        .stream_reply(input, true, |chunk| {
            let _ = on_chunk.send(chunk);
        })
        .await
}

#[tauri::command]
pub fn stop_chat_stream(state: State<'_, AppState>, message_id: String) -> bool {
    state.core.chat.stop_stream(&message_id)
}

#[tauri::command]
pub async fn add_chat_attachment(
    state: State<'_, AppState>,
    conversation_id: String,
    filename: String,
    mime_type: String,
    data_base64: String,
) -> Result<AttachmentRecord, AppError> {
    let bytes = BASE64
        .decode(data_base64.trim())
        .map_err(|e| AppError::validation(format!("Invalid base64 attachment payload: {e}")))?;
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat
            .add_attachment(&conversation_id, &filename, &mime_type, &bytes)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_chat_attachments(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<AttachmentRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_attachments(&conversation_id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn list_saved_responses(
    state: State<'_, AppState>,
) -> Result<Vec<SavedResponseRecord>, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.list_saved_responses())
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn save_chat_response(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    message_id: Option<String>,
    title: String,
    content: String,
    tags: Vec<String>,
) -> Result<SavedResponseRecord, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat
            .save_response(conversation_id, message_id, &title, &content, tags)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn delete_saved_response(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || core.chat.delete_saved_response(&id))
        .await
        .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_conversation_markdown(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.export_conversation_markdown(&conversation_id)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}

#[tauri::command]
pub async fn export_conversation_json(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<String, AppError> {
    let core = state.core.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.chat.export_conversation_json(&conversation_id)
    })
    .await
    .map_err(|e| AppError::internal(format!("Task join error: {e}")))?
}
