use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CLAP_STATE_CONTEXT_FOR_PRESET: u32 = 1;
const CLAP_STATE_CONTEXT_FOR_DUPLICATE: u32 = 2;
const CLAP_STATE_CONTEXT_FOR_PROJECT: u32 = 3;

const DEFAULT_PRESET_LIMIT_BYTES: u64 = 4 * 1024 * 1024;
const DEFAULT_DUPLICATE_LIMIT_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_PROJECT_LIMIT_BYTES: u64 = 64 * 1024 * 1024;
const DEFAULT_HARD_CAP_BYTES: u64 = 128 * 1024 * 1024;
const DEFAULT_MIN_PAYLOAD_BYTES: u64 = 1;
const DEFAULT_MAX_HEADER_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapStateContext {
    Preset,
    Duplicate,
    Project,
}

impl ClapStateContext {
    pub fn from_raw(code: u32) -> Result<Self, StateContextStreamError> {
        match code {
            CLAP_STATE_CONTEXT_FOR_PRESET => Ok(Self::Preset),
            CLAP_STATE_CONTEXT_FOR_DUPLICATE => Ok(Self::Duplicate),
            CLAP_STATE_CONTEXT_FOR_PROJECT => Ok(Self::Project),
            other => Err(StateContextStreamError::UnknownContextCode(other)),
        }
    }

    pub fn to_raw(self) -> u32 {
        match self {
            Self::Preset => CLAP_STATE_CONTEXT_FOR_PRESET,
            Self::Duplicate => CLAP_STATE_CONTEXT_FOR_DUPLICATE,
            Self::Project => CLAP_STATE_CONTEXT_FOR_PROJECT,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Preset => "预置",
            Self::Duplicate => "复制",
            Self::Project => "工程",
        }
    }

    pub fn preserves_linked_file_refs(self) -> bool {
        matches!(self, Self::Project | Self::Duplicate)
    }

    pub fn requires_deterministic_header(self) -> bool {
        matches!(self, Self::Preset | Self::Project)
    }

    pub fn default_limit_bytes(self) -> u64 {
        match self {
            Self::Preset => DEFAULT_PRESET_LIMIT_BYTES,
            Self::Duplicate => DEFAULT_DUPLICATE_LIMIT_BYTES,
            Self::Project => DEFAULT_PROJECT_LIMIT_BYTES,
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Preset, Self::Duplicate, Self::Project]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StateOperation {
    Save,
    Load,
}

impl StateOperation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Save => "保存",
            Self::Load => "加载",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateContextStreamError {
    UnknownContextCode(u32),
    EmptyPluginId,
    UnsupportedFormat(String),
    InvalidHardCap(u64),
    InvalidMinPayload {
        min_bytes: u64,
        limit_bytes: u64,
    },
    ContextLimitMissing(ClapStateContext),
    ContextLimitExceedsHardCap {
        context: ClapStateContext,
        limit_bytes: u64,
        hard_cap_bytes: u64,
    },
    HeaderTooLarge {
        header_bytes: u64,
        max_header_bytes: u64,
    },
    PayloadTooSmall {
        payload_bytes: u64,
        min_payload_bytes: u64,
    },
    SizeOverflow,
    StreamExceedsLimit {
        context: ClapStateContext,
        operation: StateOperation,
        total_bytes: u64,
        limit_bytes: u64,
    },
    DuplicatePluginEntry(String),
}

impl fmt::Display for StateContextStreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownContextCode(code) => {
                write!(f, "未知的 CLAP 状态上下文编码: {code}")
            }
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::UnsupportedFormat(tag) => {
                write!(f, "不支持的插件状态流格式: {tag}")
            }
            Self::InvalidHardCap(cap) => {
                write!(f, "全局流大小硬上限非法: {cap} 字节")
            }
            Self::InvalidMinPayload {
                min_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "最小载荷大小 {min_bytes} 字节超过上下文上限 {limit_bytes} 字节"
                )
            }
            Self::ContextLimitMissing(context) => {
                write!(f, "缺少{}上下文的流大小上限配置", context.label_zh())
            }
            Self::ContextLimitExceedsHardCap {
                context,
                limit_bytes,
                hard_cap_bytes,
            } => {
                write!(
                    f,
                    "{}上下文上限 {limit_bytes} 字节超过全局硬上限 {hard_cap_bytes} 字节",
                    context.label_zh()
                )
            }
            Self::HeaderTooLarge {
                header_bytes,
                max_header_bytes,
            } => {
                write!(
                    f,
                    "状态流头部大小 {header_bytes} 字节超过上限 {max_header_bytes} 字节"
                )
            }
            Self::PayloadTooSmall {
                payload_bytes,
                min_payload_bytes,
            } => {
                write!(
                    f,
                    "状态流载荷大小 {payload_bytes} 字节低于最小值 {min_payload_bytes} 字节"
                )
            }
            Self::SizeOverflow => write!(f, "状态流大小计算发生整数溢出"),
            Self::StreamExceedsLimit {
                context,
                operation,
                total_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "{}{}状态流总大小 {total_bytes} 字节超过上限 {limit_bytes} 字节",
                    context.label_zh(),
                    operation.label_zh()
                )
            }
            Self::DuplicatePluginEntry(plugin_id) => {
                write!(f, "批处理请求中存在重复的插件标识: {plugin_id}")
            }
        }
    }
}

impl std::error::Error for StateContextStreamError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamPolicy {
    pub per_context_limits: BTreeMap<ClapStateContext, u64>,
    pub hard_cap_bytes: u64,
    pub min_payload_bytes: u64,
    pub max_header_bytes: u64,
    pub allowed_formats: BTreeSet<String>,
}

impl StreamPolicy {
    pub fn default_policy() -> Self {
        let mut per_context_limits = BTreeMap::new();
        for ctx in ClapStateContext::all() {
            per_context_limits.insert(ctx, ctx.default_limit_bytes());
        }
        let mut allowed_formats = BTreeSet::new();
        allowed_formats.insert("clap-bin-v1".to_string());
        allowed_formats.insert("clap-json-v1".to_string());
        Self {
            per_context_limits,
            hard_cap_bytes: DEFAULT_HARD_CAP_BYTES,
            min_payload_bytes: DEFAULT_MIN_PAYLOAD_BYTES,
            max_header_bytes: DEFAULT_MAX_HEADER_BYTES,
            allowed_formats,
        }
    }

    pub fn set_context_limit(
        &mut self,
        context: ClapStateContext,
        limit_bytes: u64,
    ) -> Result<(), StateContextStreamError> {
        if self.hard_cap_bytes == 0 {
            return Err(StateContextStreamError::InvalidHardCap(self.hard_cap_bytes));
        }
        if limit_bytes > self.hard_cap_bytes {
            return Err(StateContextStreamError::ContextLimitExceedsHardCap {
                context,
                limit_bytes,
                hard_cap_bytes: self.hard_cap_bytes,
            });
        }
        if self.min_payload_bytes > limit_bytes {
            return Err(StateContextStreamError::InvalidMinPayload {
                min_bytes: self.min_payload_bytes,
                limit_bytes,
            });
        }
        self.per_context_limits.insert(context, limit_bytes);
        Ok(())
    }

    pub fn limit_for(&self, context: ClapStateContext) -> Result<u64, StateContextStreamError> {
        self.per_context_limits
            .get(&context)
            .copied()
            .ok_or(StateContextStreamError::ContextLimitMissing(context))
    }

    pub fn validate(&self) -> Result<(), StateContextStreamError> {
        if self.hard_cap_bytes == 0 {
            return Err(StateContextStreamError::InvalidHardCap(self.hard_cap_bytes));
        }
        for ctx in ClapStateContext::all() {
            let limit = self.limit_for(ctx)?;
            if limit > self.hard_cap_bytes {
                return Err(StateContextStreamError::ContextLimitExceedsHardCap {
                    context: ctx,
                    limit_bytes: limit,
                    hard_cap_bytes: self.hard_cap_bytes,
                });
            }
            if self.min_payload_bytes > limit {
                return Err(StateContextStreamError::InvalidMinPayload {
                    min_bytes: self.min_payload_bytes,
                    limit_bytes: limit,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamTransferRequest {
    pub plugin_id: String,
    pub context: ClapStateContext,
    pub operation: StateOperation,
    pub format_tag: String,
    pub header_bytes: u64,
    pub payload_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamCheckReport {
    pub plugin_id: String,
    pub context: ClapStateContext,
    pub operation: StateOperation,
    pub total_bytes: u64,
    pub limit_bytes: u64,
    pub remaining_bytes: u64,
    pub utilization_per_mille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextAggregate {
    pub count: usize,
    pub total_bytes: u64,
    pub max_bytes: u64,
}

pub fn validate_transfer(
    policy: &StreamPolicy,
    request: &StreamTransferRequest,
) -> Result<StreamCheckReport, StateContextStreamError> {
    policy.validate()?;

    let trimmed_id = request.plugin_id.trim();
    if trimmed_id.is_empty() {
        return Err(StateContextStreamError::EmptyPluginId);
    }

    if !policy.allowed_formats.contains(request.format_tag.as_str()) {
        return Err(StateContextStreamError::UnsupportedFormat(
            request.format_tag.clone(),
        ));
    }

    if request.header_bytes > policy.max_header_bytes {
        return Err(StateContextStreamError::HeaderTooLarge {
            header_bytes: request.header_bytes,
            max_header_bytes: policy.max_header_bytes,
        });
    }

    if request.payload_bytes < policy.min_payload_bytes {
        return Err(StateContextStreamError::PayloadTooSmall {
            payload_bytes: request.payload_bytes,
            min_payload_bytes: policy.min_payload_bytes,
        });
    }

    let total_bytes = request
        .header_bytes
        .checked_add(request.payload_bytes)
        .ok_or(StateContextStreamError::SizeOverflow)?;

    let limit_bytes = policy.limit_for(request.context)?;
    if total_bytes > limit_bytes {
        return Err(StateContextStreamError::StreamExceedsLimit {
            context: request.context,
            operation: request.operation,
            total_bytes,
            limit_bytes,
        });
    }

    let remaining_bytes = limit_bytes.saturating_sub(total_bytes);
    let utilization_per_mille = if limit_bytes == 0 {
        0
    } else {
        let scaled = match u128::from(total_bytes)
            .saturating_mul(1000)
            .checked_div(u128::from(limit_bytes))
        {
            Some(v) => v,
            None => 0,
        };
        match u16::try_from(scaled) {
            Ok(v) => v,
            Err(_) => 1000,
        }
    };

    Ok(StreamCheckReport {
        plugin_id: trimmed_id.to_string(),
        context: request.context,
        operation: request.operation,
        total_bytes,
        limit_bytes,
        remaining_bytes,
        utilization_per_mille,
    })
}

pub fn classify_and_validate(
    policy: &StreamPolicy,
    plugin_id: &str,
    raw_context: u32,
    operation: StateOperation,
    format_tag: &str,
    header_bytes: u64,
    payload_bytes: u64,
) -> Result<StreamCheckReport, StateContextStreamError> {
    let context = ClapStateContext::from_raw(raw_context)?;
    let request = StreamTransferRequest {
        plugin_id: plugin_id.to_string(),
        context,
        operation,
        format_tag: format_tag.to_string(),
        header_bytes,
        payload_bytes,
    };
    validate_transfer(policy, &request)
}

pub fn validate_batch(
    policy: &StreamPolicy,
    requests: &[StreamTransferRequest],
) -> Result<BTreeMap<String, StreamCheckReport>, StateContextStreamError> {
    let mut reports = BTreeMap::new();
    for request in requests {
        let report = validate_transfer(policy, request)?;
        if reports.contains_key(&report.plugin_id) {
            return Err(StateContextStreamError::DuplicatePluginEntry(
                report.plugin_id,
            ));
        }
        reports.insert(report.plugin_id.clone(), report);
    }
    Ok(reports)
}

pub fn summarize_by_context(
    reports: &BTreeMap<String, StreamCheckReport>,
) -> Result<BTreeMap<ClapStateContext, ContextAggregate>, StateContextStreamError> {
    let mut summary = BTreeMap::new();
    for report in reports.values() {
        let entry = summary.entry(report.context).or_insert(ContextAggregate {
            count: 0,
            total_bytes: 0,
            max_bytes: 0,
        });
        entry.count = entry
            .count
            .checked_add(1)
            .ok_or(StateContextStreamError::SizeOverflow)?;
        entry.total_bytes = entry
            .total_bytes
            .checked_add(report.total_bytes)
            .ok_or(StateContextStreamError::SizeOverflow)?;
        if report.total_bytes > entry.max_bytes {
            entry.max_bytes = report.total_bytes;
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests;
