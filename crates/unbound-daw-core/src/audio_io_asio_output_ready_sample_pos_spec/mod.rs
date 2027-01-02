use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputReadyCapability {
    Supported,
    Unsupported,
    Emulated,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsioTriggerMode {
    ImmediateAfterFill,
    DeferredEndOfCallback,
    SkippedUnsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsioSwitchPhase {
    Idle,
    BufferSwitchEntered,
    OutputBuffersFilled,
    OutputReadySignaled,
    Completed,
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsioMonotonicityStatus {
    Monotonic,
    BackwardTimeJump,
    StalledTimestamp,
    SamplePositionRegression,
    SampleRateDriftExceeded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsioOutputReadyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_size_frames: u32,
    },
    InvalidBufferIndex {
        buffer_index: u8,
    },
    InvalidPhaseTransition {
        expected: AsioSwitchPhase,
        actual: AsioSwitchPhase,
    },
    DuplicateOutputReadyCall {
        callback_seq: u64,
    },
    OutputReadyDeadlineExceeded {
        elapsed_ns: u64,
        deadline_ns: u64,
    },
    OutputReadyUnsupported,
    SequenceOutOfOrder {
        previous_seq: u64,
        current_seq: u64,
    },
    DeviceNotRegistered {
        device_id: String,
    },
    DuplicateCallbackSequence {
        device_id: String,
        callback_seq: u64,
    },
    InvalidDriftPolicy {
        max_drift_ppm: u64,
    },
    BackwardTimestamp {
        previous_ns: u64,
        current_ns: u64,
        backward_ns: u64,
    },
    StalledTimestamp {
        timestamp_ns: u64,
        elapsed_ns: u64,
    },
    SamplePositionRegressed {
        previous_pos: u64,
        current_pos: u64,
    },
    ClockDriftExceeded {
        measured_ppm: u64,
        max_allowed_ppm: u64,
    },
    ArithmeticOverflow,
}

impl fmt::Display for AsioOutputReadyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::InvalidBufferSize { buffer_size_frames } => {
                write!(f, "缓冲区大小无效：{buffer_size_frames} 帧，必须大于 0")
            }
            Self::InvalidBufferIndex { buffer_index } => {
                write!(f, "双缓冲索引无效：{buffer_index}，仅允许 0 或 1")
            }
            Self::InvalidPhaseTransition { expected, actual } => {
                write!(f, "回调阶段非法：期望 {:?}，实际 {:?}", expected, actual)
            }
            Self::DuplicateOutputReadyCall { callback_seq } => {
                write!(f, "回调序号 {callback_seq} 重复触发了 ASIOOutputReady")
            }
            Self::OutputReadyDeadlineExceeded {
                elapsed_ns,
                deadline_ns,
            } => {
                write!(
                    f,
                    "ASIOOutputReady 触发超时：已耗时 {elapsed_ns} ns，截止期限 {deadline_ns} ns"
                )
            }
            Self::OutputReadyUnsupported => {
                write!(f, "当前驱动不支持 ASIOOutputReady 低延迟触发")
            }
            Self::SequenceOutOfOrder {
                previous_seq,
                current_seq,
            } => {
                write!(f, "回调序号乱序：前序 {previous_seq}，当前 {current_seq}")
            }
            Self::DeviceNotRegistered { device_id } => {
                write!(f, "ASIO 设备尚未注册：{device_id}")
            }
            Self::DuplicateCallbackSequence {
                device_id,
                callback_seq,
            } => {
                write!(f, "设备 {device_id} 已记录回调序号 {callback_seq}")
            }
            Self::InvalidDriftPolicy { max_drift_ppm } => {
                write!(f, "时钟漂移策略无效：最大允许偏差 {max_drift_ppm} ppm")
            }
            Self::BackwardTimestamp {
                previous_ns,
                current_ns,
                backward_ns,
            } => {
                write!(
                    f,
                    "系统时间戳回退：前值 {previous_ns} ns，当前 {current_ns} ns，回退 {backward_ns} ns"
                )
            }
            Self::StalledTimestamp {
                timestamp_ns,
                elapsed_ns,
            } => {
                write!(
                    f,
                    "系统时间戳停滞：时间戳 {timestamp_ns} ns，间隔 {elapsed_ns} ns"
                )
            }
            Self::SamplePositionRegressed {
                previous_pos,
                current_pos,
            } => {
                write!(
                    f,
                    "采样位置倒退：前值 {previous_pos} 帧，当前 {current_pos} 帧"
                )
            }
            Self::ClockDriftExceeded {
                measured_ppm,
                max_allowed_ppm,
            } => {
                write!(
                    f,
                    "采样时钟漂移超限：实测 {measured_ppm} ppm，阈值 {max_allowed_ppm} ppm"
                )
            }
            Self::ArithmeticOverflow => write!(f, "纳秒或采样计数计算发生整数溢出"),
        }
    }
}

impl std::error::Error for AsioOutputReadyError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsioBufferSwitchTiming {
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub buffer_index: u8,
    pub direct_monitor: bool,
    pub capability: OutputReadyCapability,
    pub safety_margin_ns: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsioOutputReadyDecision {
    pub trigger_mode: AsioTriggerMode,
    pub should_signal: bool,
    pub buffer_period_ns: u64,
    pub deadline_ns: u64,
    pub estimated_latency_saved_ns: u64,
    pub elapsed_since_entry_ns: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioSamplePositionReading {
    pub sample_pos_frames: u64,
    pub system_time_ns: u64,
    pub buffer_index: u8,
    pub callback_seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioMonotonicityPolicy {
    pub max_backward_jitter_ns: u64,
    pub max_stall_ns: u64,
    pub max_drift_ppm: u64,
    pub require_strict_sample_advance: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsioClockValidationReport {
    pub status: AsioMonotonicityStatus,
    pub delta_samples: i128,
    pub delta_time_ns: i128,
    pub expected_delta_samples: u64,
    pub measured_drift_ppm: u64,
    pub is_valid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsioDeviceSwitchRecord {
    pub callback_seq: u64,
    pub buffer_index: u8,
    pub phase: AsioSwitchPhase,
    pub entry_time_ns: u64,
    pub fill_done_time_ns: Option<u64>,
    pub signal_time_ns: Option<u64>,
    pub complete_time_ns: Option<u64>,
    pub reading: Option<AsioSamplePositionReading>,
    pub latency_saved_ns: u64,
}

#[derive(Clone, Debug, Default)]
pub struct AsioOutputReadyLedger {
    timings: BTreeMap<String, AsioBufferSwitchTiming>,
    active_records: BTreeMap<String, AsioDeviceSwitchRecord>,
    completed_sequences: BTreeMap<String, BTreeSet<u64>>,
    last_readings: BTreeMap<String, AsioSamplePositionReading>,
    fault_counts: BTreeMap<String, u64>,
    total_latency_saved_ns: BTreeMap<String, u64>,
}

pub fn compute_buffer_period_ns(
    sample_rate_hz: u32,
    buffer_size_frames: u32,
) -> Result<u64, AsioOutputReadyError> {
    if sample_rate_hz == 0 {
        return Err(AsioOutputReadyError::InvalidSampleRate { sample_rate_hz });
    }
    if buffer_size_frames == 0 {
        return Err(AsioOutputReadyError::InvalidBufferSize { buffer_size_frames });
    }
    let numerator = u128::from(buffer_size_frames)
        .checked_mul(1_000_000_000u128)
        .ok_or(AsioOutputReadyError::ArithmeticOverflow)?;
    let period = numerator / u128::from(sample_rate_hz);
    u64::try_from(period).map_err(|_| AsioOutputReadyError::ArithmeticOverflow)
}

pub fn evaluate_output_ready_trigger(
    timing: &AsioBufferSwitchTiming,
    phase: AsioSwitchPhase,
    elapsed_since_entry_ns: u64,
) -> Result<AsioOutputReadyDecision, AsioOutputReadyError> {
    if timing.buffer_index > 1 {
        return Err(AsioOutputReadyError::InvalidBufferIndex {
            buffer_index: timing.buffer_index,
        });
    }
    let buffer_period_ns =
        compute_buffer_period_ns(timing.sample_rate_hz, timing.buffer_size_frames)?;
    let deadline_ns = buffer_period_ns.saturating_sub(timing.safety_margin_ns);

    match timing.capability {
        OutputReadyCapability::Unsupported | OutputReadyCapability::Unknown => {
            return Ok(AsioOutputReadyDecision {
                trigger_mode: AsioTriggerMode::SkippedUnsupported,
                should_signal: false,
                buffer_period_ns,
                deadline_ns,
                estimated_latency_saved_ns: 0,
                elapsed_since_entry_ns,
            });
        }
        OutputReadyCapability::Supported | OutputReadyCapability::Emulated => {}
    }

    if phase == AsioSwitchPhase::OutputReadySignaled {
        return Err(AsioOutputReadyError::DuplicateOutputReadyCall { callback_seq: 0 });
    }
    if phase != AsioSwitchPhase::OutputBuffersFilled {
        return Err(AsioOutputReadyError::InvalidPhaseTransition {
            expected: AsioSwitchPhase::OutputBuffersFilled,
            actual: phase,
        });
    }
    if elapsed_since_entry_ns > deadline_ns {
        return Err(AsioOutputReadyError::OutputReadyDeadlineExceeded {
            elapsed_ns: elapsed_since_entry_ns,
            deadline_ns,
        });
    }

    let trigger_mode = if timing.direct_monitor {
        AsioTriggerMode::DeferredEndOfCallback
    } else {
        AsioTriggerMode::ImmediateAfterFill
    };

    let estimated_latency_saved_ns = match (timing.capability, trigger_mode) {
        (OutputReadyCapability::Supported, AsioTriggerMode::ImmediateAfterFill) => {
            buffer_period_ns.saturating_sub(elapsed_since_entry_ns)
        }
        (OutputReadyCapability::Supported, AsioTriggerMode::DeferredEndOfCallback) => {
            buffer_period_ns.saturating_sub(elapsed_since_entry_ns) / 2
        }
        _ => 0,
    };

    Ok(AsioOutputReadyDecision {
        trigger_mode,
        should_signal: true,
        buffer_period_ns,
        deadline_ns,
        estimated_latency_saved_ns,
        elapsed_since_entry_ns,
    })
}

pub fn validate_sample_position_monotonicity(
    previous: &AsioSamplePositionReading,
    current: &AsioSamplePositionReading,
    sample_rate_hz: u32,
    policy: &AsioMonotonicityPolicy,
) -> Result<AsioClockValidationReport, AsioOutputReadyError> {
    if sample_rate_hz == 0 {
        return Err(AsioOutputReadyError::InvalidSampleRate { sample_rate_hz });
    }
    if policy.max_drift_ppm == 0 {
        return Err(AsioOutputReadyError::InvalidDriftPolicy {
            max_drift_ppm: policy.max_drift_ppm,
        });
    }
    if current.buffer_index > 1 {
        return Err(AsioOutputReadyError::InvalidBufferIndex {
            buffer_index: current.buffer_index,
        });
    }
    if current.callback_seq <= previous.callback_seq {
        return Err(AsioOutputReadyError::SequenceOutOfOrder {
            previous_seq: previous.callback_seq,
            current_seq: current.callback_seq,
        });
    }

    let delta_samples =
        i128::from(current.sample_pos_frames) - i128::from(previous.sample_pos_frames);
    let delta_time_ns = i128::from(current.system_time_ns) - i128::from(previous.system_time_ns);

    if delta_time_ns < 0 {
        let backward_ns = u64::try_from(delta_time_ns.unsigned_abs())
            .map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?;
        if backward_ns > policy.max_backward_jitter_ns {
            return Ok(AsioClockValidationReport {
                status: AsioMonotonicityStatus::BackwardTimeJump,
                delta_samples,
                delta_time_ns,
                expected_delta_samples: 0,
                measured_drift_ppm: 0,
                is_valid: false,
            });
        }
    }

    if delta_time_ns == 0 && policy.max_stall_ns == 0 {
        return Ok(AsioClockValidationReport {
            status: AsioMonotonicityStatus::StalledTimestamp,
            delta_samples,
            delta_time_ns,
            expected_delta_samples: 0,
            measured_drift_ppm: 0,
            is_valid: false,
        });
    }

    if delta_samples < 0 || (policy.require_strict_sample_advance && delta_samples == 0) {
        return Ok(AsioClockValidationReport {
            status: AsioMonotonicityStatus::SamplePositionRegression,
            delta_samples,
            delta_time_ns,
            expected_delta_samples: 0,
            measured_drift_ppm: 0,
            is_valid: false,
        });
    }

    if delta_time_ns == 0 {
        return Ok(AsioClockValidationReport {
            status: AsioMonotonicityStatus::StalledTimestamp,
            delta_samples,
            delta_time_ns,
            expected_delta_samples: 0,
            measured_drift_ppm: 0,
            is_valid: false,
        });
    }

    let elapsed_ns_u128 = u128::try_from(delta_time_ns.max(0))
        .map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?;
    let expected_u128 = elapsed_ns_u128
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(AsioOutputReadyError::ArithmeticOverflow)?
        / 1_000_000_000u128;
    let expected_delta_samples =
        u64::try_from(expected_u128).map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?;

    let measured_drift_ppm = if expected_u128 == 0 {
        0
    } else {
        let actual_u128 = u128::try_from(delta_samples.max(0))
            .map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?;
        let abs_diff = actual_u128.abs_diff(expected_u128);
        let ppm_u128 = abs_diff
            .checked_mul(1_000_000u128)
            .ok_or(AsioOutputReadyError::ArithmeticOverflow)?
            / expected_u128;
        u64::try_from(ppm_u128).map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?
    };

    if measured_drift_ppm > policy.max_drift_ppm {
        return Ok(AsioClockValidationReport {
            status: AsioMonotonicityStatus::SampleRateDriftExceeded,
            delta_samples,
            delta_time_ns,
            expected_delta_samples,
            measured_drift_ppm,
            is_valid: false,
        });
    }

    Ok(AsioClockValidationReport {
        status: AsioMonotonicityStatus::Monotonic,
        delta_samples,
        delta_time_ns,
        expected_delta_samples,
        measured_drift_ppm,
        is_valid: true,
    })
}

impl AsioOutputReadyLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_device(
        &mut self,
        device_id: impl Into<String>,
        timing: AsioBufferSwitchTiming,
    ) -> Result<(), AsioOutputReadyError> {
        let _ = compute_buffer_period_ns(timing.sample_rate_hz, timing.buffer_size_frames)?;
        if timing.buffer_index > 1 {
            return Err(AsioOutputReadyError::InvalidBufferIndex {
                buffer_index: timing.buffer_index,
            });
        }
        let id = device_id.into();
        self.timings.insert(id.clone(), timing);
        self.completed_sequences.entry(id.clone()).or_default();
        self.fault_counts.entry(id.clone()).or_insert(0);
        self.total_latency_saved_ns.entry(id).or_insert(0);
        Ok(())
    }

    pub fn enter_buffer_switch(
        &mut self,
        device_id: &str,
        callback_seq: u64,
        buffer_index: u8,
        entry_time_ns: u64,
    ) -> Result<(), AsioOutputReadyError> {
        if !self.timings.contains_key(device_id) {
            return Err(AsioOutputReadyError::DeviceNotRegistered {
                device_id: device_id.to_owned(),
            });
        }
        if buffer_index > 1 {
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::InvalidBufferIndex { buffer_index });
        }
        if let Some(done) = self.completed_sequences.get(device_id)
            && done.contains(&callback_seq)
        {
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::DuplicateCallbackSequence {
                device_id: device_id.to_owned(),
                callback_seq,
            });
        }
        if let Some(active) = self.active_records.get(device_id) {
            let actual = active.phase;
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::InvalidPhaseTransition {
                expected: AsioSwitchPhase::Idle,
                actual,
            });
        }
        self.active_records.insert(
            device_id.to_owned(),
            AsioDeviceSwitchRecord {
                callback_seq,
                buffer_index,
                phase: AsioSwitchPhase::BufferSwitchEntered,
                entry_time_ns,
                fill_done_time_ns: None,
                signal_time_ns: None,
                complete_time_ns: None,
                reading: None,
                latency_saved_ns: 0,
            },
        );
        Ok(())
    }

    pub fn mark_output_buffers_filled(
        &mut self,
        device_id: &str,
        fill_done_time_ns: u64,
    ) -> Result<(), AsioOutputReadyError> {
        let Some(record) = self.active_records.get_mut(device_id) else {
            return Err(AsioOutputReadyError::DeviceNotRegistered {
                device_id: device_id.to_owned(),
            });
        };
        if record.phase != AsioSwitchPhase::BufferSwitchEntered {
            let actual = record.phase;
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::InvalidPhaseTransition {
                expected: AsioSwitchPhase::BufferSwitchEntered,
                actual,
            });
        }
        if fill_done_time_ns < record.entry_time_ns {
            let previous_ns = record.entry_time_ns;
            let backward_ns = previous_ns - fill_done_time_ns;
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::BackwardTimestamp {
                previous_ns,
                current_ns: fill_done_time_ns,
                backward_ns,
            });
        }
        record.fill_done_time_ns = Some(fill_done_time_ns);
        record.phase = AsioSwitchPhase::OutputBuffersFilled;
        Ok(())
    }

    pub fn signal_output_ready(
        &mut self,
        device_id: &str,
        signal_time_ns: u64,
    ) -> Result<AsioOutputReadyDecision, AsioOutputReadyError> {
        let timing = match self.timings.get(device_id) {
            Some(t) => t.clone(),
            None => {
                return Err(AsioOutputReadyError::DeviceNotRegistered {
                    device_id: device_id.to_owned(),
                });
            }
        };
        let (phase, callback_seq, entry_time_ns) = match self.active_records.get(device_id) {
            Some(r) => (r.phase, r.callback_seq, r.entry_time_ns),
            None => {
                return Err(AsioOutputReadyError::InvalidPhaseTransition {
                    expected: AsioSwitchPhase::OutputBuffersFilled,
                    actual: AsioSwitchPhase::Idle,
                });
            }
        };
        if phase == AsioSwitchPhase::OutputReadySignaled {
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::DuplicateOutputReadyCall { callback_seq });
        }
        if signal_time_ns < entry_time_ns {
            self.increment_fault(device_id);
            return Err(AsioOutputReadyError::BackwardTimestamp {
                previous_ns: entry_time_ns,
                current_ns: signal_time_ns,
                backward_ns: entry_time_ns - signal_time_ns,
            });
        }
        let elapsed_ns = signal_time_ns - entry_time_ns;
        let decision = match evaluate_output_ready_trigger(&timing, phase, elapsed_ns) {
            Ok(d) => d,
            Err(err) => {
                self.increment_fault(device_id);
                return Err(err);
            }
        };
        if let Some(record) = self.active_records.get_mut(device_id) {
            record.signal_time_ns = Some(signal_time_ns);
            record.latency_saved_ns = decision.estimated_latency_saved_ns;
            if decision.should_signal {
                record.phase = AsioSwitchPhase::OutputReadySignaled;
            }
        }
        Ok(decision)
    }

    pub fn record_sample_position(
        &mut self,
        device_id: &str,
        reading: AsioSamplePositionReading,
        policy: &AsioMonotonicityPolicy,
    ) -> Result<Option<AsioClockValidationReport>, AsioOutputReadyError> {
        let sample_rate_hz = match self.timings.get(device_id) {
            Some(t) => t.sample_rate_hz,
            None => {
                return Err(AsioOutputReadyError::DeviceNotRegistered {
                    device_id: device_id.to_owned(),
                });
            }
        };
        let previous = self.last_readings.get(device_id).copied();
        let report = if let Some(prev) = previous {
            let checked =
                validate_sample_position_monotonicity(&prev, &reading, sample_rate_hz, policy)?;
            if !checked.is_valid {
                self.increment_fault(device_id);
                match checked.status {
                    AsioMonotonicityStatus::BackwardTimeJump => {
                        let backward_ns = u64::try_from(checked.delta_time_ns.unsigned_abs())
                            .map_err(|_| AsioOutputReadyError::ArithmeticOverflow)?;
                        return Err(AsioOutputReadyError::BackwardTimestamp {
                            previous_ns: prev.system_time_ns,
                            current_ns: reading.system_time_ns,
                            backward_ns,
                        });
                    }
                    AsioMonotonicityStatus::StalledTimestamp => {
                        return Err(AsioOutputReadyError::StalledTimestamp {
                            timestamp_ns: reading.system_time_ns,
                            elapsed_ns: 0,
                        });
                    }
                    AsioMonotonicityStatus::SamplePositionRegression => {
                        return Err(AsioOutputReadyError::SamplePositionRegressed {
                            previous_pos: prev.sample_pos_frames,
                            current_pos: reading.sample_pos_frames,
                        });
                    }
                    AsioMonotonicityStatus::SampleRateDriftExceeded => {
                        return Err(AsioOutputReadyError::ClockDriftExceeded {
                            measured_ppm: checked.measured_drift_ppm,
                            max_allowed_ppm: policy.max_drift_ppm,
                        });
                    }
                    AsioMonotonicityStatus::Monotonic => {}
                }
            }
            Some(checked)
        } else {
            None
        };
        self.last_readings.insert(device_id.to_owned(), reading);
        if let Some(record) = self.active_records.get_mut(device_id) {
            record.reading = Some(reading);
        }
        Ok(report)
    }

    pub fn complete_buffer_switch(
        &mut self,
        device_id: &str,
        complete_time_ns: u64,
    ) -> Result<AsioDeviceSwitchRecord, AsioOutputReadyError> {
        let Some(mut record) = self.active_records.remove(device_id) else {
            return Err(AsioOutputReadyError::DeviceNotRegistered {
                device_id: device_id.to_owned(),
            });
        };
        if complete_time_ns < record.entry_time_ns {
            self.increment_fault(device_id);
            let backward_ns = record.entry_time_ns - complete_time_ns;
            let previous_ns = record.entry_time_ns;
            self.active_records.insert(device_id.to_owned(), record);
            return Err(AsioOutputReadyError::BackwardTimestamp {
                previous_ns,
                current_ns: complete_time_ns,
                backward_ns,
            });
        }
        record.complete_time_ns = Some(complete_time_ns);
        record.phase = AsioSwitchPhase::Completed;
        self.completed_sequences
            .entry(device_id.to_owned())
            .or_default()
            .insert(record.callback_seq);
        let saved = self
            .total_latency_saved_ns
            .entry(device_id.to_owned())
            .or_insert(0);
        *saved = saved.saturating_add(record.latency_saved_ns);
        Ok(record)
    }

    pub fn active_record(&self, device_id: &str) -> Option<&AsioDeviceSwitchRecord> {
        self.active_records.get(device_id)
    }

    pub fn completed_sequences(&self, device_id: &str) -> Option<&BTreeSet<u64>> {
        self.completed_sequences.get(device_id)
    }

    pub fn fault_count(&self, device_id: &str) -> u64 {
        self.fault_counts.get(device_id).copied().unwrap_or(0)
    }

    pub fn total_latency_saved_ns(&self, device_id: &str) -> u64 {
        self.total_latency_saved_ns
            .get(device_id)
            .copied()
            .unwrap_or(0)
    }

    fn increment_fault(&mut self, device_id: &str) {
        let entry = self.fault_counts.entry(device_id.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
