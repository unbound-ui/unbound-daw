use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_MAX_TOTAL_BYTES: usize = 4096;
const DEFAULT_MAX_EVENT_BYTES: usize = 256;
const DEFAULT_MAX_EVENT_COUNT: usize = 512;
const DEFAULT_MAX_DROPPED_EVENTS: u64 = 0;
const MIDI_STATUS_MSB_MASK: u8 = 0x80;
const BASIS_POINTS_SCALE: u128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JackMidiPortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiEvent {
    pub port_id: u32,
    pub frame_offset: u32,
    pub byte_len: usize,
    pub raw_status: u8,
    pub sequence_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiBufferSpec {
    pub port_id: u32,
    pub port_name: String,
    pub direction: JackMidiPortDirection,
    pub buffer_frames: u32,
    pub max_total_bytes: usize,
    pub max_event_bytes: usize,
    pub max_event_count: usize,
    pub max_dropped_events: u64,
    pub allow_equal_frame_offset: bool,
    pub require_valid_status_byte: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiBufferSnapshot {
    pub port_id: u32,
    pub cycle_index: u64,
    pub buffer_frames: u32,
    pub declared_lost_events: u64,
    pub events: Vec<JackMidiEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JackMidiViolationKind {
    InvalidSpec,
    PortIdMismatch,
    CycleFramesMismatch,
    MissingSnapshot,
    EmptyEventPayload,
    EventSizeExceeded,
    TotalBytesExceeded,
    EventCountExceeded,
    FrameOffsetOutOfRange,
    FrameOffsetNonMonotonic,
    FrameOffsetNotStrictlyIncreasing,
    InvalidStatusByte,
    DroppedEventCountMismatch,
    DroppedEventLimitExceeded,
    DuplicateSequenceId,
    NonMonotonicSequenceId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiViolation {
    pub kind: JackMidiViolationKind,
    pub port_id: u32,
    pub event_index: Option<usize>,
    pub frame_offset: Option<u32>,
    pub observed: u64,
    pub limit: u64,
    pub message: String,
}

impl fmt::Display for JackMidiViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for JackMidiViolation {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiPortAuditReport {
    pub port_id: u32,
    pub port_name: String,
    pub direction: JackMidiPortDirection,
    pub cycle_index: u64,
    pub accepted_events: usize,
    pub accepted_bytes: usize,
    pub computed_dropped_events: u64,
    pub declared_lost_events: u64,
    pub total_dropped_events: u64,
    pub peak_frame_offset: Option<u32>,
    pub byte_utilization_bps: u32,
    pub status_histogram: BTreeMap<u8, usize>,
    pub unique_frame_offsets: BTreeSet<u32>,
    pub violations: Vec<JackMidiViolation>,
}

impl JackMidiPortAuditReport {
    pub fn is_compliant(&self) -> bool {
        self.violations.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMidiCycleAuditSummary {
    pub total_ports: usize,
    pub compliant_ports: usize,
    pub non_compliant_ports: usize,
    pub total_accepted_events: usize,
    pub total_accepted_bytes: usize,
    pub total_dropped_events: u64,
    pub total_violations: usize,
    pub port_reports: BTreeMap<u32, JackMidiPortAuditReport>,
}

impl JackMidiCycleAuditSummary {
    pub fn is_all_compliant(&self) -> bool {
        self.non_compliant_ports == 0 && self.total_violations == 0
    }
}

pub fn default_realtime_midi_spec(
    port_id: u32,
    port_name: impl Into<String>,
    direction: JackMidiPortDirection,
    buffer_frames: u32,
) -> JackMidiBufferSpec {
    JackMidiBufferSpec {
        port_id,
        port_name: port_name.into(),
        direction,
        buffer_frames,
        max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
        max_event_bytes: DEFAULT_MAX_EVENT_BYTES,
        max_event_count: DEFAULT_MAX_EVENT_COUNT,
        max_dropped_events: DEFAULT_MAX_DROPPED_EVENTS,
        allow_equal_frame_offset: true,
        require_valid_status_byte: true,
    }
}

pub fn estimate_max_3byte_events(max_total_bytes: usize) -> usize {
    max_total_bytes / 3
}

pub fn validate_buffer_spec(spec: &JackMidiBufferSpec) -> Result<(), JackMidiViolation> {
    if spec.port_name.trim().is_empty() {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::InvalidSpec,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: 0,
            limit: 1,
            message: format!("端口 {} 名称不能为空", spec.port_id),
        });
    }
    if spec.buffer_frames == 0 {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::InvalidSpec,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: 0,
            limit: 1,
            message: format!("端口 {} 的周期缓冲帧数必须大于零", spec.port_id),
        });
    }
    if spec.max_total_bytes == 0 {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::InvalidSpec,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: 0,
            limit: 1,
            message: format!("端口 {} 的缓冲总字节上限必须大于零", spec.port_id),
        });
    }
    if spec.max_event_bytes == 0 || spec.max_event_bytes > spec.max_total_bytes {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::InvalidSpec,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: spec.max_event_bytes as u64,
            limit: spec.max_total_bytes as u64,
            message: format!(
                "端口 {} 的单事件字节上限 {} 必须位于 1 到 {} 之间",
                spec.port_id, spec.max_event_bytes, spec.max_total_bytes
            ),
        });
    }
    if spec.max_event_count == 0 {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::InvalidSpec,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: 0,
            limit: 1,
            message: format!("端口 {} 的单周期最大事件数必须大于零", spec.port_id),
        });
    }
    Ok(())
}

pub fn verify_dropped_count_consistency(
    port_id: u32,
    expected_dropped: u64,
    declared_dropped: u64,
) -> Result<(), JackMidiViolation> {
    if expected_dropped != declared_dropped {
        return Err(JackMidiViolation {
            kind: JackMidiViolationKind::DroppedEventCountMismatch,
            port_id,
            event_index: None,
            frame_offset: None,
            observed: declared_dropped,
            limit: expected_dropped,
            message: format!(
                "端口 {} 溢出丢弃计数不一致：声明值 {}，校验值 {}",
                port_id, declared_dropped, expected_dropped
            ),
        });
    }
    Ok(())
}

pub fn compute_byte_utilization_bps(used_bytes: usize, max_total_bytes: usize) -> u32 {
    if max_total_bytes == 0 {
        return 0;
    }
    let scaled =
        (used_bytes as u128).saturating_mul(BASIS_POINTS_SCALE) / (max_total_bytes as u128);
    if scaled > BASIS_POINTS_SCALE {
        BASIS_POINTS_SCALE as u32
    } else {
        scaled as u32
    }
}

pub fn audit_jack_midi_buffer(
    spec: &JackMidiBufferSpec,
    snapshot: &JackMidiBufferSnapshot,
) -> JackMidiPortAuditReport {
    let mut violations = Vec::new();
    let mut status_histogram = BTreeMap::new();
    let mut unique_frame_offsets = BTreeSet::new();
    let mut seen_sequences = BTreeSet::new();

    if let Err(err) = validate_buffer_spec(spec) {
        violations.push(err);
        return JackMidiPortAuditReport {
            port_id: spec.port_id,
            port_name: spec.port_name.clone(),
            direction: spec.direction,
            cycle_index: snapshot.cycle_index,
            accepted_events: 0,
            accepted_bytes: 0,
            computed_dropped_events: 0,
            declared_lost_events: snapshot.declared_lost_events,
            total_dropped_events: snapshot.declared_lost_events,
            peak_frame_offset: None,
            byte_utilization_bps: 0,
            status_histogram,
            unique_frame_offsets,
            violations,
        };
    }

    if snapshot.port_id != spec.port_id {
        violations.push(JackMidiViolation {
            kind: JackMidiViolationKind::PortIdMismatch,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: snapshot.port_id as u64,
            limit: spec.port_id as u64,
            message: format!(
                "快照端口编号 {} 与规范端口编号 {} 不匹配",
                snapshot.port_id, spec.port_id
            ),
        });
    }

    if snapshot.buffer_frames != spec.buffer_frames {
        violations.push(JackMidiViolation {
            kind: JackMidiViolationKind::CycleFramesMismatch,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: snapshot.buffer_frames as u64,
            limit: spec.buffer_frames as u64,
            message: format!(
                "端口 {} 快照周期帧数 {} 与规范帧数 {} 不一致",
                spec.port_id, snapshot.buffer_frames, spec.buffer_frames
            ),
        });
    }

    let mut accepted_events = 0usize;
    let mut accepted_bytes = 0usize;
    let mut computed_dropped_events = 0u64;
    let mut prev_frame_offset: Option<u32> = None;
    let mut prev_sequence_id: Option<u64> = None;
    let mut peak_frame_offset: Option<u32> = None;

    for (idx, event) in snapshot.events.iter().enumerate() {
        let mut event_rejected = false;

        if event.port_id != spec.port_id {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::PortIdMismatch,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.port_id as u64,
                limit: spec.port_id as u64,
                message: format!(
                    "事件 #{} 所属端口编号 {} 与目标端口 {} 不匹配",
                    idx, event.port_id, spec.port_id
                ),
            });
            event_rejected = true;
        }

        if event.frame_offset >= spec.buffer_frames {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::FrameOffsetOutOfRange,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.frame_offset as u64,
                limit: (spec.buffer_frames - 1) as u64,
                message: format!(
                    "事件 #{} 帧偏移 {} 超出周期范围 0..{}",
                    idx, event.frame_offset, spec.buffer_frames
                ),
            });
            event_rejected = true;
        } else if let Some(prev) = prev_frame_offset {
            if spec.allow_equal_frame_offset {
                if event.frame_offset < prev {
                    violations.push(JackMidiViolation {
                        kind: JackMidiViolationKind::FrameOffsetNonMonotonic,
                        port_id: spec.port_id,
                        event_index: Some(idx),
                        frame_offset: Some(event.frame_offset),
                        observed: event.frame_offset as u64,
                        limit: prev as u64,
                        message: format!(
                            "事件 #{} 帧偏移 {} 小于前序帧偏移 {}，违反非递减单调性",
                            idx, event.frame_offset, prev
                        ),
                    });
                    event_rejected = true;
                }
            } else if event.frame_offset <= prev {
                violations.push(JackMidiViolation {
                    kind: JackMidiViolationKind::FrameOffsetNotStrictlyIncreasing,
                    port_id: spec.port_id,
                    event_index: Some(idx),
                    frame_offset: Some(event.frame_offset),
                    observed: event.frame_offset as u64,
                    limit: prev as u64,
                    message: format!(
                        "事件 #{} 帧偏移 {} 未严格大于前序帧偏移 {}",
                        idx, event.frame_offset, prev
                    ),
                });
                event_rejected = true;
            }
        }

        if !seen_sequences.insert(event.sequence_id) {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::DuplicateSequenceId,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.sequence_id,
                limit: prev_sequence_id.unwrap_or(0),
                message: format!("事件 #{} 序号 {} 重复", idx, event.sequence_id),
            });
            event_rejected = true;
        } else if let Some(prev_seq) = prev_sequence_id
            && event.sequence_id < prev_seq
        {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::NonMonotonicSequenceId,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.sequence_id,
                limit: prev_seq,
                message: format!(
                    "事件 #{} 序号 {} 小于前序序号 {}，违反单调递增约束",
                    idx, event.sequence_id, prev_seq
                ),
            });
            event_rejected = true;
        }

        if event.byte_len == 0 {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::EmptyEventPayload,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: 0,
                limit: 1,
                message: format!("事件 #{} 字节长度为零", idx),
            });
            event_rejected = true;
        } else if event.byte_len > spec.max_event_bytes {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::EventSizeExceeded,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.byte_len as u64,
                limit: spec.max_event_bytes as u64,
                message: format!(
                    "事件 #{} 字节长度 {} 超过单事件上限 {}",
                    idx, event.byte_len, spec.max_event_bytes
                ),
            });
            event_rejected = true;
        }

        if spec.require_valid_status_byte && (event.raw_status & MIDI_STATUS_MSB_MASK) == 0 {
            violations.push(JackMidiViolation {
                kind: JackMidiViolationKind::InvalidStatusByte,
                port_id: spec.port_id,
                event_index: Some(idx),
                frame_offset: Some(event.frame_offset),
                observed: event.raw_status as u64,
                limit: MIDI_STATUS_MSB_MASK as u64,
                message: format!(
                    "事件 #{} 状态字节 0x{:02X} 无效，最高位必须置位",
                    idx, event.raw_status
                ),
            });
            event_rejected = true;
        }

        if !event_rejected {
            if accepted_events >= spec.max_event_count {
                computed_dropped_events = computed_dropped_events.saturating_add(1);
                violations.push(JackMidiViolation {
                    kind: JackMidiViolationKind::EventCountExceeded,
                    port_id: spec.port_id,
                    event_index: Some(idx),
                    frame_offset: Some(event.frame_offset),
                    observed: (accepted_events + 1) as u64,
                    limit: spec.max_event_count as u64,
                    message: format!(
                        "事件 #{} 导致端口 {} 接收事件数超过上限 {}",
                        idx, spec.port_id, spec.max_event_count
                    ),
                });
            } else if accepted_bytes.saturating_add(event.byte_len) > spec.max_total_bytes {
                computed_dropped_events = computed_dropped_events.saturating_add(1);
                violations.push(JackMidiViolation {
                    kind: JackMidiViolationKind::TotalBytesExceeded,
                    port_id: spec.port_id,
                    event_index: Some(idx),
                    frame_offset: Some(event.frame_offset),
                    observed: accepted_bytes.saturating_add(event.byte_len) as u64,
                    limit: spec.max_total_bytes as u64,
                    message: format!(
                        "事件 #{} 导致端口 {} 缓冲总字节数超过上限 {}",
                        idx, spec.port_id, spec.max_total_bytes
                    ),
                });
            } else {
                accepted_events = accepted_events.saturating_add(1);
                accepted_bytes = accepted_bytes.saturating_add(event.byte_len);
                prev_frame_offset = Some(event.frame_offset);
                prev_sequence_id = Some(event.sequence_id);
                peak_frame_offset = Some(match peak_frame_offset {
                    Some(current) => current.max(event.frame_offset),
                    None => event.frame_offset,
                });
                unique_frame_offsets.insert(event.frame_offset);
                let status_class = event.raw_status & 0xF0;
                *status_histogram.entry(status_class).or_insert(0) += 1;
            }
        }
    }

    let total_dropped_events =
        computed_dropped_events.saturating_add(snapshot.declared_lost_events);
    if total_dropped_events > spec.max_dropped_events {
        violations.push(JackMidiViolation {
            kind: JackMidiViolationKind::DroppedEventLimitExceeded,
            port_id: spec.port_id,
            event_index: None,
            frame_offset: None,
            observed: total_dropped_events,
            limit: spec.max_dropped_events,
            message: format!(
                "端口 {} 溢出丢弃事件总数 {} 超过允许阈值 {}",
                spec.port_id, total_dropped_events, spec.max_dropped_events
            ),
        });
    }

    let byte_utilization_bps = compute_byte_utilization_bps(accepted_bytes, spec.max_total_bytes);

    JackMidiPortAuditReport {
        port_id: spec.port_id,
        port_name: spec.port_name.clone(),
        direction: spec.direction,
        cycle_index: snapshot.cycle_index,
        accepted_events,
        accepted_bytes,
        computed_dropped_events,
        declared_lost_events: snapshot.declared_lost_events,
        total_dropped_events,
        peak_frame_offset,
        byte_utilization_bps,
        status_histogram,
        unique_frame_offsets,
        violations,
    }
}

pub fn validate_jack_midi_cycle(
    specs: &[JackMidiBufferSpec],
    snapshots: &[JackMidiBufferSnapshot],
) -> JackMidiCycleAuditSummary {
    let mut snapshot_map: BTreeMap<u32, &JackMidiBufferSnapshot> = BTreeMap::new();
    for snap in snapshots {
        snapshot_map.insert(snap.port_id, snap);
    }

    let mut port_reports = BTreeMap::new();
    let mut compliant_ports = 0usize;
    let mut non_compliant_ports = 0usize;
    let mut total_accepted_events = 0usize;
    let mut total_accepted_bytes = 0usize;
    let mut total_dropped_events = 0u64;
    let mut total_violations = 0usize;

    for spec in specs {
        let report = match snapshot_map.get(&spec.port_id) {
            Some(snap) => audit_jack_midi_buffer(spec, snap),
            None => JackMidiPortAuditReport {
                port_id: spec.port_id,
                port_name: spec.port_name.clone(),
                direction: spec.direction,
                cycle_index: 0,
                accepted_events: 0,
                accepted_bytes: 0,
                computed_dropped_events: 0,
                declared_lost_events: 0,
                total_dropped_events: 0,
                peak_frame_offset: None,
                byte_utilization_bps: 0,
                status_histogram: BTreeMap::new(),
                unique_frame_offsets: BTreeSet::new(),
                violations: vec![JackMidiViolation {
                    kind: JackMidiViolationKind::MissingSnapshot,
                    port_id: spec.port_id,
                    event_index: None,
                    frame_offset: None,
                    observed: 0,
                    limit: 1,
                    message: format!("端口 {} 缺少本周期 MIDI 缓冲快照", spec.port_id),
                }],
            },
        };

        if report.is_compliant() {
            compliant_ports += 1;
        } else {
            non_compliant_ports += 1;
        }
        total_accepted_events = total_accepted_events.saturating_add(report.accepted_events);
        total_accepted_bytes = total_accepted_bytes.saturating_add(report.accepted_bytes);
        total_dropped_events = total_dropped_events.saturating_add(report.total_dropped_events);
        total_violations = total_violations.saturating_add(report.violations.len());
        port_reports.insert(spec.port_id, report);
    }

    JackMidiCycleAuditSummary {
        total_ports: specs.len(),
        compliant_ports,
        non_compliant_ports,
        total_accepted_events,
        total_accepted_bytes,
        total_dropped_events,
        total_violations,
        port_reports,
    }
}

#[cfg(test)]
mod tests;
