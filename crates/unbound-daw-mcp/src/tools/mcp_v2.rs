use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::ai_session_journal::{
    CheckpointTarget, NdjsonCodecLimits, decode_ndjson, encode_ndjson, replay_and_verify,
};

use crate::batch_plan_preview::{BatchPlanApproveRequest, MacroPlanSubmission};
use crate::error::McpError;
use crate::protocol::ToolDescriptor;
use crate::service::McpSessionHost;
use crate::tiered_query::{
    ClipWindowQuery, RevisionDeltaQuery, TrackSliceQuery, query_clip_window, query_project_outline,
    query_revision_delta, query_track_slice,
};
use crate::tools::parse_args;

pub const TOOL_JOURNAL_LIST: &str = "daw_journal_list";
pub const TOOL_JOURNAL_REPLAY_VERIFY: &str = "daw_journal_replay_verify";
pub const TOOL_JOURNAL_CHECKPOINT_CREATE: &str = "daw_journal_checkpoint_create";
pub const TOOL_JOURNAL_ROLLBACK: &str = "daw_journal_rollback";

const MAX_JOURNAL_LIST_LIMIT: usize = 256;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectOutlineArgs {
    #[serde(default)]
    include_sandbox_slots: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalListArgs {
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_journal_list_limit")]
    limit: usize,
    #[serde(default)]
    include_ndjson: bool,
}

const fn default_journal_list_limit() -> usize {
    64
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalReplayVerifyArgs {
    #[serde(default)]
    entries_ndjson: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalCheckpointCreateArgs {
    checkpoint_id: String,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalRollbackArgs {
    #[serde(default)]
    checkpoint_id: Option<String>,
    #[serde(default)]
    seq: Option<u64>,
    #[serde(default)]
    label: Option<String>,
}

pub fn journal_tool_descriptors() -> Vec<ToolDescriptor> {
    vec![
        ToolDescriptor {
            name: String::from(TOOL_JOURNAL_LIST),
            description: String::from("分页查询当前 AI 协同会话哈希链审计日志与检查点摘要。"),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "offset": { "type": "integer", "minimum": 0, "maximum": 100000 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_JOURNAL_LIST_LIMIT },
                    "include_ndjson": { "type": "boolean" }
                }
            }),
        },
        ToolDescriptor {
            name: String::from(TOOL_JOURNAL_REPLAY_VERIFY),
            description: String::from(
                "校验会话哈希链并在隔离副本中确定性重放全部提交步骤以验证快照一致性。",
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "entries_ndjson": { "type": "string", "minLength": 1, "maxLength": 4194304 }
                }
            }),
        },
        ToolDescriptor {
            name: String::from(TOOL_JOURNAL_CHECKPOINT_CREATE),
            description: String::from(
                "在当前工程修订版本上创建命名 AI 协同检查点，用于后续时间旅行回滚。",
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["checkpoint_id"],
                "properties": {
                    "checkpoint_id": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "note": { "type": "string", "maxLength": 512 }
                }
            }),
        },
        ToolDescriptor {
            name: String::from(TOOL_JOURNAL_ROLLBACK),
            description: String::from(
                "按命名检查点或日志序号执行原子时间旅行回滚，并追加审计记录。",
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "checkpoint_id": { "type": "string", "minLength": 1, "maxLength": 128 },
                    "seq": { "type": "integer", "minimum": 1, "maximum": 9007199254740991_u64 },
                    "label": { "type": "string", "minLength": 1, "maxLength": 256 }
                }
            }),
        },
    ]
}

pub fn query_project_outline_tool(
    host: &McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ProjectOutlineArgs = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    let outline = if args.include_sandbox_slots {
        let gateway = host
            .batch_plan_gateway()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        query_project_outline(&snapshot, gateway.active_sandbox())?
    } else {
        query_project_outline(&snapshot, None)?
    };
    serde_json::to_value(outline).map_err(McpError::Serde)
}

pub fn query_track_slice_tool(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let query: TrackSliceQuery = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    let page = query_track_slice(&snapshot, &query)?;
    serde_json::to_value(page).map_err(McpError::Serde)
}

pub fn query_clip_window_tool(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let query: ClipWindowQuery = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    let page = query_clip_window(&snapshot, &query)?;
    serde_json::to_value(page).map_err(McpError::Serde)
}

pub fn query_revision_delta_tool(
    host: &McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let query: RevisionDeltaQuery = parse_args(arguments)?;
    let snapshot = host.bus().snapshot();
    let page = query_revision_delta(&snapshot, host.revision_snapshots(), &query)?;
    serde_json::to_value(page).map_err(McpError::Serde)
}

pub fn journal_list_tool(host: &McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: JournalListArgs = parse_args(arguments)?;
    if args.limit == 0 || args.limit > MAX_JOURNAL_LIST_LIMIT {
        return Err(McpError::invalid_field(
            "limit",
            format!("limit 必须位于 1..={MAX_JOURNAL_LIST_LIMIT} 范围内"),
        ));
    }
    let journal = host.session_journal()?;
    let chain = journal.verify_chain()?;
    let all_entries = journal.entries();
    let start = args.offset.min(all_entries.len());
    let end = start.saturating_add(args.limit).min(all_entries.len());
    let slice = &all_entries[start..end];
    let ndjson = if args.include_ndjson {
        Some(encode_ndjson(slice, NdjsonCodecLimits::default())?)
    } else {
        None
    };
    Ok(json!({
        "session_id": journal.session_id(),
        "total_entries": all_entries.len(),
        "returned_count": slice.len(),
        "head_hash": chain.head_hash,
        "chain_verified": true,
        "entries": slice,
        "ndjson": ndjson,
    }))
}

pub fn journal_replay_verify_tool(
    host: &McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: JournalReplayVerifyArgs = parse_args(arguments)?;
    let report = match args.entries_ndjson {
        Some(raw) => {
            let decoded = decode_ndjson(&raw, NdjsonCodecLimits::default())?;
            replay_and_verify(host.initial_project(), &decoded, host.registry())?
        }
        None => host.replay_verify_journal()?,
    };
    serde_json::to_value(report).map_err(McpError::Serde)
}

pub fn journal_checkpoint_create_tool(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: JournalCheckpointCreateArgs = parse_args(arguments)?;
    if args.checkpoint_id.trim().is_empty() {
        return Err(McpError::invalid_field(
            "checkpoint_id",
            "检查点编号不能为空",
        ));
    }
    let entry = host.create_journal_checkpoint(args.checkpoint_id, args.note)?;
    serde_json::to_value(entry).map_err(McpError::Serde)
}

pub fn journal_rollback_tool(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: JournalRollbackArgs = parse_args(arguments)?;
    let target = match (args.checkpoint_id, args.seq) {
        (Some(checkpoint_id), None) => {
            if checkpoint_id.trim().is_empty() {
                return Err(McpError::invalid_field(
                    "checkpoint_id",
                    "检查点编号不能为空",
                ));
            }
            CheckpointTarget::ByCheckpointId(checkpoint_id)
        }
        (None, Some(seq)) => CheckpointTarget::BySeq(seq),
        (Some(_), Some(_)) => {
            return Err(McpError::invalid_params(
                "checkpoint_id 与 seq 不能同时指定，请仅提供其中一项",
            ));
        }
        (None, None) => {
            return Err(McpError::invalid_params(
                "必须提供 checkpoint_id 或 seq 之一作为回滚目标",
            ));
        }
    };
    let label = args
        .label
        .unwrap_or_else(|| String::from("AI 会话检查点回滚"));
    let report = host.rollback_to_journal_checkpoint(target, label)?;
    serde_json::to_value(report).map_err(McpError::Serde)
}

pub fn batch_plan_preview_tool(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let submission: MacroPlanSubmission = parse_args(arguments)?;
    let response = host.preview_batch_plan(&submission)?;
    serde_json::to_value(response).map_err(McpError::Serde)
}

pub fn batch_plan_approve_tool(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let request: BatchPlanApproveRequest = parse_args(arguments)?;
    let response = host.approve_batch_plan(&request)?;
    serde_json::to_value(response).map_err(McpError::Serde)
}
