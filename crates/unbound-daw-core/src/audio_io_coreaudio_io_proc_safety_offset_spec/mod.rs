use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const COREAUDIO_PROPERTY_SAFETY_OFFSET: u32 = 0x7361_6674;
const COREAUDIO_PROPERTY_DEVICE_LATENCY: u32 = 0x6C74_6E63;
const COREAUDIO_PROPERTY_STREAM_LATENCY: u32 = 0x736C_7463;
const COREAUDIO_PROPERTY_BUFFER_FRAME_SIZE: u32 = 0x6673_697A;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MAX_SAFETY_OFFSET_FRAMES: u32 = 65_536;
const MAX_DEVICE_LATENCY_FRAMES: u32 = 131_072;
const MAX_STREAM_LATENCY_FRAMES: u32 = 131_072;
const MAX_ROUND_TRIP_FRAMES: u64 = 1_000_000;
const DEFAULT_SAFETY_MARGIN_PERCENT: u32 = 15;
const MAX_SAFETY_MARGIN_PERCENT: u32 = 200;
const MIN_IO_PROC_GUARD_FRAMES: u32 = 16;
const MAX_ABS_DRIFT_PPM: f64 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IoDirection {
    Input,
    Output,
}

impl IoDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreAudioPropertyKind {
    SafetyOffset,
    DeviceLatency,
    StreamLatency,
    BufferFrameSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreAudioPropertyQuery {
    pub selector: u32,
    pub kind: CoreAudioPropertyKind,
    pub direction: IoDirection,
    pub element: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SafetyOffsetError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    ZeroBufferFrameSize,
    BufferFrameSizeExceeded {
        frames: u32,
        max_frames: u32,
    },
    SafetyOffsetExceeded {
        direction: IoDirection,
        frames: u32,
        max_frames: u32,
    },
    DeviceLatencyExceeded {
        direction: IoDirection,
        frames: u32,
        max_frames: u32,
    },
    StreamLatencyExceeded {
        stream_id: u32,
        direction: IoDirection,
        frames: u32,
        max_frames: u32,
    },
    InvalidSafetyMarginPercent {
        percent: u32,
        max_percent: u32,
    },
    InvalidChannelCount {
        stream_id: u32,
    },
    DuplicateStreamId {
        stream_id: u32,
        direction: IoDirection,
    },
    MissingStreamForDirection {
        direction: IoDirection,
    },
    InvalidPropertySelector {
        selector: u32,
    },
    InvalidDurationMs {
        duration_ms: f64,
    },
    RoundTripOverflow,
    RoundTripExceedsBudget {
        total_frames: u64,
        max_frames: u64,
    },
    EmptyCallbackWindow,
    ZeroCallbackPeriod,
    TimestampOutOfOrder {
        previous_sample_time: u64,
        current_sample_time: u64,
    },
    CompensationExceedsAvailable {
        requested_frames: u64,
        available_frames: u64,
    },
    InvalidDriftPpm {
        drift_ppm: f64,
    },
    InvalidWindowSeconds {
        window_seconds: f64,
    },
}

impl fmt::Display for SafetyOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::ZeroBufferFrameSize => {
                write!(f, "音频缓冲帧大小不能为 0")
            }
            Self::BufferFrameSizeExceeded { frames, max_frames } => {
                write!(
                    f,
                    "音频缓冲帧大小超出上限：{frames} 帧，最大允许 {max_frames} 帧"
                )
            }
            Self::SafetyOffsetExceeded {
                direction,
                frames,
                max_frames,
            } => {
                write!(
                    f,
                    "{}安全偏移超出上限：{frames} 帧，最大允许 {max_frames} 帧",
                    direction.label_zh()
                )
            }
            Self::DeviceLatencyExceeded {
                direction,
                frames,
                max_frames,
            } => {
                write!(
                    f,
                    "{}设备延迟超出上限：{frames} 帧，最大允许 {max_frames} 帧",
                    direction.label_zh()
                )
            }
            Self::StreamLatencyExceeded {
                stream_id,
                direction,
                frames,
                max_frames,
            } => {
                write!(
                    f,
                    "{}流 {stream_id} 延迟超出上限：{frames} 帧，最大允许 {max_frames} 帧",
                    direction.label_zh()
                )
            }
            Self::InvalidSafetyMarginPercent {
                percent,
                max_percent,
            } => {
                write!(f, "安全裕度百分比无效：{percent}%，最大允许 {max_percent}%")
            }
            Self::InvalidChannelCount { stream_id } => {
                write!(f, "音频流 {stream_id} 通道数不能为 0")
            }
            Self::DuplicateStreamId {
                stream_id,
                direction,
            } => {
                write!(
                    f,
                    "{}方向已存在相同流标识：{stream_id}",
                    direction.label_zh()
                )
            }
            Self::MissingStreamForDirection { direction } => {
                write!(f, "{}方向未注册任何硬件音频流", direction.label_zh())
            }
            Self::InvalidPropertySelector { selector } => {
                write!(f, "不支持的 CoreAudio 属性选择器：0x{selector:08X}")
            }
            Self::InvalidDurationMs { duration_ms } => {
                write!(f, "毫秒时长参数无效：{duration_ms}")
            }
            Self::RoundTripOverflow => {
                write!(f, "往返延迟帧数汇总发生整数溢出")
            }
            Self::RoundTripExceedsBudget {
                total_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "往返延迟总帧数超出规范预算：{total_frames} 帧，上限为 {max_frames} 帧"
                )
            }
            Self::EmptyCallbackWindow => {
                write!(f, "IOProc 回调采样窗口不能为空")
            }
            Self::ZeroCallbackPeriod => {
                write!(f, "IOProc 回调周期帧数不能为 0")
            }
            Self::TimestampOutOfOrder {
                previous_sample_time,
                current_sample_time,
            } => {
                write!(
                    f,
                    "IOProc 回调时间戳乱序：前一帧为 {previous_sample_time}，当前帧为 {current_sample_time}"
                )
            }
            Self::CompensationExceedsAvailable {
                requested_frames,
                available_frames,
            } => {
                write!(
                    f,
                    "请求的补偿偏移超出可用上限：请求 {requested_frames} 帧，可用 {available_frames} 帧"
                )
            }
            Self::InvalidDriftPpm { drift_ppm } => {
                write!(
                    f,
                    "时钟漂移参数无效：{drift_ppm} ppm，绝对值不能超过 {MAX_ABS_DRIFT_PPM} ppm"
                )
            }
            Self::InvalidWindowSeconds { window_seconds } => {
                write!(f, "漂移评估时间窗口无效：{window_seconds} 秒，必须大于 0")
            }
        }
    }
}

impl std::error::Error for SafetyOffsetError {}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, SafetyOffsetError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(SafetyOffsetError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

pub fn validate_property_selector(
    selector: u32,
    direction: IoDirection,
    element: u32,
) -> Result<CoreAudioPropertyQuery, SafetyOffsetError> {
    let kind = match selector {
        COREAUDIO_PROPERTY_SAFETY_OFFSET => CoreAudioPropertyKind::SafetyOffset,
        COREAUDIO_PROPERTY_DEVICE_LATENCY => CoreAudioPropertyKind::DeviceLatency,
        COREAUDIO_PROPERTY_STREAM_LATENCY => CoreAudioPropertyKind::StreamLatency,
        COREAUDIO_PROPERTY_BUFFER_FRAME_SIZE => CoreAudioPropertyKind::BufferFrameSize,
        _ => return Err(SafetyOffsetError::InvalidPropertySelector { selector }),
    };
    Ok(CoreAudioPropertyQuery {
        selector,
        kind,
        direction,
        element,
    })
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: f64) -> Result<f64, SafetyOffsetError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    Ok((frames as f64) * 1_000.0 / sr)
}

pub fn ms_to_frames_ceil(duration_ms: f64, sample_rate_hz: f64) -> Result<u64, SafetyOffsetError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(SafetyOffsetError::InvalidDurationMs { duration_ms });
    }
    let raw = (duration_ms * sr / 1_000.0).ceil();
    if !raw.is_finite() || raw > (MAX_ROUND_TRIP_FRAMES as f64) {
        return Err(SafetyOffsetError::RoundTripExceedsBudget {
            total_frames: MAX_ROUND_TRIP_FRAMES.saturating_add(1),
            max_frames: MAX_ROUND_TRIP_FRAMES,
        });
    }
    Ok(raw as u64)
}

pub fn compute_effective_safety_offset(
    raw_safety_frames: u32,
    buffer_frame_size: u32,
    margin_percent: u32,
    direction: IoDirection,
) -> Result<u32, SafetyOffsetError> {
    if buffer_frame_size == 0 {
        return Err(SafetyOffsetError::ZeroBufferFrameSize);
    }
    if buffer_frame_size > MAX_BUFFER_FRAMES {
        return Err(SafetyOffsetError::BufferFrameSizeExceeded {
            frames: buffer_frame_size,
            max_frames: MAX_BUFFER_FRAMES,
        });
    }
    if raw_safety_frames > MAX_SAFETY_OFFSET_FRAMES {
        return Err(SafetyOffsetError::SafetyOffsetExceeded {
            direction,
            frames: raw_safety_frames,
            max_frames: MAX_SAFETY_OFFSET_FRAMES,
        });
    }
    if margin_percent > MAX_SAFETY_MARGIN_PERCENT {
        return Err(SafetyOffsetError::InvalidSafetyMarginPercent {
            percent: margin_percent,
            max_percent: MAX_SAFETY_MARGIN_PERCENT,
        });
    }

    let raw_u64 = u64::from(raw_safety_frames);
    let margin_num = raw_u64
        .checked_mul(u64::from(margin_percent))
        .ok_or(SafetyOffsetError::RoundTripOverflow)?;
    let margin_frames = margin_num
        .checked_add(99)
        .ok_or(SafetyOffsetError::RoundTripOverflow)?
        / 100;
    let padded = raw_u64
        .checked_add(margin_frames)
        .ok_or(SafetyOffsetError::RoundTripOverflow)?;
    let guarded = padded.max(u64::from(MIN_IO_PROC_GUARD_FRAMES));
    if guarded > u64::from(MAX_SAFETY_OFFSET_FRAMES) {
        return Err(SafetyOffsetError::SafetyOffsetExceeded {
            direction,
            frames: u32::MAX,
            max_frames: MAX_SAFETY_OFFSET_FRAMES,
        });
    }
    Ok(guarded as u32)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamLatencyRecord {
    pub stream_id: u32,
    pub direction: IoDirection,
    pub channel_count: u16,
    pub stream_latency_frames: u32,
    pub stream_sample_rate_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareLatencySnapshot {
    pub sample_rate_hz: f64,
    pub buffer_frame_size: u32,
    pub input_device_latency_frames: u32,
    pub output_device_latency_frames: u32,
    pub input_safety_offset_frames: u32,
    pub output_safety_offset_frames: u32,
    pub safety_margin_percent: u32,
    pub input_streams: BTreeMap<u32, StreamLatencyRecord>,
    pub output_streams: BTreeMap<u32, StreamLatencyRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectionalLatencySummary {
    pub direction: IoDirection,
    pub device_latency_frames: u32,
    pub min_stream_latency_frames: u32,
    pub max_stream_latency_frames: u32,
    pub raw_safety_offset_frames: u32,
    pub effective_safety_offset_frames: u32,
    pub buffer_frame_size: u32,
    pub total_frames: u64,
    pub total_ms: f64,
    pub stream_count: usize,
    pub active_stream_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripLatencyReport {
    pub sample_rate_hz: f64,
    pub input: DirectionalLatencySummary,
    pub output: DirectionalLatencySummary,
    pub round_trip_frames: u64,
    pub round_trip_ms: f64,
    pub software_buffer_contribution_frames: u64,
    pub hardware_fixed_latency_frames: u64,
    pub safety_overhead_frames: u64,
    pub compensated_record_offset_frames: u64,
    pub recommended_pdc_delay_frames: u64,
}

impl HardwareLatencySnapshot {
    pub fn new(sample_rate_hz: f64, buffer_frame_size: u32) -> Result<Self, SafetyOffsetError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        if buffer_frame_size == 0 {
            return Err(SafetyOffsetError::ZeroBufferFrameSize);
        }
        if buffer_frame_size > MAX_BUFFER_FRAMES {
            return Err(SafetyOffsetError::BufferFrameSizeExceeded {
                frames: buffer_frame_size,
                max_frames: MAX_BUFFER_FRAMES,
            });
        }
        Ok(Self {
            sample_rate_hz: sr,
            buffer_frame_size,
            input_device_latency_frames: 0,
            output_device_latency_frames: 0,
            input_safety_offset_frames: 0,
            output_safety_offset_frames: 0,
            safety_margin_percent: DEFAULT_SAFETY_MARGIN_PERCENT,
            input_streams: BTreeMap::new(),
            output_streams: BTreeMap::new(),
        })
    }

    pub fn set_device_latency(
        &mut self,
        direction: IoDirection,
        frames: u32,
    ) -> Result<(), SafetyOffsetError> {
        if frames > MAX_DEVICE_LATENCY_FRAMES {
            return Err(SafetyOffsetError::DeviceLatencyExceeded {
                direction,
                frames,
                max_frames: MAX_DEVICE_LATENCY_FRAMES,
            });
        }
        match direction {
            IoDirection::Input => self.input_device_latency_frames = frames,
            IoDirection::Output => self.output_device_latency_frames = frames,
        }
        Ok(())
    }

    pub fn set_safety_offset(
        &mut self,
        direction: IoDirection,
        frames: u32,
    ) -> Result<(), SafetyOffsetError> {
        if frames > MAX_SAFETY_OFFSET_FRAMES {
            return Err(SafetyOffsetError::SafetyOffsetExceeded {
                direction,
                frames,
                max_frames: MAX_SAFETY_OFFSET_FRAMES,
            });
        }
        match direction {
            IoDirection::Input => self.input_safety_offset_frames = frames,
            IoDirection::Output => self.output_safety_offset_frames = frames,
        }
        Ok(())
    }

    pub fn set_safety_margin_percent(&mut self, percent: u32) -> Result<(), SafetyOffsetError> {
        if percent > MAX_SAFETY_MARGIN_PERCENT {
            return Err(SafetyOffsetError::InvalidSafetyMarginPercent {
                percent,
                max_percent: MAX_SAFETY_MARGIN_PERCENT,
            });
        }
        self.safety_margin_percent = percent;
        Ok(())
    }

    pub fn register_stream(
        &mut self,
        record: StreamLatencyRecord,
    ) -> Result<(), SafetyOffsetError> {
        validate_sample_rate(record.stream_sample_rate_hz)?;
        if record.channel_count == 0 {
            return Err(SafetyOffsetError::InvalidChannelCount {
                stream_id: record.stream_id,
            });
        }
        if record.stream_latency_frames > MAX_STREAM_LATENCY_FRAMES {
            return Err(SafetyOffsetError::StreamLatencyExceeded {
                stream_id: record.stream_id,
                direction: record.direction,
                frames: record.stream_latency_frames,
                max_frames: MAX_STREAM_LATENCY_FRAMES,
            });
        }
        let target = match record.direction {
            IoDirection::Input => &mut self.input_streams,
            IoDirection::Output => &mut self.output_streams,
        };
        if target.contains_key(&record.stream_id) {
            return Err(SafetyOffsetError::DuplicateStreamId {
                stream_id: record.stream_id,
                direction: record.direction,
            });
        }
        target.insert(record.stream_id, record);
        Ok(())
    }

    pub fn summarize_direction(
        &self,
        direction: IoDirection,
    ) -> Result<DirectionalLatencySummary, SafetyOffsetError> {
        let (streams, device_latency_frames, raw_safety_offset_frames) = match direction {
            IoDirection::Input => (
                &self.input_streams,
                self.input_device_latency_frames,
                self.input_safety_offset_frames,
            ),
            IoDirection::Output => (
                &self.output_streams,
                self.output_device_latency_frames,
                self.output_safety_offset_frames,
            ),
        };
        if streams.is_empty() {
            return Err(SafetyOffsetError::MissingStreamForDirection { direction });
        }

        let mut min_stream = u32::MAX;
        let mut max_stream = 0u32;
        let mut active_stream_ids = BTreeSet::new();

        for (stream_id, record) in streams {
            let scaled = scale_stream_latency_to_device_rate(
                record.stream_latency_frames,
                record.stream_sample_rate_hz,
                self.sample_rate_hz,
                record.stream_id,
                direction,
            )?;
            if scaled < min_stream {
                min_stream = scaled;
            }
            if scaled > max_stream {
                max_stream = scaled;
            }
            active_stream_ids.insert(*stream_id);
        }

        let effective_safety_offset_frames = compute_effective_safety_offset(
            raw_safety_offset_frames,
            self.buffer_frame_size,
            self.safety_margin_percent,
            direction,
        )?;

        let total_frames = u64::from(device_latency_frames)
            .checked_add(u64::from(max_stream))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?
            .checked_add(u64::from(effective_safety_offset_frames))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?
            .checked_add(u64::from(self.buffer_frame_size))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?;

        let total_ms = frames_to_ms(total_frames, self.sample_rate_hz)?;

        Ok(DirectionalLatencySummary {
            direction,
            device_latency_frames,
            min_stream_latency_frames: min_stream,
            max_stream_latency_frames: max_stream,
            raw_safety_offset_frames,
            effective_safety_offset_frames,
            buffer_frame_size: self.buffer_frame_size,
            total_frames,
            total_ms,
            stream_count: streams.len(),
            active_stream_ids,
        })
    }

    pub fn compute_round_trip(&self) -> Result<RoundTripLatencyReport, SafetyOffsetError> {
        let input = self.summarize_direction(IoDirection::Input)?;
        let output = self.summarize_direction(IoDirection::Output)?;

        let round_trip_frames = input
            .total_frames
            .checked_add(output.total_frames)
            .ok_or(SafetyOffsetError::RoundTripOverflow)?;
        if round_trip_frames > MAX_ROUND_TRIP_FRAMES {
            return Err(SafetyOffsetError::RoundTripExceedsBudget {
                total_frames: round_trip_frames,
                max_frames: MAX_ROUND_TRIP_FRAMES,
            });
        }

        let software_buffer_contribution_frames = u64::from(self.buffer_frame_size)
            .checked_mul(2)
            .ok_or(SafetyOffsetError::RoundTripOverflow)?;
        let hardware_fixed_latency_frames = u64::from(input.device_latency_frames)
            .checked_add(u64::from(input.max_stream_latency_frames))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?
            .checked_add(u64::from(output.device_latency_frames))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?
            .checked_add(u64::from(output.max_stream_latency_frames))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?;
        let safety_overhead_frames = u64::from(input.effective_safety_offset_frames)
            .checked_add(u64::from(output.effective_safety_offset_frames))
            .ok_or(SafetyOffsetError::RoundTripOverflow)?;

        let round_trip_ms = frames_to_ms(round_trip_frames, self.sample_rate_hz)?;

        Ok(RoundTripLatencyReport {
            sample_rate_hz: self.sample_rate_hz,
            input,
            output,
            round_trip_frames,
            round_trip_ms,
            software_buffer_contribution_frames,
            hardware_fixed_latency_frames,
            safety_overhead_frames,
            compensated_record_offset_frames: round_trip_frames,
            recommended_pdc_delay_frames: round_trip_frames,
        })
    }
}

fn scale_stream_latency_to_device_rate(
    stream_latency_frames: u32,
    stream_sample_rate_hz: f64,
    device_sample_rate_hz: f64,
    stream_id: u32,
    direction: IoDirection,
) -> Result<u32, SafetyOffsetError> {
    let stream_sr = validate_sample_rate(stream_sample_rate_hz)?;
    let device_sr = validate_sample_rate(device_sample_rate_hz)?;
    if (stream_sr - device_sr).abs() <= f64::EPSILON {
        return Ok(stream_latency_frames);
    }
    let scaled = (f64::from(stream_latency_frames) * device_sr / stream_sr).ceil();
    if !scaled.is_finite() || scaled > f64::from(MAX_STREAM_LATENCY_FRAMES) {
        return Err(SafetyOffsetError::StreamLatencyExceeded {
            stream_id,
            direction,
            frames: u32::MAX,
            max_frames: MAX_STREAM_LATENCY_FRAMES,
        });
    }
    Ok(scaled as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoProcCallbackWindow {
    pub sample_time_frames: u64,
    pub host_duration_frames: u64,
    pub callback_frames: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafetyOffsetEvaluation {
    pub required_safety_frames: u32,
    pub configured_safety_frames: u32,
    pub headroom_frames: i64,
    pub is_underrun_risk: bool,
    pub suggested_safety_offset_frames: u32,
}

pub fn evaluate_io_proc_safety(
    windows: &[IoProcCallbackWindow],
    configured_safety_frames: u32,
    buffer_frame_size: u32,
    margin_percent: u32,
    direction: IoDirection,
) -> Result<SafetyOffsetEvaluation, SafetyOffsetError> {
    if windows.is_empty() {
        return Err(SafetyOffsetError::EmptyCallbackWindow);
    }
    let mut previous_time: Option<u64> = None;
    let mut peak_duration: u64 = 0;

    for window in windows {
        if window.callback_frames == 0 {
            return Err(SafetyOffsetError::ZeroCallbackPeriod);
        }
        if let Some(prev) = previous_time {
            if window.sample_time_frames <= prev {
                return Err(SafetyOffsetError::TimestampOutOfOrder {
                    previous_sample_time: prev,
                    current_sample_time: window.sample_time_frames,
                });
            }
        }
        previous_time = Some(window.sample_time_frames);
        if window.host_duration_frames > peak_duration {
            peak_duration = window.host_duration_frames;
        }
    }

    let peak_u32 = if peak_duration > u64::from(MAX_SAFETY_OFFSET_FRAMES) {
        return Err(SafetyOffsetError::SafetyOffsetExceeded {
            direction,
            frames: u32::MAX,
            max_frames: MAX_SAFETY_OFFSET_FRAMES,
        });
    } else {
        peak_duration as u32
    };

    let required_safety_frames =
        compute_effective_safety_offset(peak_u32, buffer_frame_size, margin_percent, direction)?;
    let headroom_frames = i64::from(configured_safety_frames) - i64::from(required_safety_frames);
    let is_underrun_risk = headroom_frames < 0;
    let suggested_safety_offset_frames = configured_safety_frames.max(required_safety_frames);

    Ok(SafetyOffsetEvaluation {
        required_safety_frames,
        configured_safety_frames,
        headroom_frames,
        is_underrun_risk,
        suggested_safety_offset_frames,
    })
}

pub fn compute_recording_compensation_offset(
    report: &RoundTripLatencyReport,
    extra_monitoring_frames: u64,
) -> Result<u64, SafetyOffsetError> {
    let total = report
        .round_trip_frames
        .checked_add(extra_monitoring_frames)
        .ok_or(SafetyOffsetError::RoundTripOverflow)?;
    if total > MAX_ROUND_TRIP_FRAMES {
        return Err(SafetyOffsetError::CompensationExceedsAvailable {
            requested_frames: total,
            available_frames: MAX_ROUND_TRIP_FRAMES,
        });
    }
    Ok(total)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftAdjustedCompensation {
    pub nominal_round_trip_frames: u64,
    pub drift_ppm: f64,
    pub drift_frames_per_second: f64,
    pub adjusted_round_trip_frames: u64,
    pub delta_frames: i64,
}

pub fn compute_drift_adjusted_round_trip(
    nominal_round_trip_frames: u64,
    sample_rate_hz: f64,
    drift_ppm: f64,
    window_seconds: f64,
) -> Result<DriftAdjustedCompensation, SafetyOffsetError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    if !drift_ppm.is_finite() || drift_ppm.abs() > MAX_ABS_DRIFT_PPM {
        return Err(SafetyOffsetError::InvalidDriftPpm { drift_ppm });
    }
    if !window_seconds.is_finite() || window_seconds <= 0.0 {
        return Err(SafetyOffsetError::InvalidWindowSeconds { window_seconds });
    }

    let drift_frames_per_second = sr * drift_ppm / 1_000_000.0;
    let delta_f64 = (drift_frames_per_second * window_seconds).round();
    let delta_frames = delta_f64 as i64;
    let adjusted_i64 = (nominal_round_trip_frames as i64).saturating_add(delta_frames);
    let adjusted_round_trip_frames = if adjusted_i64 < 0 {
        0
    } else {
        adjusted_i64 as u64
    };
    if adjusted_round_trip_frames > MAX_ROUND_TRIP_FRAMES {
        return Err(SafetyOffsetError::RoundTripExceedsBudget {
            total_frames: adjusted_round_trip_frames,
            max_frames: MAX_ROUND_TRIP_FRAMES,
        });
    }

    Ok(DriftAdjustedCompensation {
        nominal_round_trip_frames,
        drift_ppm,
        drift_frames_per_second,
        adjusted_round_trip_frames,
        delta_frames,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompensationLedger {
    pub sample_rate_hz: f64,
    pub baseline_round_trip_frames: u64,
    pub applied_input_compensation_frames: u64,
    pub applied_output_compensation_frames: u64,
    pub stream_offsets: BTreeMap<u32, u64>,
    pub flagged_underrun_streams: BTreeSet<u32>,
}

impl CompensationLedger {
    pub fn from_report(report: &RoundTripLatencyReport) -> Self {
        let mut stream_offsets = BTreeMap::new();
        for stream_id in &report.input.active_stream_ids {
            stream_offsets.insert(*stream_id, report.input.total_frames);
        }
        for stream_id in &report.output.active_stream_ids {
            stream_offsets.insert(*stream_id, report.output.total_frames);
        }
        Self {
            sample_rate_hz: report.sample_rate_hz,
            baseline_round_trip_frames: report.round_trip_frames,
            applied_input_compensation_frames: report.input.total_frames,
            applied_output_compensation_frames: report.output.total_frames,
            stream_offsets,
            flagged_underrun_streams: BTreeSet::new(),
        }
    }

    pub fn realign_stream(
        &mut self,
        stream_id: u32,
        measured_frames: u64,
        max_allowed_frames: u64,
    ) -> Result<i64, SafetyOffsetError> {
        if measured_frames > max_allowed_frames {
            return Err(SafetyOffsetError::CompensationExceedsAvailable {
                requested_frames: measured_frames,
                available_frames: max_allowed_frames,
            });
        }
        let previous = self
            .stream_offsets
            .insert(stream_id, measured_frames)
            .unwrap_or(0);
        Ok(measured_frames as i64 - previous as i64)
    }

    pub fn mark_underrun_stream(&mut self, stream_id: u32) {
        self.flagged_underrun_streams.insert(stream_id);
    }

    pub fn clear_underrun_stream(&mut self, stream_id: u32) -> bool {
        self.flagged_underrun_streams.remove(&stream_id)
    }

    pub fn total_applied_frames(&self) -> Result<u64, SafetyOffsetError> {
        self.applied_input_compensation_frames
            .checked_add(self.applied_output_compensation_frames)
            .ok_or(SafetyOffsetError::RoundTripOverflow)
    }

    pub fn flagged_stream_count(&self) -> usize {
        self.flagged_underrun_streams.len()
    }
}

#[cfg(test)]
mod tests;
