use serde::{Deserialize, Serialize};
use serde_json::Value;

/// All 20 node types specified in docs/SPEC.md §8, with honest phase availability metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainNodeTypeMeta {
    pub node_type: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub phase: u8,
    pub executable_now: bool,
    pub description: &'static str,
}

pub const CHAIN_NODE_CATALOG: &[ChainNodeTypeMeta] = &[
    ChainNodeTypeMeta {
        node_type: "prompt",
        label: "Prompt",
        category: "Core",
        phase: 5,
        executable_now: true,
        description: "Template text using {{input}} and upstream variables.",
    },
    ChainNodeTypeMeta {
        node_type: "model",
        label: "Model",
        category: "AI",
        phase: 5,
        executable_now: true,
        description: "Call a configured LLM via ModelRouter.",
    },
    ChainNodeTypeMeta {
        node_type: "agent",
        label: "Agent",
        category: "AI",
        phase: 5,
        executable_now: true,
        description: "Run a specialized Agent Studio agent.",
    },
    ChainNodeTypeMeta {
        node_type: "swarm",
        label: "Swarm",
        category: "AI",
        phase: 5,
        executable_now: true,
        description: "Launch a multi-agent swarm task.",
    },
    ChainNodeTypeMeta {
        node_type: "tool",
        label: "Tool",
        category: "Tools",
        phase: 5,
        executable_now: true,
        description: "Execute a built-in safe Juno tool.",
    },
    ChainNodeTypeMeta {
        node_type: "memory_read",
        label: "Memory Read",
        category: "Memory",
        phase: 5,
        executable_now: true,
        description: "Retrieve scoped FTS5 memories.",
    },
    ChainNodeTypeMeta {
        node_type: "memory_write",
        label: "Memory Write",
        category: "Memory",
        phase: 5,
        executable_now: true,
        description: "Persist a memory item into SQLite.",
    },
    ChainNodeTypeMeta {
        node_type: "condition",
        label: "Condition",
        category: "Flow",
        phase: 5,
        executable_now: true,
        description: "Branch execution based on substring or JSON predicate.",
    },
    ChainNodeTypeMeta {
        node_type: "loop",
        label: "Loop",
        category: "Flow",
        phase: 5,
        executable_now: true,
        description: "Bounded iteration (max 10 passes) over a prompt/transform.",
    },
    ChainNodeTypeMeta {
        node_type: "parallel",
        label: "Parallel",
        category: "Flow",
        phase: 5,
        executable_now: true,
        description: "Fan-out execution across downstream branches.",
    },
    ChainNodeTypeMeta {
        node_type: "merge",
        label: "Merge",
        category: "Flow",
        phase: 5,
        executable_now: true,
        description: "Combine upstream node outputs into a single payload.",
    },
    ChainNodeTypeMeta {
        node_type: "approval",
        label: "Approval",
        category: "Safety",
        phase: 5,
        executable_now: true,
        description: "Pause and require ApprovalQueue confirmation.",
    },
    ChainNodeTypeMeta {
        node_type: "transform",
        label: "Transform",
        category: "Core",
        phase: 5,
        executable_now: true,
        description: "Format, uppercase/lowercase, trim, or wrap text.",
    },
    ChainNodeTypeMeta {
        node_type: "error_handler",
        label: "Error Handler",
        category: "Flow",
        phase: 5,
        executable_now: true,
        description: "Catch upstream error and emit fallback output.",
    },
    ChainNodeTypeMeta {
        node_type: "output",
        label: "Output",
        category: "Core",
        phase: 5,
        executable_now: true,
        description: "Emit final chain output.",
    },
    ChainNodeTypeMeta {
        node_type: "computer",
        label: "Computer Control",
        category: "Operate",
        phase: 6,
        executable_now: false,
        description: "macOS desktop automation (available in Phase 6).",
    },
    ChainNodeTypeMeta {
        node_type: "browser",
        label: "Browser",
        category: "Operate",
        phase: 7,
        executable_now: false,
        description: "Built-in browser automation (available in Phase 7).",
    },
    ChainNodeTypeMeta {
        node_type: "mcp",
        label: "MCP Tool",
        category: "Ecosystem",
        phase: 8,
        executable_now: false,
        description: "Invoke a connected MCP server tool (available in Phase 8).",
    },
    ChainNodeTypeMeta {
        node_type: "skill",
        label: "Skill",
        category: "Ecosystem",
        phase: 8,
        executable_now: false,
        description: "Apply an approved SKILL.md module (available in Phase 8).",
    },
    ChainNodeTypeMeta {
        node_type: "code",
        label: "Code / API",
        category: "Ecosystem",
        phase: 8,
        executable_now: false,
        description: "Sandboxed code or external API call (available in Phase 8).",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainNode {
    pub id: String,
    pub node_type: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub config: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainGraph {
    pub nodes: Vec<ChainNode>,
    pub edges: Vec<ChainEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub name: String,
    pub description: String,
    pub graph: ChainGraph,
    pub version: i64,
    pub is_template: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveChainInput {
    pub id: Option<String>,
    pub project_id: Option<String>,
    pub name: String,
    pub description: String,
    pub graph: ChainGraph,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainNodeRunRecord {
    pub id: String,
    pub chain_run_id: String,
    pub node_id: String,
    pub node_type: String,
    pub attempt: i64,
    pub status: String,
    pub input_json: Value,
    pub output_json: Option<Value>,
    pub error_message: Option<String>,
    pub duration_ms: Option<i64>,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainRunRecord {
    pub id: String,
    pub chain_id: String,
    pub chain_version: i64,
    pub status: String,
    pub input_json: Value,
    pub output_json: Option<Value>,
    pub current_node_id: Option<String>,
    pub error_message: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub node_runs: Vec<ChainNodeRunRecord>,
}
