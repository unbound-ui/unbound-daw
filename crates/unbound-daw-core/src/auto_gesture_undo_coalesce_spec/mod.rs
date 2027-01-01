use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
    Trim,
}

impl AutomationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Read => "读取",
            Self::Touch => "触摸",
            Self::Latch => "保持",
            Self::Write => "写入",
            Self::Trim => "微调",
        }
    }

    pub fn allows_record(self) -> bool {
        !matches!(self, Self::Off | Self::Read)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GestureSource {
    MouseDrag,
    TouchScreen,
    MidiCc,
    OscControl,
    MotorFader,
    ScriptBatch,
}

impl GestureSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MouseDrag => "鼠标拖拽",
            Self::TouchScreen => "触控操作",
            Self::MidiCc => "控制器消息",
            Self::OscControl => "网络控制",
            Self::MotorFader => "电动推子",
            Self::ScriptBatch => "脚本批处理",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePolicy {
    pub merge_window_ms: u64,
    pub max_gesture_duration_ms: u64,
    pub max_merged_entries: usize,
    pub min_value_delta: f64,
    pub break_on_mode_change: bool,
    pub break_on_source_change: bool,
    pub break_on_lane_change: bool,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            merge_window_ms: 450,
            max_gesture_duration_ms: 10_000,
            max_merged_entries: 128,
            min_value_delta: 0.000_1,
            break_on_mode_change: true,
            break_on_source_change: true,
            break_on_lane_change: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GesturePoint {
    pub timestamp_ms: u64,
    pub tick: u64,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GestureEvent {
    pub event_id: u64,
    pub lane_id: String,
    pub mode: AutomationMode,
    pub source: GestureSource,
    pub gesture_active: bool,
    pub timestamp_ms: u64,
    pub tick: u64,
    pub previous_value: f64,
    pub new_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoEntry {
    pub entry_id: u64,
    pub lane_id: String,
    pub mode: AutomationMode,
    pub source: GestureSource,
    pub start_ms: u64,
    pub end_ms: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub before_value: f64,
    pub after_value: f64,
    pub merged_count: usize,
    pub closed: bool,
    pub points: Vec<GesturePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceOutcome {
    OpenedNew(u64),
    MergedInto(u64),
    SplitAndOpened(u64),
    SkippedBelowThreshold,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackSummary {
    pub undo_count: usize,
    pub redo_count: usize,
    pub total_merged_events: usize,
    pub lane_counts: BTreeMap<String, usize>,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GestureCoalesceError {
    ZeroMergeWindow,
    DurationShorterThanWindow,
    ZeroMaxMergedEntries,
    InvalidMinValueDelta,
    EmptyLaneId,
    ModeNotRecordable(AutomationMode),
    NonFiniteValue,
    TimestampRegression { previous_ms: u64, current_ms: u64 },
    NothingToUndo,
    NothingToRedo,
}

impl GestureCoalesceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroMergeWindow => "合并时间窗必须大于零".to_string(),
            Self::DurationShorterThanWindow => "单手势最大时长不能小于合并时间窗".to_string(),
            Self::ZeroMaxMergedEntries => "单条撤销记录的最大合并事件数必须大于零".to_string(),
            Self::InvalidMinValueDelta => "最小数值变化阈值必须为有限非负数".to_string(),
            Self::EmptyLaneId => "自动化通道标识不能为空".to_string(),
            Self::ModeNotRecordable(mode) => {
                format!("当前自动化模式“{}”不允许录制手势", mode.label_zh())
            }
            Self::NonFiniteValue => "手势数值必须为有限浮点数".to_string(),
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => format!(
                "事件时间戳回退：前一时刻 {} 毫秒，当前时刻 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::NothingToUndo => "撤销栈为空，无法执行撤销".to_string(),
            Self::NothingToRedo => "重做栈为空，无法执行重做".to_string(),
        }
    }
}

impl fmt::Display for GestureCoalesceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for GestureCoalesceError {}

pub fn validate_policy(policy: &CoalescePolicy) -> Result<(), GestureCoalesceError> {
    if policy.merge_window_ms == 0 {
        return Err(GestureCoalesceError::ZeroMergeWindow);
    }
    if policy.max_gesture_duration_ms < policy.merge_window_ms {
        return Err(GestureCoalesceError::DurationShorterThanWindow);
    }
    if policy.max_merged_entries == 0 {
        return Err(GestureCoalesceError::ZeroMaxMergedEntries);
    }
    if !policy.min_value_delta.is_finite() || policy.min_value_delta < 0.0 {
        return Err(GestureCoalesceError::InvalidMinValueDelta);
    }
    Ok(())
}

pub fn validate_event(event: &GestureEvent) -> Result<(), GestureCoalesceError> {
    if event.lane_id.trim().is_empty() {
        return Err(GestureCoalesceError::EmptyLaneId);
    }
    if !event.mode.allows_record() {
        return Err(GestureCoalesceError::ModeNotRecordable(event.mode));
    }
    if !event.previous_value.is_finite() || !event.new_value.is_finite() {
        return Err(GestureCoalesceError::NonFiniteValue);
    }
    Ok(())
}

pub fn can_coalesce(active: &UndoEntry, event: &GestureEvent, policy: &CoalescePolicy) -> bool {
    if active.closed {
        return false;
    }
    if policy.break_on_lane_change && active.lane_id != event.lane_id {
        return false;
    }
    if policy.break_on_mode_change && active.mode != event.mode {
        return false;
    }
    if policy.break_on_source_change && active.source != event.source {
        return false;
    }
    if active.merged_count >= policy.max_merged_entries {
        return false;
    }
    if event.timestamp_ms < active.end_ms {
        return false;
    }
    let gap_ms = event.timestamp_ms.saturating_sub(active.end_ms);
    if gap_ms > policy.merge_window_ms {
        return false;
    }
    let span_ms = event.timestamp_ms.saturating_sub(active.start_ms);
    span_ms <= policy.max_gesture_duration_ms
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn fnv1a_64_digest(entries: &[UndoEntry]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0100_0000_01b3;
    for entry in entries {
        for byte in entry.entry_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.lane_id.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.start_ms.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in entry.end_ms.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in normalize_zero(entry.before_value).to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in normalize_zero(entry.after_value).to_bits().to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
        for byte in (entry.merged_count as u64).to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

#[derive(Debug, Clone)]
pub struct GestureUndoStack {
    policy: CoalescePolicy,
    undo_entries: Vec<UndoEntry>,
    redo_entries: Vec<UndoEntry>,
    next_entry_id: u64,
    last_event_ms: Option<u64>,
}

impl GestureUndoStack {
    pub fn new(policy: CoalescePolicy) -> Result<Self, GestureCoalesceError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            undo_entries: Vec::new(),
            redo_entries: Vec::new(),
            next_entry_id: 1,
            last_event_ms: None,
        })
    }

    pub fn policy(&self) -> &CoalescePolicy {
        &self.policy
    }

    pub fn undo_len(&self) -> usize {
        self.undo_entries.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_entries.len()
    }

    pub fn undo_entries(&self) -> &[UndoEntry] {
        &self.undo_entries
    }

    pub fn redo_entries(&self) -> &[UndoEntry] {
        &self.redo_entries
    }

    pub fn end_active_gesture(&mut self) -> bool {
        if let Some(last) = self.undo_entries.last_mut()
            && !last.closed
        {
            last.closed = true;
            return true;
        }
        false
    }

    pub fn record(&mut self, event: GestureEvent) -> Result<CoalesceOutcome, GestureCoalesceError> {
        validate_event(&event)?;
        if let Some(prev_ms) = self.last_event_ms
            && event.timestamp_ms < prev_ms
        {
            return Err(GestureCoalesceError::TimestampRegression {
                previous_ms: prev_ms,
                current_ms: event.timestamp_ms,
            });
        }
        let delta = (event.new_value - event.previous_value).abs();
        if delta < self.policy.min_value_delta {
            self.last_event_ms = Some(event.timestamp_ms);
            if !event.gesture_active {
                self.end_active_gesture();
            }
            return Ok(CoalesceOutcome::SkippedBelowThreshold);
        }

        self.redo_entries.clear();
        self.last_event_ms = Some(event.timestamp_ms);

        let should_merge = self
            .undo_entries
            .last()
            .is_some_and(|entry| can_coalesce(entry, &event, &self.policy));

        if should_merge && let Some(last) = self.undo_entries.last_mut() {
            last.end_ms = event.timestamp_ms;
            last.end_tick = event.tick;
            last.after_value = event.new_value;
            last.merged_count = last.merged_count.saturating_add(1);
            last.points.push(GesturePoint {
                timestamp_ms: event.timestamp_ms,
                tick: event.tick,
                value: event.new_value,
            });
            if !event.gesture_active {
                last.closed = true;
            }
            return Ok(CoalesceOutcome::MergedInto(last.entry_id));
        }

        let had_open = self.end_active_gesture();
        let entry_id = self.next_entry_id;
        self.next_entry_id = self.next_entry_id.saturating_add(1);
        let entry = UndoEntry {
            entry_id,
            lane_id: event.lane_id,
            mode: event.mode,
            source: event.source,
            start_ms: event.timestamp_ms,
            end_ms: event.timestamp_ms,
            start_tick: event.tick,
            end_tick: event.tick,
            before_value: event.previous_value,
            after_value: event.new_value,
            merged_count: 1,
            closed: !event.gesture_active,
            points: vec![GesturePoint {
                timestamp_ms: event.timestamp_ms,
                tick: event.tick,
                value: event.new_value,
            }],
        };
        self.undo_entries.push(entry);
        if had_open {
            Ok(CoalesceOutcome::SplitAndOpened(entry_id))
        } else {
            Ok(CoalesceOutcome::OpenedNew(entry_id))
        }
    }

    pub fn undo(&mut self) -> Result<UndoEntry, GestureCoalesceError> {
        let mut entry = self
            .undo_entries
            .pop()
            .ok_or(GestureCoalesceError::NothingToUndo)?;
        entry.closed = true;
        self.redo_entries.push(entry.clone());
        Ok(entry)
    }

    pub fn redo(&mut self) -> Result<UndoEntry, GestureCoalesceError> {
        let entry = self
            .redo_entries
            .pop()
            .ok_or(GestureCoalesceError::NothingToRedo)?;
        self.undo_entries.push(entry.clone());
        Ok(entry)
    }

    pub fn summary(&self) -> StackSummary {
        let mut total_merged_events = 0usize;
        let mut lane_counts = BTreeMap::new();
        for entry in &self.undo_entries {
            total_merged_events = total_merged_events.saturating_add(entry.merged_count);
            let count = lane_counts.entry(entry.lane_id.clone()).or_insert(0usize);
            *count = count.saturating_add(1);
        }
        StackSummary {
            undo_count: self.undo_entries.len(),
            redo_count: self.redo_entries.len(),
            total_merged_events,
            lane_counts,
            digest_fnv1a64: fnv1a_64_digest(&self.undo_entries),
        }
    }
}

#[cfg(test)]
mod tests;
