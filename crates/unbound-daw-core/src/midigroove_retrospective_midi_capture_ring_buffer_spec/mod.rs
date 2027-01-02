use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_BUFFER_CAPACITY: usize = 8_192;
const DEFAULT_MAX_DURATION_MS: u64 = 300_000;
const DEFAULT_MAX_NOTE_COUNT: usize = 4_096;
const DEFAULT_SILENCE_GAP_MS: u64 = 1_500;
const DEFAULT_MAX_PHRASE_DURATION_MS: u64 = 60_000;
const DEFAULT_MAX_DANGLING_HOLD_MS: u64 = 15_000;
const DEFAULT_CC_COMPACTION_STEP: u8 = 2;
const DEFAULT_CC_MIN_INTERVAL_MS: u64 = 10;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MAX_PITCH_BEND: i16 = 8_191;
const MIN_PITCH_BEND: i16 = -8_192;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const CODEC_HEADER: &str = "MIDIGROOVE_RETRO_CAPTURE_V1";
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    InvalidCapacity {
        value: usize,
        reason: &'static str,
    },
    InvalidDuration {
        value_ms: u64,
        reason: &'static str,
    },
    InvalidPpq {
        value: u32,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNoteNumber {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidController {
        controller: u8,
    },
    InvalidControllerValue {
        value: u8,
    },
    InvalidPitchBend {
        value: i16,
    },
    InvalidProgram {
        program: u8,
    },
    InvalidBpm {
        bpm_milli: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempoMap {
        detail: String,
    },
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
    NonMonotonicSampleFrame {
        previous_frame: u64,
        current_frame: u64,
    },
    EmptyBuffer,
    InvalidRetrievalWindow {
        start_ms: u64,
        end_ms: u64,
    },
    InvalidSequenceRange {
        start_seq: u64,
        end_seq: u64,
    },
    InvalidBarCount {
        bars: u32,
    },
    InvalidPhraseIndex {
        index: usize,
        total: usize,
    },
    InvalidAlignmentParam {
        detail: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    CodecError {
        line: usize,
        detail: String,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity { value, reason } => {
                write!(f, "环形缓冲区容量无效（当前值：{}）：{}", value, reason)
            }
            Self::InvalidDuration { value_ms, reason } => {
                write!(
                    f,
                    "持续时长参数无效（当前值：{} 毫秒）：{}",
                    value_ms, reason
                )
            }
            Self::InvalidPpq { value } => {
                write!(
                    f,
                    "PPQ 分辨率无效（当前值：{}），必须大于 0 且不超过 15360",
                    value
                )
            }
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率无效（当前值：{} Hz），必须在 8000 至 384000 之间",
                    value
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道号越界（当前值：{}），合法范围为 0 至 15",
                    channel
                )
            }
            Self::InvalidNoteNumber { note } => {
                write!(f, "MIDI 音高越界（当前值：{}），合法范围为 0 至 127", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "MIDI 力度值越界（当前值：{}），合法范围为 0 至 127",
                    velocity
                )
            }
            Self::InvalidController { controller } => {
                write!(
                    f,
                    "MIDI 控制器编号越界（当前值：{}），合法范围为 0 至 127",
                    controller
                )
            }
            Self::InvalidControllerValue { value } => {
                write!(
                    f,
                    "MIDI 控制器数值越界（当前值：{}），合法范围为 0 至 127",
                    value
                )
            }
            Self::InvalidPitchBend { value } => {
                write!(
                    f,
                    "弯音轮数值越界（当前值：{}），合法范围为 -8192 至 8191",
                    value
                )
            }
            Self::InvalidProgram { program } => {
                write!(
                    f,
                    "音色程序编号越界（当前值：{}），合法范围为 0 至 127",
                    program
                )
            }
            Self::InvalidBpm { bpm_milli } => {
                write!(
                    f,
                    "速度参数无效（{} 毫拍每分），合法范围为 20000 至 400000",
                    bpm_milli
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效（{}/{}），分子需为 1 至 32，分母需为 2 的幂且在 1 至 32 之间",
                    numerator, denominator
                )
            }
            Self::InvalidTempoMap { detail } => write!(f, "速度映射表校验失败：{}", detail),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳出现非单调倒退（上一事件：{} 毫秒，当前事件：{} 毫秒）",
                    previous_ms, current_ms
                )
            }
            Self::NonMonotonicSampleFrame {
                previous_frame,
                current_frame,
            } => {
                write!(
                    f,
                    "采样帧索引出现非单调倒退（上一帧：{}，当前帧：{}）",
                    previous_frame, current_frame
                )
            }
            Self::EmptyBuffer => write!(f, "回溯捕获环形缓冲区为空，无法执行找回操作"),
            Self::InvalidRetrievalWindow { start_ms, end_ms } => {
                write!(
                    f,
                    "找回时间窗无效（起始：{} 毫秒，结束：{} 毫秒），结束时间必须大于或等于起始时间",
                    start_ms, end_ms
                )
            }
            Self::InvalidSequenceRange { start_seq, end_seq } => {
                write!(
                    f,
                    "找回序列号区间无效（起始：{}，结束：{}），结束序列号必须大于或等于起始序列号",
                    start_seq, end_seq
                )
            }
            Self::InvalidBarCount { bars } => {
                write!(f, "找回小节数量无效（当前值：{}），必须大于 0", bars)
            }
            Self::InvalidPhraseIndex { index, total } => {
                write!(
                    f,
                    "乐句索引越界（请求索引：{}，当前共 {} 个乐句）",
                    index, total
                )
            }
            Self::InvalidAlignmentParam { detail } => write!(f, "节拍对齐参数无效：{}", detail),
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算发生溢出（上下文：{}）", context)
            }
            Self::CodecError { line, detail } => {
                write!(f, "文本编解码失败（第 {} 行）：{}", line, detail)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "文本校验和不一致（期望：{:#018x}，实际：{:#018x}）",
                    expected, actual
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message: String,
    pub timestamp_ms: Option<u64>,
    pub sequence_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureDiagnosticReport {
    pub fingerprint: u64,
    pub entries: Vec<DiagnosticEntry>,
    pub info_count: usize,
    pub warning_count: usize,
    pub error_count: usize,
}

impl CaptureDiagnosticReport {
    pub fn from_entries(fingerprint: u64, entries: Vec<DiagnosticEntry>) -> Self {
        let mut info_count = 0usize;
        let mut warning_count = 0usize;
        let mut error_count = 0usize;
        for entry in &entries {
            match entry.severity {
                DiagnosticSeverity::Info => info_count += 1,
                DiagnosticSeverity::Warning => warning_count += 1,
                DiagnosticSeverity::Error => error_count += 1,
            }
        }
        Self {
            fingerprint,
            entries,
            info_count,
            warning_count,
            error_count,
        }
    }

    pub fn format_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "回溯捕获诊断报告（指纹：{:#018x}）| 信息：{}，警告：{}，错误：{}",
            self.fingerprint, self.info_count, self.warning_count, self.error_count
        ));
        for entry in &self.entries {
            let pos = match (entry.timestamp_ms, entry.sequence_id) {
                (Some(ts), Some(seq)) => format!(" [{}ms/#{}]", ts, seq),
                (Some(ts), None) => format!(" [{}ms]", ts),
                (None, Some(seq)) => format!(" [#{}]", seq),
                (None, None) => String::new(),
            };
            lines.push(format!(
                "- [{}][{}]{} {}",
                entry.severity.as_zh(),
                entry.code,
                pos,
                entry.message
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    EvictOldestEvent,
    EvictOldestPhrase,
    DropIncoming,
    CompactContinuousControllers,
}

impl OverflowPolicy {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::EvictOldestEvent => "evict_oldest_event",
            Self::EvictOldestPhrase => "evict_oldest_phrase",
            Self::DropIncoming => "drop_incoming",
            Self::CompactContinuousControllers => "compact_cc",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "evict_oldest_event" => Some(Self::EvictOldestEvent),
            "evict_oldest_phrase" => Some(Self::EvictOldestPhrase),
            "drop_incoming" => Some(Self::DropIncoming),
            "compact_cc" => Some(Self::CompactContinuousControllers),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTransportState {
    Stopped,
    Playing,
    Paused,
    RecordingArmedSkipped,
}

impl CaptureTransportState {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::RecordingArmedSkipped => "recording_armed_skipped",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "stopped" => Some(Self::Stopped),
            "playing" => Some(Self::Playing),
            "paused" => Some(Self::Paused),
            "recording_armed_skipped" => Some(Self::RecordingArmedSkipped),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(self) -> Result<(), CaptureError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denom {
            return Err(CaptureError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, CaptureError> {
        self.validate()?;
        if ppq == 0 || ppq > 15_360 {
            return Err(CaptureError::InvalidPpq { value: ppq });
        }
        let quarter_ticks = u64::from(ppq);
        let num = u64::from(self.numerator);
        let den = u64::from(self.denominator);
        let total = quarter_ticks
            .checked_mul(4)
            .and_then(|v| v.checked_mul(num))
            .ok_or(CaptureError::ArithmeticOverflow {
                context: "计算小节 Tick 长度",
            })?;
        Ok(total / den)
    }

    pub fn ticks_per_beat(self, ppq: u32) -> Result<u64, CaptureError> {
        self.validate()?;
        if ppq == 0 || ppq > 15_360 {
            return Err(CaptureError::InvalidPpq { value: ppq });
        }
        let total = u64::from(ppq)
            .checked_mul(4)
            .ok_or(CaptureError::ArithmeticOverflow {
                context: "计算单拍 Tick 长度",
            })?;
        Ok(total / u64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat: u8,
    pub tick: u32,
}

impl fmt::Display for BarBeatTick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoSegment {
    pub start_tick: u64,
    pub start_ms: u64,
    pub bpm_milli: u32,
    pub time_signature: TimeSignature,
}

impl TempoSegment {
    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.bpm_milli < MIN_BPM_MILLI || self.bpm_milli > MAX_BPM_MILLI {
            return Err(CaptureError::InvalidBpm {
                bpm_milli: self.bpm_milli,
            });
        }
        self.time_signature.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    pub ppq: u32,
    pub sample_rate: u32,
    pub segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn constant(
        ppq: u32,
        sample_rate: u32,
        bpm_milli: u32,
        time_signature: TimeSignature,
    ) -> Result<Self, CaptureError> {
        let map = Self {
            ppq,
            sample_rate,
            segments: vec![TempoSegment {
                start_tick: 0,
                start_ms: 0,
                bpm_milli,
                time_signature,
            }],
        };
        map.validate()?;
        Ok(map)
    }

    pub fn from_segments(
        ppq: u32,
        sample_rate: u32,
        mut segments: Vec<TempoSegment>,
    ) -> Result<Self, CaptureError> {
        if segments.is_empty() {
            return Err(CaptureError::InvalidTempoMap {
                detail: "速度映射表至少需要包含一个有效段落".to_string(),
            });
        }
        segments.sort_by_key(|seg| seg.start_tick);
        if segments[0].start_tick != 0 {
            return Err(CaptureError::InvalidTempoMap {
                detail: "首个速度段落必须从第 0 Tick 开始".to_string(),
            });
        }
        segments[0].start_ms = 0;
        for seg in &segments {
            seg.validate()?;
        }
        for idx in 1..segments.len() {
            if segments[idx].start_tick <= segments[idx - 1].start_tick {
                return Err(CaptureError::InvalidTempoMap {
                    detail: "速度段落的起始 Tick 必须严格递增且不可重复".to_string(),
                });
            }
            let delta_ticks = segments[idx].start_tick - segments[idx - 1].start_tick;
            let delta_ms = ticks_to_ms_raw(delta_ticks, ppq, segments[idx - 1].bpm_milli)?;
            segments[idx].start_ms = segments[idx - 1].start_ms.checked_add(delta_ms).ok_or(
                CaptureError::ArithmeticOverflow {
                    context: "累计速度段落起始毫秒",
                },
            )?;
        }
        let map = Self {
            ppq,
            sample_rate,
            segments,
        };
        map.validate()?;
        Ok(map)
    }

    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.ppq == 0 || self.ppq > 15_360 {
            return Err(CaptureError::InvalidPpq { value: self.ppq });
        }
        if self.sample_rate < 8_000 || self.sample_rate > 384_000 {
            return Err(CaptureError::InvalidSampleRate {
                value: self.sample_rate,
            });
        }
        if self.segments.is_empty() {
            return Err(CaptureError::InvalidTempoMap {
                detail: "速度映射表不能为空".to_string(),
            });
        }
        if self.segments[0].start_tick != 0 || self.segments[0].start_ms != 0 {
            return Err(CaptureError::InvalidTempoMap {
                detail: "首个速度段落的起始 Tick 和毫秒必须均为 0".to_string(),
            });
        }
        for idx in 0..self.segments.len() {
            self.segments[idx].validate()?;
            if idx > 0 {
                if self.segments[idx].start_tick <= self.segments[idx - 1].start_tick {
                    return Err(CaptureError::InvalidTempoMap {
                        detail: "速度段落起始 Tick 必须严格递增".to_string(),
                    });
                }
                if self.segments[idx].start_ms < self.segments[idx - 1].start_ms {
                    return Err(CaptureError::InvalidTempoMap {
                        detail: "速度段落起始毫秒必须单调不减".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn segment_at_ms(&self, time_ms: u64) -> &TempoSegment {
        let mut chosen = &self.segments[0];
        for seg in &self.segments {
            if seg.start_ms <= time_ms {
                chosen = seg;
            } else {
                break;
            }
        }
        chosen
    }

    pub fn segment_at_tick(&self, tick: u64) -> &TempoSegment {
        let mut chosen = &self.segments[0];
        for seg in &self.segments {
            if seg.start_tick <= tick {
                chosen = seg;
            } else {
                break;
            }
        }
        chosen
    }

    pub fn ms_to_tick(&self, time_ms: u64) -> Result<u64, CaptureError> {
        let seg = self.segment_at_ms(time_ms);
        let delta_ms = time_ms.saturating_sub(seg.start_ms);
        let delta_ticks = ms_to_ticks_raw(delta_ms, self.ppq, seg.bpm_milli)?;
        seg.start_tick
            .checked_add(delta_ticks)
            .ok_or(CaptureError::ArithmeticOverflow {
                context: "毫秒转换 Tick",
            })
    }

    pub fn tick_to_ms(&self, tick: u64) -> Result<u64, CaptureError> {
        let seg = self.segment_at_tick(tick);
        let delta_ticks = tick.saturating_sub(seg.start_tick);
        let delta_ms = ticks_to_ms_raw(delta_ticks, self.ppq, seg.bpm_milli)?;
        seg.start_ms
            .checked_add(delta_ms)
            .ok_or(CaptureError::ArithmeticOverflow {
                context: "Tick 转换毫秒",
            })
    }

    pub fn ms_to_sample_frame(&self, time_ms: u64) -> Result<u64, CaptureError> {
        let prod = u128::from(time_ms)
            .checked_mul(u128::from(self.sample_rate))
            .ok_or(CaptureError::ArithmeticOverflow {
                context: "毫秒转换采样帧",
            })?;
        let frame = (prod + 500) / 1_000;
        u64::try_from(frame).map_err(|_| CaptureError::ArithmeticOverflow {
            context: "采样帧超出 u64 范围",
        })
    }

    pub fn sample_frame_to_ms(&self, sample_frame: u64) -> Result<u64, CaptureError> {
        let prod = u128::from(sample_frame).checked_mul(1_000).ok_or(
            CaptureError::ArithmeticOverflow {
                context: "采样帧转换毫秒",
            },
        )?;
        let sr = u128::from(self.sample_rate);
        let ms = (prod + sr / 2) / sr;
        u64::try_from(ms).map_err(|_| CaptureError::ArithmeticOverflow {
            context: "毫秒值超出 u64 范围",
        })
    }

    pub fn tick_to_bbt(&self, tick: u64) -> Result<BarBeatTick, CaptureError> {
        let mut bar_base: u32 = 1;
        let mut seg_idx: usize = 0;
        while seg_idx + 1 < self.segments.len() && self.segments[seg_idx + 1].start_tick <= tick {
            let span = self.segments[seg_idx + 1].start_tick - self.segments[seg_idx].start_tick;
            let bar_ticks = self.segments[seg_idx]
                .time_signature
                .ticks_per_bar(self.ppq)?;
            if bar_ticks > 0 {
                let bars = span / bar_ticks;
                bar_base = bar_base.saturating_add(bars as u32);
            }
            seg_idx += 1;
        }
        let seg = &self.segments[seg_idx];
        let local_tick = tick.saturating_sub(seg.start_tick);
        let bar_ticks = seg.time_signature.ticks_per_bar(self.ppq)?;
        let beat_ticks = seg.time_signature.ticks_per_beat(self.ppq)?;
        let bar_offset = if bar_ticks > 0 {
            local_tick / bar_ticks
        } else {
            0
        };
        let in_bar = if bar_ticks > 0 {
            local_tick % bar_ticks
        } else {
            0
        };
        let beat_offset = if beat_ticks > 0 {
            in_bar / beat_ticks
        } else {
            0
        };
        let sub_tick = if beat_ticks > 0 {
            in_bar % beat_ticks
        } else {
            0
        };
        Ok(BarBeatTick {
            bar: bar_base.saturating_add(bar_offset as u32),
            beat: (beat_offset as u8).saturating_add(1),
            tick: sub_tick as u32,
        })
    }
}

fn ms_to_ticks_raw(delta_ms: u64, ppq: u32, bpm_milli: u32) -> Result<u64, CaptureError> {
    if ppq == 0 || bpm_milli == 0 {
        return Err(CaptureError::InvalidAlignmentParam {
            detail: "转换 Tick 时 PPQ 与 BPM 必须均大于 0".to_string(),
        });
    }
    let num = u128::from(delta_ms)
        .checked_mul(u128::from(ppq))
        .and_then(|v| v.checked_mul(u128::from(bpm_milli)))
        .ok_or(CaptureError::ArithmeticOverflow {
            context: "毫秒转 Tick 乘法",
        })?;
    let den = 60_000_000u128;
    let ticks = (num + den / 2) / den;
    u64::try_from(ticks).map_err(|_| CaptureError::ArithmeticOverflow {
        context: "Tick 结果超出 u64 范围",
    })
}

fn ticks_to_ms_raw(delta_ticks: u64, ppq: u32, bpm_milli: u32) -> Result<u64, CaptureError> {
    if ppq == 0 || bpm_milli == 0 {
        return Err(CaptureError::InvalidAlignmentParam {
            detail: "转换毫秒时 PPQ 与 BPM 必须均大于 0".to_string(),
        });
    }
    let num = u128::from(delta_ticks).checked_mul(60_000_000u128).ok_or(
        CaptureError::ArithmeticOverflow {
            context: "Tick 转毫秒乘法",
        },
    )?;
    let den = u128::from(ppq).checked_mul(u128::from(bpm_milli)).ok_or(
        CaptureError::ArithmeticOverflow {
            context: "Tick 转毫秒分母计算",
        },
    )?;
    let ms = (num + den / 2) / den;
    u64::try_from(ms).map_err(|_| CaptureError::ArithmeticOverflow {
        context: "毫秒结果超出 u64 范围",
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureConfig {
    pub capacity: usize,
    pub max_duration_ms: u64,
    pub max_note_count: usize,
    pub ppq: u32,
    pub sample_rate: u32,
    pub overflow_policy: OverflowPolicy,
    pub normalize_zero_vel_note_on: bool,
    pub capture_control_changes: bool,
    pub capture_sustain_pedal: bool,
    pub capture_clock_pulses: bool,
    pub skip_when_recording_armed: bool,
    pub latency_compensation_ms: i32,
    pub silence_gap_ms: u64,
    pub max_phrase_duration_ms: u64,
    pub max_dangling_hold_ms: u64,
    pub cc_compaction_step: u8,
    pub cc_min_interval_ms: u64,
    pub allowed_channels: BTreeSet<u8>,
}

impl CaptureConfig {
    pub fn default_studio() -> Self {
        Self {
            capacity: DEFAULT_BUFFER_CAPACITY,
            max_duration_ms: DEFAULT_MAX_DURATION_MS,
            max_note_count: DEFAULT_MAX_NOTE_COUNT,
            ppq: DEFAULT_PPQ,
            sample_rate: DEFAULT_SAMPLE_RATE,
            overflow_policy: OverflowPolicy::EvictOldestEvent,
            normalize_zero_vel_note_on: true,
            capture_control_changes: true,
            capture_sustain_pedal: true,
            capture_clock_pulses: false,
            skip_when_recording_armed: true,
            latency_compensation_ms: 0,
            silence_gap_ms: DEFAULT_SILENCE_GAP_MS,
            max_phrase_duration_ms: DEFAULT_MAX_PHRASE_DURATION_MS,
            max_dangling_hold_ms: DEFAULT_MAX_DANGLING_HOLD_MS,
            cc_compaction_step: DEFAULT_CC_COMPACTION_STEP,
            cc_min_interval_ms: DEFAULT_CC_MIN_INTERVAL_MS,
            allowed_channels: BTreeSet::new(),
        }
    }

    pub fn live_jam_extended() -> Self {
        let mut cfg = Self::default_studio();
        cfg.capacity = 32_768;
        cfg.max_duration_ms = 900_000;
        cfg.max_note_count = 16_384;
        cfg.overflow_policy = OverflowPolicy::EvictOldestPhrase;
        cfg.silence_gap_ms = 2_500;
        cfg.max_phrase_duration_ms = 120_000;
        cfg
    }

    pub fn low_memory_mobile() -> Self {
        let mut cfg = Self::default_studio();
        cfg.capacity = 1_024;
        cfg.max_duration_ms = 60_000;
        cfg.max_note_count = 512;
        cfg.overflow_policy = OverflowPolicy::CompactContinuousControllers;
        cfg.cc_compaction_step = 4;
        cfg.cc_min_interval_ms = 25;
        cfg
    }

    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.capacity < 4 {
            return Err(CaptureError::InvalidCapacity {
                value: self.capacity,
                reason: "容量至少需要为 4",
            });
        }
        if self.capacity > 1_048_576 {
            return Err(CaptureError::InvalidCapacity {
                value: self.capacity,
                reason: "容量不得超过 1048576",
            });
        }
        if self.max_duration_ms == 0 {
            return Err(CaptureError::InvalidDuration {
                value_ms: self.max_duration_ms,
                reason: "最大回溯时长必须大于 0",
            });
        }
        if self.max_note_count == 0 {
            return Err(CaptureError::InvalidCapacity {
                value: self.max_note_count,
                reason: "最大音符数量必须大于 0",
            });
        }
        if self.ppq == 0 || self.ppq > 15_360 {
            return Err(CaptureError::InvalidPpq { value: self.ppq });
        }
        if self.sample_rate < 8_000 || self.sample_rate > 384_000 {
            return Err(CaptureError::InvalidSampleRate {
                value: self.sample_rate,
            });
        }
        if self.silence_gap_ms < 50 {
            return Err(CaptureError::InvalidDuration {
                value_ms: self.silence_gap_ms,
                reason: "静默切分阈值不得小于 50 毫秒",
            });
        }
        if self.max_phrase_duration_ms < self.silence_gap_ms {
            return Err(CaptureError::InvalidDuration {
                value_ms: self.max_phrase_duration_ms,
                reason: "单乐句最大时长不得小于静默切分阈值",
            });
        }
        if self.max_dangling_hold_ms < 100 {
            return Err(CaptureError::InvalidDuration {
                value_ms: self.max_dangling_hold_ms,
                reason: "悬空音符自动收尾上限不得小于 100 毫秒",
            });
        }
        for &ch in &self.allowed_channels {
            if ch > MAX_MIDI_CHANNEL {
                return Err(CaptureError::InvalidChannel { channel: ch });
            }
        }
        Ok(())
    }

    pub fn channel_allowed(&self, channel: u8) -> bool {
        self.allowed_channels.is_empty() || self.allowed_channels.contains(&channel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawMidiEventKind {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBend { value: i16 },
    ChannelPressure { value: u8 },
    PolyAftertouch { note: u8, value: u8 },
    ProgramChange { program: u8 },
    ClockPulse,
    AllNotesOff,
    AllSoundOff,
    ResetAllControllers,
}

impl RawMidiEventKind {
    pub fn validate(self) -> Result<(), CaptureError> {
        match self {
            Self::NoteOn { note, velocity } | Self::NoteOff { note, velocity } => {
                if note > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidNoteNumber { note });
                }
                if velocity > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidVelocity { velocity });
                }
            }
            Self::ControlChange { controller, value } => {
                if controller > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidController { controller });
                }
                if value > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidControllerValue { value });
                }
            }
            Self::PitchBend { value } => {
                if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
                    return Err(CaptureError::InvalidPitchBend { value });
                }
            }
            Self::ChannelPressure { value } => {
                if value > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidControllerValue { value });
                }
            }
            Self::PolyAftertouch { note, value } => {
                if note > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidNoteNumber { note });
                }
                if value > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidControllerValue { value });
                }
            }
            Self::ProgramChange { program } => {
                if program > MAX_MIDI_DATA {
                    return Err(CaptureError::InvalidProgram { program });
                }
            }
            Self::ClockPulse
            | Self::AllNotesOff
            | Self::AllSoundOff
            | Self::ResetAllControllers => {}
        }
        Ok(())
    }

    pub fn is_note_on(self) -> bool {
        matches!(self, Self::NoteOn { velocity, .. } if velocity > 0)
    }

    pub fn is_note_off(self) -> bool {
        matches!(
            self,
            Self::NoteOff { .. } | Self::NoteOn { velocity: 0, .. }
        )
    }

    pub fn is_continuous_controller(self) -> bool {
        matches!(
            self,
            Self::ControlChange { controller, .. } if controller != CC_SUSTAIN_PEDAL
        ) || matches!(self, Self::PitchBend { .. } | Self::ChannelPressure { .. })
    }

    pub fn is_sustain_pedal(self) -> bool {
        matches!(
            self,
            Self::ControlChange {
                controller: CC_SUSTAIN_PEDAL,
                ..
            }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingMidiEvent {
    pub timestamp_ms: u64,
    pub sample_frame: u64,
    pub channel: u8,
    pub port_id: u8,
    pub transport_state: CaptureTransportState,
    pub kind: RawMidiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedMidiEvent {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub sample_frame: u64,
    pub tick: u64,
    pub channel: u8,
    pub port_id: u8,
    pub transport_state: CaptureTransportState,
    pub kind: RawMidiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveNoteEntry {
    sequence_id: u64,
    timestamp_ms: u64,
    tick: u64,
    velocity: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RingBufferStats {
    pub total_pushed: u64,
    pub total_accepted: u64,
    pub total_filtered_out: u64,
    pub total_evicted_events: u64,
    pub total_evicted_phrases: u64,
    pub total_compacted_cc: u64,
    pub total_dropped_overflow: u64,
    pub total_normalized_note_off: u64,
    pub total_orphan_note_off: u64,
    pub total_retriggered_notes: u64,
    pub peak_occupancy: usize,
    pub estimated_memory_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrospectiveRingBuffer {
    config: CaptureConfig,
    tempo_map: TempoMap,
    events: VecDeque<CapturedMidiEvent>,
    active_notes: BTreeMap<(u8, u8, u8), ActiveNoteEntry>,
    next_sequence_id: u64,
    last_timestamp_ms: Option<u64>,
    last_sample_frame: Option<u64>,
    stats: RingBufferStats,
    diagnostics: Vec<DiagnosticEntry>,
}

impl RetrospectiveRingBuffer {
    pub fn new(config: CaptureConfig, tempo_map: TempoMap) -> Result<Self, CaptureError> {
        config.validate()?;
        tempo_map.validate()?;
        Ok(Self {
            config,
            tempo_map,
            events: VecDeque::new(),
            active_notes: BTreeMap::new(),
            next_sequence_id: 1,
            last_timestamp_ms: None,
            last_sample_frame: None,
            stats: RingBufferStats::default(),
            diagnostics: Vec::new(),
        })
    }

    pub fn config(&self) -> &CaptureConfig {
        &self.config
    }

    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub fn stats(&self) -> &RingBufferStats {
        &self.stats
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn events(&self) -> &VecDeque<CapturedMidiEvent> {
        &self.events
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.active_notes.clear();
        self.last_timestamp_ms = None;
        self.last_sample_frame = None;
        self.stats.estimated_memory_bytes = 0;
        self.push_diagnostic(
            DiagnosticSeverity::Info,
            "BUF_CLEARED",
            "环形缓冲区已清空".to_string(),
            None,
            None,
        );
    }

    pub fn update_tempo_map(&mut self, tempo_map: TempoMap) -> Result<(), CaptureError> {
        tempo_map.validate()?;
        self.tempo_map = tempo_map;
        for ev in &mut self.events {
            ev.tick = self.tempo_map.ms_to_tick(ev.timestamp_ms)?;
        }
        Ok(())
    }

    pub fn push_event(&mut self, incoming: IncomingMidiEvent) -> Result<Option<u64>, CaptureError> {
        self.stats.total_pushed += 1;
        if incoming.channel > MAX_MIDI_CHANNEL {
            return Err(CaptureError::InvalidChannel {
                channel: incoming.channel,
            });
        }
        incoming.kind.validate()?;
        if let Some(prev_ms) = self.last_timestamp_ms
            && incoming.timestamp_ms < prev_ms
        {
            return Err(CaptureError::NonMonotonicTimestamp {
                previous_ms: prev_ms,
                current_ms: incoming.timestamp_ms,
            });
        }
        if let Some(prev_frame) = self.last_sample_frame
            && incoming.sample_frame < prev_frame
        {
            return Err(CaptureError::NonMonotonicSampleFrame {
                previous_frame: prev_frame,
                current_frame: incoming.sample_frame,
            });
        }

        if self.config.skip_when_recording_armed
            && incoming.transport_state == CaptureTransportState::RecordingArmedSkipped
        {
            self.stats.total_filtered_out += 1;
            return Ok(None);
        }
        if !self.config.channel_allowed(incoming.channel) {
            self.stats.total_filtered_out += 1;
            return Ok(None);
        }

        let normalized_kind = self.normalize_event_kind(incoming.kind);
        if matches!(normalized_kind, RawMidiEventKind::ClockPulse)
            && !self.config.capture_clock_pulses
        {
            self.stats.total_filtered_out += 1;
            return Ok(None);
        }
        if normalized_kind.is_sustain_pedal() && !self.config.capture_sustain_pedal {
            self.stats.total_filtered_out += 1;
            return Ok(None);
        }
        if !normalized_kind.is_sustain_pedal()
            && matches!(
                normalized_kind,
                RawMidiEventKind::ControlChange { controller, .. }
                    if controller != CC_ALL_NOTES_OFF
                        && controller != CC_ALL_SOUND_OFF
                        && controller != CC_RESET_ALL_CONTROLLERS
            )
            && !self.config.capture_control_changes
        {
            self.stats.total_filtered_out += 1;
            return Ok(None);
        }

        let compensated_ms =
            apply_latency_compensation(incoming.timestamp_ms, self.config.latency_compensation_ms);
        let tick = self.tempo_map.ms_to_tick(compensated_ms)?;

        self.evict_expired(compensated_ms);
        if self.events.len() >= self.config.capacity && !self.make_room_for_new_event() {
            self.stats.total_dropped_overflow += 1;
            self.push_diagnostic(
                DiagnosticSeverity::Warning,
                "BUF_DROP_OVERFLOW",
                "环形缓冲区已满且策略为丢弃新事件，当前事件未写入".to_string(),
                Some(compensated_ms),
                None,
            );
            return Ok(None);
        }

        let seq = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        self.update_active_note_tracker(
            incoming.port_id,
            incoming.channel,
            normalized_kind,
            seq,
            compensated_ms,
            tick,
        );

        let captured = CapturedMidiEvent {
            sequence_id: seq,
            timestamp_ms: compensated_ms,
            sample_frame: incoming.sample_frame,
            tick,
            channel: incoming.channel,
            port_id: incoming.port_id,
            transport_state: incoming.transport_state,
            kind: normalized_kind,
        };
        self.events.push_back(captured);
        self.last_timestamp_ms = Some(incoming.timestamp_ms);
        self.last_sample_frame = Some(incoming.sample_frame);
        self.stats.total_accepted += 1;
        if self.events.len() > self.stats.peak_occupancy {
            self.stats.peak_occupancy = self.events.len();
        }
        self.refresh_memory_estimate();
        Ok(Some(seq))
    }

    pub fn push_batch(&mut self, batch: Vec<IncomingMidiEvent>) -> Result<Vec<u64>, CaptureError> {
        let mut accepted = Vec::new();
        for ev in batch {
            if let Some(seq) = self.push_event(ev)? {
                accepted.push(seq);
            }
        }
        Ok(accepted)
    }

    pub fn evict_before_ms(&mut self, cutoff_ms: u64) -> usize {
        let mut evicted = 0usize;
        while let Some(front) = self.events.front() {
            if front.timestamp_ms < cutoff_ms {
                if let Some(removed) = self.events.pop_front() {
                    self.release_active_if_matches(&removed);
                    evicted += 1;
                    self.stats.total_evicted_events += 1;
                }
            } else {
                break;
            }
        }
        self.refresh_memory_estimate();
        evicted
    }

    pub fn compact_cc_stream(&mut self) -> usize {
        let step = self.config.cc_compaction_step;
        let min_gap = self.config.cc_min_interval_ms;
        if self.events.len() <= 2 {
            return 0;
        }
        let mut last_kept: BTreeMap<(u8, u8, u16), (u64, i16)> = BTreeMap::new();
        let mut kept = VecDeque::with_capacity(self.events.len());
        let mut removed = 0usize;
        let snapshot: Vec<CapturedMidiEvent> = self.events.iter().cloned().collect();
        let len = snapshot.len();
        for (idx, ev) in snapshot.into_iter().enumerate() {
            let is_boundary = idx == 0 || idx + 1 == len;
            let key_val = match ev.kind {
                RawMidiEventKind::ControlChange { controller, value }
                    if controller != CC_SUSTAIN_PEDAL =>
                {
                    Some((u16::from(controller), i16::from(value)))
                }
                RawMidiEventKind::PitchBend { value } => Some((256, value)),
                RawMidiEventKind::ChannelPressure { value } => Some((257, i16::from(value))),
                _ => None,
            };
            if let Some((cc_tag, val)) = key_val
                && !is_boundary
            {
                let key = (ev.port_id, ev.channel, cc_tag);
                if let Some((prev_ms, prev_val)) = last_kept.get(&key).copied() {
                    let is_extreme = val == 0
                        || (cc_tag < 256 && val == 127)
                        || (cc_tag == 256
                            && (val == MIN_PITCH_BEND || val == MAX_PITCH_BEND || val == 0));
                    let diff = (val - prev_val).abs();
                    let gap = ev.timestamp_ms.saturating_sub(prev_ms);
                    if !is_extreme && gap < min_gap && diff <= i16::from(step) {
                        removed += 1;
                        continue;
                    }
                }
                last_kept.insert(key, (ev.timestamp_ms, val));
            }
            kept.push_back(ev);
        }
        self.events = kept;
        self.stats.total_compacted_cc += removed as u64;
        self.refresh_memory_estimate();
        removed
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.config.capacity as u64);
        hash = fnv1a_u64(hash, self.config.max_duration_ms);
        hash = fnv1a_u64(hash, self.tempo_map.ppq as u64);
        hash = fnv1a_u64(hash, self.events.len() as u64);
        for ev in &self.events {
            hash = fnv1a_u64(hash, ev.sequence_id);
            hash = fnv1a_u64(hash, ev.timestamp_ms);
            hash = fnv1a_u64(hash, ev.tick);
            hash = fnv1a_u8(hash, ev.port_id);
            hash = fnv1a_u8(hash, ev.channel);
            hash = fnv1a_event_kind(hash, ev.kind);
        }
        hash
    }

    pub fn diagnostic_report(&self) -> CaptureDiagnosticReport {
        CaptureDiagnosticReport::from_entries(self.fingerprint(), self.diagnostics.clone())
    }

    pub fn segment_phrases(&self, seg_cfg: &PhraseSegmentationConfig) -> Vec<CapturedPhrase> {
        let ordered: Vec<CapturedMidiEvent> = self.events.iter().cloned().collect();
        segment_events_into_phrases(&ordered, seg_cfg)
    }

    pub fn retrieve(&self, request: &RetrievalRequest) -> Result<RecoveredTake, CaptureError> {
        if self.events.is_empty() {
            return Err(CaptureError::EmptyBuffer);
        }
        let filtered = self.select_events_for_request(request)?;
        build_recovered_take(
            &filtered,
            &self.tempo_map,
            self.config.max_dangling_hold_ms,
            request,
        )
    }

    pub fn encode_text(&self) -> String {
        encode_spec_text(&self.config, &self.tempo_map, &self.events)
    }

    fn normalize_event_kind(&mut self, kind: RawMidiEventKind) -> RawMidiEventKind {
        match kind {
            RawMidiEventKind::NoteOn { note, velocity: 0 }
                if self.config.normalize_zero_vel_note_on =>
            {
                self.stats.total_normalized_note_off += 1;
                RawMidiEventKind::NoteOff { note, velocity: 0 }
            }
            RawMidiEventKind::ControlChange {
                controller: CC_ALL_NOTES_OFF,
                ..
            } => RawMidiEventKind::AllNotesOff,
            RawMidiEventKind::ControlChange {
                controller: CC_ALL_SOUND_OFF,
                ..
            } => RawMidiEventKind::AllSoundOff,
            RawMidiEventKind::ControlChange {
                controller: CC_RESET_ALL_CONTROLLERS,
                ..
            } => RawMidiEventKind::ResetAllControllers,
            other => other,
        }
    }

    fn update_active_note_tracker(
        &mut self,
        port_id: u8,
        channel: u8,
        kind: RawMidiEventKind,
        sequence_id: u64,
        timestamp_ms: u64,
        tick: u64,
    ) {
        match kind {
            RawMidiEventKind::NoteOn { note, velocity } if velocity > 0 => {
                let key = (port_id, channel, note);
                if self.active_notes.contains_key(&key) {
                    self.stats.total_retriggered_notes += 1;
                }
                self.active_notes.insert(
                    key,
                    ActiveNoteEntry {
                        sequence_id,
                        timestamp_ms,
                        tick,
                        velocity,
                    },
                );
            }
            RawMidiEventKind::NoteOff { note, .. }
            | RawMidiEventKind::NoteOn { note, velocity: 0 } => {
                let key = (port_id, channel, note);
                if self.active_notes.remove(&key).is_none() {
                    self.stats.total_orphan_note_off += 1;
                    self.push_diagnostic(
                        DiagnosticSeverity::Warning,
                        "ORPHAN_NOTE_OFF",
                        format!(
                            "检测到孤立 NoteOff（端口：{}，通道：{}，音高：{}）",
                            port_id, channel, note
                        ),
                        Some(timestamp_ms),
                        Some(sequence_id),
                    );
                }
            }
            RawMidiEventKind::AllNotesOff | RawMidiEventKind::AllSoundOff => {
                self.active_notes
                    .retain(|(p, c, _), _| !(*p == port_id && *c == channel));
            }
            _ => {}
        }
    }

    fn evict_expired(&mut self, current_ms: u64) {
        let cutoff = current_ms.saturating_sub(self.config.max_duration_ms);
        if cutoff > 0 {
            self.evict_before_ms(cutoff);
        }
    }

    fn make_room_for_new_event(&mut self) -> bool {
        match self.config.overflow_policy {
            OverflowPolicy::EvictOldestEvent => {
                if let Some(removed) = self.events.pop_front() {
                    self.release_active_if_matches(&removed);
                    self.stats.total_evicted_events += 1;
                    true
                } else {
                    false
                }
            }
            OverflowPolicy::EvictOldestPhrase => {
                let seg_cfg = PhraseSegmentationConfig::from_capture_config(&self.config);
                let phrases = self.segment_phrases(&seg_cfg);
                if phrases.len() >= 2 {
                    let drop_count = phrases[0].event_count;
                    for _ in 0..drop_count {
                        if let Some(removed) = self.events.pop_front() {
                            self.release_active_if_matches(&removed);
                            self.stats.total_evicted_events += 1;
                        }
                    }
                    self.stats.total_evicted_phrases += 1;
                    self.events.len() < self.config.capacity
                } else if let Some(removed) = self.events.pop_front() {
                    self.release_active_if_matches(&removed);
                    self.stats.total_evicted_events += 1;
                    true
                } else {
                    false
                }
            }
            OverflowPolicy::DropIncoming => false,
            OverflowPolicy::CompactContinuousControllers => {
                let compacted = self.compact_cc_stream();
                if compacted > 0 && self.events.len() < self.config.capacity {
                    true
                } else if let Some(removed) = self.events.pop_front() {
                    self.release_active_if_matches(&removed);
                    self.stats.total_evicted_events += 1;
                    true
                } else {
                    false
                }
            }
        }
    }

    fn release_active_if_matches(&mut self, removed: &CapturedMidiEvent) {
        if let RawMidiEventKind::NoteOn { note, velocity } = removed.kind
            && velocity > 0
        {
            let key = (removed.port_id, removed.channel, note);
            if let Some(active) = self.active_notes.get(&key)
                && active.sequence_id == removed.sequence_id
            {
                self.active_notes.remove(&key);
            }
        }
    }

    fn refresh_memory_estimate(&mut self) {
        let per_event = 64usize;
        let per_active = 32usize;
        self.stats.estimated_memory_bytes = self
            .events
            .len()
            .saturating_mul(per_event)
            .saturating_add(self.active_notes.len().saturating_mul(per_active));
    }

    fn push_diagnostic(
        &mut self,
        severity: DiagnosticSeverity,
        code: &'static str,
        message: String,
        timestamp_ms: Option<u64>,
        sequence_id: Option<u64>,
    ) {
        if self.diagnostics.len() >= 256 {
            self.diagnostics.remove(0);
        }
        self.diagnostics.push(DiagnosticEntry {
            severity,
            code,
            message,
            timestamp_ms,
            sequence_id,
        });
    }

    fn select_events_for_request(
        &self,
        request: &RetrievalRequest,
    ) -> Result<Vec<CapturedMidiEvent>, CaptureError> {
        let latest_ms = self.events.back().map(|e| e.timestamp_ms).unwrap_or(0);
        let latest_tick = self.events.back().map(|e| e.tick).unwrap_or(0);
        let slice: Vec<CapturedMidiEvent> = match request.mode {
            RetrievalMode::AllBuffered => self.events.iter().cloned().collect(),
            RetrievalMode::LastDurationMs(duration_ms) => {
                if duration_ms == 0 {
                    return Err(CaptureError::InvalidDuration {
                        value_ms: 0,
                        reason: "找回时长必须大于 0",
                    });
                }
                let start_ms = latest_ms.saturating_sub(duration_ms);
                self.events
                    .iter()
                    .filter(|e| e.timestamp_ms >= start_ms)
                    .cloned()
                    .collect()
            }
            RetrievalMode::LastNBars(bars) => {
                if bars == 0 {
                    return Err(CaptureError::InvalidBarCount { bars: 0 });
                }
                let seg = self.tempo_map.segment_at_tick(latest_tick);
                let bar_ticks = seg.time_signature.ticks_per_bar(self.tempo_map.ppq)?;
                let span_ticks = bar_ticks.saturating_mul(u64::from(bars));
                let start_tick = latest_tick.saturating_sub(span_ticks);
                self.events
                    .iter()
                    .filter(|e| e.tick >= start_tick)
                    .cloned()
                    .collect()
            }
            RetrievalMode::LastPhrase => {
                let seg_cfg = PhraseSegmentationConfig::from_capture_config(&self.config);
                let phrases = self.segment_phrases(&seg_cfg);
                let Some(last) = phrases.last() else {
                    return Err(CaptureError::EmptyBuffer);
                };
                self.events
                    .iter()
                    .filter(|e| e.sequence_id >= last.start_seq && e.sequence_id <= last.end_seq)
                    .cloned()
                    .collect()
            }
            RetrievalMode::PhraseIndex(index) => {
                let seg_cfg = PhraseSegmentationConfig::from_capture_config(&self.config);
                let phrases = self.segment_phrases(&seg_cfg);
                let Some(target) = phrases.get(index) else {
                    return Err(CaptureError::InvalidPhraseIndex {
                        index,
                        total: phrases.len(),
                    });
                };
                self.events
                    .iter()
                    .filter(|e| {
                        e.sequence_id >= target.start_seq && e.sequence_id <= target.end_seq
                    })
                    .cloned()
                    .collect()
            }
            RetrievalMode::TimeWindow { start_ms, end_ms } => {
                if end_ms < start_ms {
                    return Err(CaptureError::InvalidRetrievalWindow { start_ms, end_ms });
                }
                self.events
                    .iter()
                    .filter(|e| e.timestamp_ms >= start_ms && e.timestamp_ms <= end_ms)
                    .cloned()
                    .collect()
            }
            RetrievalMode::SequenceRange { start_seq, end_seq } => {
                if end_seq < start_seq {
                    return Err(CaptureError::InvalidSequenceRange { start_seq, end_seq });
                }
                self.events
                    .iter()
                    .filter(|e| e.sequence_id >= start_seq && e.sequence_id <= end_seq)
                    .cloned()
                    .collect()
            }
        };
        let filtered: Vec<CapturedMidiEvent> = slice
            .into_iter()
            .filter(|e| {
                request.channel_filter.is_empty() || request.channel_filter.contains(&e.channel)
            })
            .filter(|e| request.port_filter.is_empty() || request.port_filter.contains(&e.port_id))
            .collect();
        if filtered.is_empty() {
            return Err(CaptureError::EmptyBuffer);
        }
        Ok(filtered)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhraseSegmentationConfig {
    pub silence_gap_ms: u64,
    pub max_phrase_duration_ms: u64,
    pub split_on_transport_change: bool,
    pub split_on_sustain_release: bool,
}

impl PhraseSegmentationConfig {
    pub fn from_capture_config(cfg: &CaptureConfig) -> Self {
        Self {
            silence_gap_ms: cfg.silence_gap_ms,
            max_phrase_duration_ms: cfg.max_phrase_duration_ms,
            split_on_transport_change: true,
            split_on_sustain_release: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhraseBoundaryReason {
    BufferStart,
    SilenceGap,
    TransportTransition,
    MaxDurationCap,
    SustainPedalRelease,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedPhrase {
    pub phrase_index: usize,
    pub boundary_reason: PhraseBoundaryReason,
    pub start_seq: u64,
    pub end_seq: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub duration_ms: u64,
    pub event_count: usize,
    pub note_on_count: usize,
    pub cc_event_count: usize,
    pub min_pitch: Option<u8>,
    pub max_pitch: Option<u8>,
    pub avg_velocity: u8,
    pub density_notes_per_min: u32,
    pub dominant_channel: u8,
}

pub fn segment_events_into_phrases(
    events: &[CapturedMidiEvent],
    cfg: &PhraseSegmentationConfig,
) -> Vec<CapturedPhrase> {
    if events.is_empty() {
        return Vec::new();
    }
    let mut phrases = Vec::new();
    let mut group_start = 0usize;
    let mut reason = PhraseBoundaryReason::BufferStart;
    for idx in 1..events.len() {
        let prev = &events[idx - 1];
        let curr = &events[idx];
        let gap = curr.timestamp_ms.saturating_sub(prev.timestamp_ms);
        let group_dur = curr
            .timestamp_ms
            .saturating_sub(events[group_start].timestamp_ms);
        let next_reason = if gap >= cfg.silence_gap_ms {
            Some(PhraseBoundaryReason::SilenceGap)
        } else if cfg.split_on_transport_change && prev.transport_state != curr.transport_state {
            Some(PhraseBoundaryReason::TransportTransition)
        } else if group_dur >= cfg.max_phrase_duration_ms {
            Some(PhraseBoundaryReason::MaxDurationCap)
        } else if cfg.split_on_sustain_release
            && matches!(
                prev.kind,
                RawMidiEventKind::ControlChange {
                    controller: CC_SUSTAIN_PEDAL,
                    value: 0,
                }
            )
            && curr.kind.is_note_on()
        {
            Some(PhraseBoundaryReason::SustainPedalRelease)
        } else {
            None
        };
        if let Some(split_reason) = next_reason {
            phrases.push(summarize_phrase(
                phrases.len(),
                reason,
                &events[group_start..idx],
            ));
            group_start = idx;
            reason = split_reason;
        }
    }
    phrases.push(summarize_phrase(
        phrases.len(),
        reason,
        &events[group_start..],
    ));
    phrases
}

fn summarize_phrase(
    phrase_index: usize,
    boundary_reason: PhraseBoundaryReason,
    slice: &[CapturedMidiEvent],
) -> CapturedPhrase {
    let start_ev = &slice[0];
    let end_ev = &slice[slice.len() - 1];
    let duration_ms = end_ev.timestamp_ms.saturating_sub(start_ev.timestamp_ms);
    let mut note_on_count = 0usize;
    let mut cc_event_count = 0usize;
    let mut min_pitch: Option<u8> = None;
    let mut max_pitch: Option<u8> = None;
    let mut vel_sum: u64 = 0;
    let mut channel_counts: BTreeMap<u8, usize> = BTreeMap::new();
    for ev in slice {
        *channel_counts.entry(ev.channel).or_insert(0) += 1;
        match ev.kind {
            RawMidiEventKind::NoteOn { note, velocity } if velocity > 0 => {
                note_on_count += 1;
                vel_sum += u64::from(velocity);
                min_pitch = Some(min_pitch.map_or(note, |m| m.min(note)));
                max_pitch = Some(max_pitch.map_or(note, |m| m.max(note)));
            }
            RawMidiEventKind::ControlChange { .. }
            | RawMidiEventKind::PitchBend { .. }
            | RawMidiEventKind::ChannelPressure { .. }
            | RawMidiEventKind::PolyAftertouch { .. } => {
                cc_event_count += 1;
            }
            _ => {}
        }
    }
    let avg_velocity = if note_on_count > 0 {
        (vel_sum / note_on_count as u64) as u8
    } else {
        0
    };
    let density_notes_per_min = if duration_ms > 0 {
        ((u128::from(note_on_count as u64) * 60_000) / u128::from(duration_ms)) as u32
    } else {
        (note_on_count as u32).saturating_mul(60)
    };
    let dominant_channel = channel_counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(ch, _)| ch)
        .unwrap_or(0);
    CapturedPhrase {
        phrase_index,
        boundary_reason,
        start_seq: start_ev.sequence_id,
        end_seq: end_ev.sequence_id,
        start_ms: start_ev.timestamp_ms,
        end_ms: end_ev.timestamp_ms,
        duration_ms,
        event_count: slice.len(),
        note_on_count,
        cc_event_count,
        min_pitch,
        max_pitch,
        avg_velocity,
        density_notes_per_min,
        dominant_channel,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetrievalMode {
    AllBuffered,
    LastDurationMs(u64),
    LastNBars(u32),
    LastPhrase,
    PhraseIndex(usize),
    TimeWindow { start_ms: u64, end_ms: u64 },
    SequenceRange { start_seq: u64, end_seq: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrievalRequest {
    pub mode: RetrievalMode,
    pub respect_sustain_pedal: bool,
    pub include_automation: bool,
    pub min_velocity: u8,
    pub min_duration_ms: u64,
    pub deduplicate_overlapping: bool,
    pub channel_filter: BTreeSet<u8>,
    pub port_filter: BTreeSet<u8>,
}

impl RetrievalRequest {
    pub fn last_phrase() -> Self {
        Self {
            mode: RetrievalMode::LastPhrase,
            respect_sustain_pedal: true,
            include_automation: true,
            min_velocity: 1,
            min_duration_ms: 1,
            deduplicate_overlapping: true,
            channel_filter: BTreeSet::new(),
            port_filter: BTreeSet::new(),
        }
    }

    pub fn last_bars(bars: u32) -> Self {
        let mut req = Self::last_phrase();
        req.mode = RetrievalMode::LastNBars(bars);
        req
    }

    pub fn all_buffered() -> Self {
        let mut req = Self::last_phrase();
        req.mode = RetrievalMode::AllBuffered;
        req
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredNote {
    pub id: u64,
    pub port_id: u8,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub release_velocity: u8,
    pub start_ms: u64,
    pub duration_ms: u64,
    pub start_tick: u64,
    pub duration_tick: u64,
    pub is_sustain_extended: bool,
    pub was_dangling_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredAutomationEvent {
    pub port_id: u8,
    pub channel: u8,
    pub offset_ms: u64,
    pub offset_tick: u64,
    pub kind: RawMidiEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredTake {
    pub origin_ms: u64,
    pub origin_tick: u64,
    pub duration_ms: u64,
    pub duration_tick: u64,
    pub ppq: u32,
    pub notes: Vec<RecoveredNote>,
    pub automation: Vec<RecoveredAutomationEvent>,
    pub dangling_closed_count: usize,
    pub sustain_extended_count: usize,
    pub fingerprint: u64,
}

fn build_recovered_take(
    events: &[CapturedMidiEvent],
    tempo_map: &TempoMap,
    max_dangling_hold_ms: u64,
    request: &RetrievalRequest,
) -> Result<RecoveredTake, CaptureError> {
    let origin_ms = events[0].timestamp_ms;
    let origin_tick = events[0].tick;
    let end_ms = events[events.len() - 1].timestamp_ms;
    let mut active: BTreeMap<(u8, u8, u8), ActiveNoteEntry> = BTreeMap::new();
    let mut sustained: BTreeMap<(u8, u8, u8), ActiveNoteEntry> = BTreeMap::new();
    let mut pedal_down: BTreeMap<(u8, u8), bool> = BTreeMap::new();
    let mut notes = Vec::new();
    let mut automation = Vec::new();
    let mut next_note_id = 1u64;
    let mut sustain_extended_count = 0usize;
    let mut dangling_closed_count = 0usize;

    for ev in events {
        let rel_ms = ev.timestamp_ms.saturating_sub(origin_ms);
        let rel_tick = ev.tick.saturating_sub(origin_tick);
        let ch_key = (ev.port_id, ev.channel);
        match ev.kind {
            RawMidiEventKind::NoteOn { note, velocity } if velocity > 0 => {
                let key = (ev.port_id, ev.channel, note);
                if let Some(prev) = active.remove(&key) {
                    let dur_ms = rel_ms.saturating_sub(prev.timestamp_ms).max(1);
                    let dur_tick = rel_tick.saturating_sub(prev.tick).max(1);
                    if prev.velocity >= request.min_velocity && dur_ms >= request.min_duration_ms {
                        notes.push(RecoveredNote {
                            id: next_note_id,
                            port_id: ev.port_id,
                            channel: ev.channel,
                            pitch: note,
                            velocity: prev.velocity,
                            release_velocity: 0,
                            start_ms: prev.timestamp_ms,
                            duration_ms: dur_ms,
                            start_tick: prev.tick,
                            duration_tick: dur_tick,
                            is_sustain_extended: false,
                            was_dangling_closed: false,
                        });
                        next_note_id += 1;
                    }
                }
                sustained.remove(&key);
                active.insert(
                    key,
                    ActiveNoteEntry {
                        sequence_id: ev.sequence_id,
                        timestamp_ms: rel_ms,
                        tick: rel_tick,
                        velocity,
                    },
                );
            }
            RawMidiEventKind::NoteOff { note, velocity }
            | RawMidiEventKind::NoteOn {
                note,
                velocity: velocity @ 0,
            } => {
                let key = (ev.port_id, ev.channel, note);
                if let Some(prev) = active.remove(&key) {
                    let hold = request.respect_sustain_pedal
                        && pedal_down.get(&ch_key).copied().unwrap_or(false);
                    if hold {
                        sustained.insert(key, prev);
                    } else {
                        let dur_ms = rel_ms.saturating_sub(prev.timestamp_ms).max(1);
                        let dur_tick = rel_tick.saturating_sub(prev.tick).max(1);
                        if prev.velocity >= request.min_velocity
                            && dur_ms >= request.min_duration_ms
                        {
                            notes.push(RecoveredNote {
                                id: next_note_id,
                                port_id: ev.port_id,
                                channel: ev.channel,
                                pitch: note,
                                velocity: prev.velocity,
                                release_velocity: velocity,
                                start_ms: prev.timestamp_ms,
                                duration_ms: dur_ms,
                                start_tick: prev.tick,
                                duration_tick: dur_tick,
                                is_sustain_extended: false,
                                was_dangling_closed: false,
                            });
                            next_note_id += 1;
                        }
                    }
                }
            }
            RawMidiEventKind::ControlChange {
                controller: CC_SUSTAIN_PEDAL,
                value,
            } => {
                let down = value >= 64;
                pedal_down.insert(ch_key, down);
                if !down && request.respect_sustain_pedal {
                    let release_keys: Vec<(u8, u8, u8)> = sustained
                        .keys()
                        .copied()
                        .filter(|&(p, c, _)| p == ev.port_id && c == ev.channel)
                        .collect();
                    for key in release_keys {
                        if let Some(prev) = sustained.remove(&key) {
                            let dur_ms = rel_ms.saturating_sub(prev.timestamp_ms).max(1);
                            let dur_tick = rel_tick.saturating_sub(prev.tick).max(1);
                            if prev.velocity >= request.min_velocity
                                && dur_ms >= request.min_duration_ms
                            {
                                sustain_extended_count += 1;
                                notes.push(RecoveredNote {
                                    id: next_note_id,
                                    port_id: key.0,
                                    channel: key.1,
                                    pitch: key.2,
                                    velocity: prev.velocity,
                                    release_velocity: 0,
                                    start_ms: prev.timestamp_ms,
                                    duration_ms: dur_ms,
                                    start_tick: prev.tick,
                                    duration_tick: dur_tick,
                                    is_sustain_extended: true,
                                    was_dangling_closed: false,
                                });
                                next_note_id += 1;
                            }
                        }
                    }
                }
                if request.include_automation {
                    automation.push(RecoveredAutomationEvent {
                        port_id: ev.port_id,
                        channel: ev.channel,
                        offset_ms: rel_ms,
                        offset_tick: rel_tick,
                        kind: ev.kind,
                    });
                }
            }
            RawMidiEventKind::AllNotesOff | RawMidiEventKind::AllSoundOff => {
                let keys: Vec<(u8, u8, u8)> = active
                    .keys()
                    .copied()
                    .chain(sustained.keys().copied())
                    .filter(|&(p, c, _)| p == ev.port_id && c == ev.channel)
                    .collect();
                for key in keys {
                    if let Some(prev) = active.remove(&key).or_else(|| sustained.remove(&key)) {
                        let dur_ms = rel_ms.saturating_sub(prev.timestamp_ms).max(1);
                        let dur_tick = rel_tick.saturating_sub(prev.tick).max(1);
                        if prev.velocity >= request.min_velocity
                            && dur_ms >= request.min_duration_ms
                        {
                            notes.push(RecoveredNote {
                                id: next_note_id,
                                port_id: key.0,
                                channel: key.1,
                                pitch: key.2,
                                velocity: prev.velocity,
                                release_velocity: 0,
                                start_ms: prev.timestamp_ms,
                                duration_ms: dur_ms,
                                start_tick: prev.tick,
                                duration_tick: dur_tick,
                                is_sustain_extended: false,
                                was_dangling_closed: true,
                            });
                            next_note_id += 1;
                            dangling_closed_count += 1;
                        }
                    }
                }
            }
            other => {
                if request.include_automation && !matches!(other, RawMidiEventKind::ClockPulse) {
                    automation.push(RecoveredAutomationEvent {
                        port_id: ev.port_id,
                        channel: ev.channel,
                        offset_ms: rel_ms,
                        offset_tick: rel_tick,
                        kind: other,
                    });
                }
            }
        }
    }

    let tail_rel_ms = end_ms.saturating_sub(origin_ms);
    let dangling: Vec<((u8, u8, u8), ActiveNoteEntry, bool)> = active
        .into_iter()
        .map(|(k, v)| (k, v, false))
        .chain(sustained.into_iter().map(|(k, v)| (k, v, true)))
        .collect();
    for (key, prev, was_sustained) in dangling {
        let clamped_end_ms =
            tail_rel_ms.min(prev.timestamp_ms.saturating_add(max_dangling_hold_ms));
        let dur_ms = clamped_end_ms.saturating_sub(prev.timestamp_ms).max(1);
        let dur_tick = ms_to_ticks_raw(
            dur_ms,
            tempo_map.ppq,
            tempo_map.segment_at_ms(origin_ms).bpm_milli,
        )
        .unwrap_or(1)
        .max(1);
        if prev.velocity >= request.min_velocity && dur_ms >= request.min_duration_ms {
            dangling_closed_count += 1;
            if was_sustained {
                sustain_extended_count += 1;
            }
            notes.push(RecoveredNote {
                id: next_note_id,
                port_id: key.0,
                channel: key.1,
                pitch: key.2,
                velocity: prev.velocity,
                release_velocity: 0,
                start_ms: prev.timestamp_ms,
                duration_ms: dur_ms,
                start_tick: prev.tick,
                duration_tick: dur_tick,
                is_sustain_extended: was_sustained,
                was_dangling_closed: true,
            });
            next_note_id += 1;
        }
    }

    notes.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.id));
    if request.deduplicate_overlapping {
        notes = deduplicate_notes(&notes, 10);
    }

    let duration_ms = notes
        .iter()
        .map(|n| n.start_ms.saturating_add(n.duration_ms))
        .max()
        .unwrap_or_else(|| end_ms.saturating_sub(origin_ms));
    let duration_tick = notes
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_tick))
        .max()
        .unwrap_or_else(|| events[events.len() - 1].tick.saturating_sub(origin_tick));
    let fingerprint = fingerprint_take(origin_ms, origin_tick, &notes, &automation);

    Ok(RecoveredTake {
        origin_ms,
        origin_tick,
        duration_ms,
        duration_tick,
        ppq: tempo_map.ppq,
        notes,
        automation,
        dangling_closed_count,
        sustain_extended_count,
        fingerprint,
    })
}

pub fn deduplicate_notes(notes: &[RecoveredNote], tick_tolerance: u64) -> Vec<RecoveredNote> {
    let mut result: Vec<RecoveredNote> = Vec::with_capacity(notes.len());
    for note in notes {
        let duplicate_idx = result.iter().position(|existing| {
            existing.port_id == note.port_id
                && existing.channel == note.channel
                && existing.pitch == note.pitch
                && existing.start_tick.abs_diff(note.start_tick) <= tick_tolerance
        });
        if let Some(idx) = duplicate_idx {
            if note.velocity > result[idx].velocity {
                result[idx] = note.clone();
            }
        } else {
            result.push(note.clone());
        }
    }
    result
}

pub fn merge_overlapping_takes(
    a: &RecoveredTake,
    b: &RecoveredTake,
    tick_tolerance: u64,
) -> RecoveredTake {
    let origin_ms = a.origin_ms.min(b.origin_ms);
    let origin_tick = a.origin_tick.min(b.origin_tick);
    let shift_a_ms = a.origin_ms.saturating_sub(origin_ms);
    let shift_b_ms = b.origin_ms.saturating_sub(origin_ms);
    let shift_a_tick = a.origin_tick.saturating_sub(origin_tick);
    let shift_b_tick = b.origin_tick.saturating_sub(origin_tick);

    let mut combined = Vec::with_capacity(a.notes.len() + b.notes.len());
    for n in &a.notes {
        let mut cloned = n.clone();
        cloned.start_ms = cloned.start_ms.saturating_add(shift_a_ms);
        cloned.start_tick = cloned.start_tick.saturating_add(shift_a_tick);
        combined.push(cloned);
    }
    for n in &b.notes {
        let mut cloned = n.clone();
        cloned.start_ms = cloned.start_ms.saturating_add(shift_b_ms);
        cloned.start_tick = cloned.start_tick.saturating_add(shift_b_tick);
        combined.push(cloned);
    }
    combined.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.id));
    let mut deduped = deduplicate_notes(&combined, tick_tolerance);
    for (idx, n) in deduped.iter_mut().enumerate() {
        n.id = (idx + 1) as u64;
    }

    let mut automation = Vec::with_capacity(a.automation.len() + b.automation.len());
    for ev in &a.automation {
        let mut cloned = ev.clone();
        cloned.offset_ms = cloned.offset_ms.saturating_add(shift_a_ms);
        cloned.offset_tick = cloned.offset_tick.saturating_add(shift_a_tick);
        automation.push(cloned);
    }
    for ev in &b.automation {
        let mut cloned = ev.clone();
        cloned.offset_ms = cloned.offset_ms.saturating_add(shift_b_ms);
        cloned.offset_tick = cloned.offset_tick.saturating_add(shift_b_tick);
        automation.push(cloned);
    }
    automation.sort_by_key(|e| (e.offset_tick, e.channel, e.port_id));

    let duration_ms = deduped
        .iter()
        .map(|n| n.start_ms.saturating_add(n.duration_ms))
        .max()
        .unwrap_or(0);
    let duration_tick = deduped
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_tick))
        .max()
        .unwrap_or(0);
    let fingerprint = fingerprint_take(origin_ms, origin_tick, &deduped, &automation);
    RecoveredTake {
        origin_ms,
        origin_tick,
        duration_ms,
        duration_tick,
        ppq: a.ppq,
        notes: deduped,
        automation,
        dangling_closed_count: a.dangling_closed_count + b.dangling_closed_count,
        sustain_extended_count: a.sustain_extended_count + b.sustain_extended_count,
        fingerprint,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl QuantizeGrid {
    pub fn step_ticks(self, ppq: u32) -> Result<u64, CaptureError> {
        if ppq == 0 || ppq > 15_360 {
            return Err(CaptureError::InvalidPpq { value: ppq });
        }
        let p = u64::from(ppq);
        let step = match self {
            Self::Quarter => p,
            Self::Eighth => p / 2,
            Self::EighthTriplet => p / 3,
            Self::Sixteenth => p / 4,
            Self::SixteenthTriplet => p / 6,
            Self::ThirtySecond => p / 8,
        };
        Ok(step.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatAlignmentMode {
    LockToTransportTimeline,
    AlignFirstNoteToDownbeat,
    AlignFirstNoteToNearestBeat,
    AlignPeakAccentToDownbeat,
    EstimateFreeTempoAndAlign,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatAlignmentConfig {
    pub mode: BeatAlignmentMode,
    pub grid: Option<QuantizeGrid>,
    pub strength_permille: u16,
    pub swing_permille: u16,
    pub preserve_duration: bool,
    pub max_shift_ticks: Option<u64>,
    pub min_bpm_milli: u32,
    pub max_bpm_milli: u32,
}

impl BeatAlignmentConfig {
    pub fn downbeat_snap(grid: Option<QuantizeGrid>) -> Self {
        Self {
            mode: BeatAlignmentMode::AlignFirstNoteToDownbeat,
            grid,
            strength_permille: 800,
            swing_permille: 0,
            preserve_duration: true,
            max_shift_ticks: None,
            min_bpm_milli: 60_000,
            max_bpm_milli: 180_000,
        }
    }

    pub fn validate(&self) -> Result<(), CaptureError> {
        if self.strength_permille > 1_000 {
            return Err(CaptureError::InvalidAlignmentParam {
                detail: "量化吸附强度不得超过 1000 千分比".to_string(),
            });
        }
        if self.swing_permille > 750 {
            return Err(CaptureError::InvalidAlignmentParam {
                detail: "摇摆偏移不得超过 750 千分比".to_string(),
            });
        }
        if self.min_bpm_milli < MIN_BPM_MILLI
            || self.max_bpm_milli > MAX_BPM_MILLI
            || self.min_bpm_milli >= self.max_bpm_milli
        {
            return Err(CaptureError::InvalidAlignmentParam {
                detail: "自由速度估算区间无效，必须满足 20000 <= 最小 BPM < 最大 BPM <= 400000"
                    .to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EstimatedTempo {
    pub bpm_milli: u32,
    pub confidence_permille: u16,
    pub sample_interval_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentResult {
    pub aligned_take: RecoveredTake,
    pub anchor_shift_ticks: i64,
    pub estimated_tempo: Option<EstimatedTempo>,
    pub pre_rms_error_ticks: u64,
    pub post_rms_error_ticks: u64,
    pub max_abs_shift_ticks: u64,
    pub aligned_bar_beat_tick: BarBeatTick,
}

pub fn estimate_tempo_from_notes(
    notes: &[RecoveredNote],
    min_bpm_milli: u32,
    max_bpm_milli: u32,
) -> Result<Option<EstimatedTempo>, CaptureError> {
    if min_bpm_milli < MIN_BPM_MILLI
        || max_bpm_milli > MAX_BPM_MILLI
        || min_bpm_milli >= max_bpm_milli
    {
        return Err(CaptureError::InvalidAlignmentParam {
            detail: "速度估算 BPM 区间不合法".to_string(),
        });
    }
    let mut onsets: Vec<u64> = notes.iter().map(|n| n.start_ms).collect();
    onsets.sort_unstable();
    onsets.dedup();
    if onsets.len() < 3 {
        return Ok(None);
    }

    let mut histogram: BTreeMap<u32, u32> = BTreeMap::new();
    let mut total_votes = 0u32;
    for idx in 1..onsets.len() {
        let ioi_ms = onsets[idx].saturating_sub(onsets[idx - 1]);
        if ioi_ms < 80 || ioi_ms > 4_000 {
            continue;
        }
        let mut bpm_milli = (60_000_000u64 / ioi_ms) as u32;
        while bpm_milli < min_bpm_milli {
            bpm_milli = bpm_milli.saturating_mul(2);
        }
        while bpm_milli > max_bpm_milli {
            bpm_milli /= 2;
        }
        if bpm_milli >= min_bpm_milli && bpm_milli <= max_bpm_milli {
            let bucket = ((bpm_milli + 500) / 1_000) * 1_000;
            *histogram.entry(bucket).or_insert(0) += 1;
            total_votes += 1;
        }
    }
    if total_votes == 0 {
        return Ok(None);
    }
    let (best_bpm, best_votes) = histogram
        .into_iter()
        .max_by_key(|&(bpm, count)| (count, std::cmp::Reverse(bpm)))
        .unwrap_or((120_000, 0));
    let confidence = ((u64::from(best_votes) * 1_000) / u64::from(total_votes)) as u16;
    Ok(Some(EstimatedTempo {
        bpm_milli: best_bpm,
        confidence_permille: confidence.min(1_000),
        sample_interval_count: total_votes as usize,
    }))
}

pub fn align_take_to_beat(
    take: &RecoveredTake,
    tempo_map: &TempoMap,
    cfg: &BeatAlignmentConfig,
) -> Result<AlignmentResult, CaptureError> {
    cfg.validate()?;
    tempo_map.validate()?;
    if take.notes.is_empty() {
        return Err(CaptureError::EmptyBuffer);
    }

    let estimated_tempo = if cfg.mode == BeatAlignmentMode::EstimateFreeTempoAndAlign {
        estimate_tempo_from_notes(&take.notes, cfg.min_bpm_milli, cfg.max_bpm_milli)?
    } else {
        None
    };

    let active_seg = tempo_map.segment_at_tick(take.origin_tick);
    let beat_ticks = active_seg.time_signature.ticks_per_beat(tempo_map.ppq)?;
    let first_start = take.notes[0].start_tick;
    let anchor_shift_ticks: i64 = match cfg.mode {
        BeatAlignmentMode::LockToTransportTimeline => 0,
        BeatAlignmentMode::AlignFirstNoteToDownbeat
        | BeatAlignmentMode::EstimateFreeTempoAndAlign => -(first_start as i64),
        BeatAlignmentMode::AlignFirstNoteToNearestBeat => {
            let abs_tick = take.origin_tick.saturating_add(first_start);
            let rem = abs_tick % beat_ticks;
            let nearest = if rem * 2 >= beat_ticks {
                abs_tick.saturating_add(beat_ticks - rem)
            } else {
                abs_tick.saturating_sub(rem)
            };
            nearest as i64 - abs_tick as i64
        }
        BeatAlignmentMode::AlignPeakAccentToDownbeat => {
            let peak = take
                .notes
                .iter()
                .max_by_key(|n| (n.velocity, std::cmp::Reverse(n.start_tick)))
                .map(|n| n.start_tick)
                .unwrap_or(0);
            -(peak as i64)
        }
    };

    let mut aligned_notes = take.notes.clone();
    let mut pre_sq_sum: u128 = 0;
    let mut post_sq_sum: u128 = 0;
    let mut max_abs_shift: u64 = 0;

    let eff_bpm = estimated_tempo
        .map(|t| t.bpm_milli)
        .unwrap_or(active_seg.bpm_milli);

    for note in &mut aligned_notes {
        let base_tick = if anchor_shift_ticks >= 0 {
            note.start_tick.saturating_add(anchor_shift_ticks as u64)
        } else {
            note.start_tick.saturating_sub((-anchor_shift_ticks) as u64)
        };
        let mut final_tick = base_tick;
        if let Some(grid) = cfg.grid {
            let step = grid.step_ticks(tempo_map.ppq)?;
            let idx = (base_tick + step / 2) / step;
            let mut target = idx.saturating_mul(step);
            if cfg.swing_permille > 0 && idx % 2 == 1 {
                let swing_offset = (step * u64::from(cfg.swing_permille)) / 1_000;
                target = target.saturating_add(swing_offset);
            }
            let pre_err = base_tick.abs_diff(target);
            pre_sq_sum = pre_sq_sum.saturating_add(u128::from(pre_err) * u128::from(pre_err));
            let delta = target as i128 - base_tick as i128;
            let mut scaled_shift = (delta * i128::from(cfg.strength_permille)) / 1_000;
            if let Some(max_shift) = cfg.max_shift_ticks {
                let cap = i128::from(max_shift);
                if scaled_shift > cap {
                    scaled_shift = cap;
                } else if scaled_shift < -cap {
                    scaled_shift = -cap;
                }
            }
            let shifted = (base_tick as i128 + scaled_shift).max(0) as u64;
            final_tick = shifted;
            let post_err = final_tick.abs_diff(target);
            post_sq_sum = post_sq_sum.saturating_add(u128::from(post_err) * u128::from(post_err));
            let shift_abs = base_tick.abs_diff(final_tick);
            if shift_abs > max_abs_shift {
                max_abs_shift = shift_abs;
            }
        }
        if !cfg.preserve_duration
            && let Some(grid) = cfg.grid
        {
            let step = grid.step_ticks(tempo_map.ppq)?;
            note.duration_tick = note.duration_tick.max(step / 2);
        }
        note.start_tick = final_tick;
        note.start_ms = ticks_to_ms_raw(final_tick, tempo_map.ppq, eff_bpm)?;
        note.duration_ms = ticks_to_ms_raw(note.duration_tick, tempo_map.ppq, eff_bpm)?.max(1);
    }

    aligned_notes.sort_by_key(|n| (n.start_tick, n.channel, n.pitch, n.id));
    let count = aligned_notes.len() as u128;
    let pre_rms_error_ticks = if count > 0 {
        isqrt_u128(pre_sq_sum / count) as u64
    } else {
        0
    };
    let post_rms_error_ticks = if count > 0 {
        isqrt_u128(post_sq_sum / count) as u64
    } else {
        0
    };
    let duration_ms = aligned_notes
        .iter()
        .map(|n| n.start_ms.saturating_add(n.duration_ms))
        .max()
        .unwrap_or(0);
    let duration_tick = aligned_notes
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_tick))
        .max()
        .unwrap_or(0);
    let aligned_origin_tick = if anchor_shift_ticks >= 0 {
        take.origin_tick.saturating_add(anchor_shift_ticks as u64)
    } else {
        take.origin_tick
            .saturating_sub((-anchor_shift_ticks) as u64)
    };
    let aligned_bbt = tempo_map.tick_to_bbt(aligned_origin_tick)?;
    let fingerprint = fingerprint_take(
        take.origin_ms,
        aligned_origin_tick,
        &aligned_notes,
        &take.automation,
    );
    let aligned_take = RecoveredTake {
        origin_ms: take.origin_ms,
        origin_tick: aligned_origin_tick,
        duration_ms,
        duration_tick,
        ppq: take.ppq,
        notes: aligned_notes,
        automation: take.automation.clone(),
        dangling_closed_count: take.dangling_closed_count,
        sustain_extended_count: take.sustain_extended_count,
        fingerprint,
    };

    Ok(AlignmentResult {
        aligned_take,
        anchor_shift_ticks,
        estimated_tempo,
        pre_rms_error_ticks,
        post_rms_error_ticks,
        max_abs_shift_ticks: max_abs_shift,
        aligned_bar_beat_tick: aligned_bbt,
    })
}

pub fn encode_spec_text(
    config: &CaptureConfig,
    tempo_map: &TempoMap,
    events: &VecDeque<CapturedMidiEvent>,
) -> String {
    let mut body = Vec::new();
    body.push(CODEC_HEADER.to_string());
    body.push(format!(
        "CFG {} {} {} {} {} {} {} {} {} {} {}",
        config.capacity,
        config.max_duration_ms,
        config.max_note_count,
        config.ppq,
        config.sample_rate,
        config.overflow_policy.as_token(),
        u8::from(config.normalize_zero_vel_note_on),
        u8::from(config.capture_control_changes),
        u8::from(config.capture_sustain_pedal),
        config.silence_gap_ms,
        config.max_dangling_hold_ms
    ));
    for seg in &tempo_map.segments {
        body.push(format!(
            "TEMPO {} {} {} {}/{}",
            seg.start_tick,
            seg.start_ms,
            seg.bpm_milli,
            seg.time_signature.numerator,
            seg.time_signature.denominator
        ));
    }
    for ev in events {
        let kind_str = encode_event_kind(ev.kind);
        body.push(format!(
            "EV {} {} {} {} {} {} {} {}",
            ev.sequence_id,
            ev.timestamp_ms,
            ev.sample_frame,
            ev.tick,
            ev.port_id,
            ev.channel,
            ev.transport_state.as_token(),
            kind_str
        ));
    }
    let joined = body.join("\n");
    let checksum = fnv1a_bytes(FNV1A_OFFSET_BASIS, joined.as_bytes());
    format!("{}\nCHECKSUM {:016x}", joined, checksum)
}

pub fn decode_spec_text(
    text: &str,
) -> Result<(CaptureConfig, TempoMap, Vec<CapturedMidiEvent>), CaptureError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 3 {
        return Err(CaptureError::CodecError {
            line: 1,
            detail: "文本内容过短，缺少必要的头信息或校验和".to_string(),
        });
    }
    if lines[0] != CODEC_HEADER {
        return Err(CaptureError::CodecError {
            line: 1,
            detail: format!("格式头不匹配，期望 {}", CODEC_HEADER),
        });
    }
    let checksum_line = lines[lines.len() - 1];
    let expected_hex =
        checksum_line
            .strip_prefix("CHECKSUM ")
            .ok_or_else(|| CaptureError::CodecError {
                line: lines.len(),
                detail: "末行缺少 CHECKSUM 校验字段".to_string(),
            })?;
    let expected_checksum =
        u64::from_str_radix(expected_hex, 16).map_err(|_| CaptureError::CodecError {
            line: lines.len(),
            detail: "CHECKSUM 十六进制格式无效".to_string(),
        })?;
    let payload_lines = &lines[..lines.len() - 1];
    let payload_joined = payload_lines.join("\n");
    let actual_checksum = fnv1a_bytes(FNV1A_OFFSET_BASIS, payload_joined.as_bytes());
    if actual_checksum != expected_checksum {
        return Err(CaptureError::ChecksumMismatch {
            expected: expected_checksum,
            actual: actual_checksum,
        });
    }

    let mut config: Option<CaptureConfig> = None;
    let mut segments: Vec<TempoSegment> = Vec::new();
    let mut events: Vec<CapturedMidiEvent> = Vec::new();

    for (idx, line) in payload_lines.iter().enumerate().skip(1) {
        let line_no = idx + 1;
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.first().copied() {
            Some("CFG") => {
                if parts.len() != 12 {
                    return Err(CaptureError::CodecError {
                        line: line_no,
                        detail: "CFG 行字段数量错误".to_string(),
                    });
                }
                let mut cfg = CaptureConfig::default_studio();
                cfg.capacity = parse_field(parts[1], line_no, "capacity")?;
                cfg.max_duration_ms = parse_field(parts[2], line_no, "max_duration_ms")?;
                cfg.max_note_count = parse_field(parts[3], line_no, "max_note_count")?;
                cfg.ppq = parse_field(parts[4], line_no, "ppq")?;
                cfg.sample_rate = parse_field(parts[5], line_no, "sample_rate")?;
                cfg.overflow_policy = OverflowPolicy::from_token(parts[6]).ok_or_else(|| {
                    CaptureError::CodecError {
                        line: line_no,
                        detail: "未知的溢出策略标识".to_string(),
                    }
                })?;
                cfg.normalize_zero_vel_note_on =
                    parse_field::<u8>(parts[7], line_no, "norm_vel0")? != 0;
                cfg.capture_control_changes = parse_field::<u8>(parts[8], line_no, "cap_cc")? != 0;
                cfg.capture_sustain_pedal = parse_field::<u8>(parts[9], line_no, "cap_sus")? != 0;
                cfg.silence_gap_ms = parse_field(parts[10], line_no, "silence_gap_ms")?;
                cfg.max_dangling_hold_ms = parse_field(parts[11], line_no, "max_dangling_hold_ms")?;
                cfg.validate()?;
                config = Some(cfg);
            }
            Some("TEMPO") => {
                if parts.len() != 5 {
                    return Err(CaptureError::CodecError {
                        line: line_no,
                        detail: "TEMPO 行字段数量错误".to_string(),
                    });
                }
                let sig_parts: Vec<&str> = parts[4].split('/').collect();
                if sig_parts.len() != 2 {
                    return Err(CaptureError::CodecError {
                        line: line_no,
                        detail: "拍号字段格式必须为 分子/分母".to_string(),
                    });
                }
                let seg = TempoSegment {
                    start_tick: parse_field(parts[1], line_no, "start_tick")?,
                    start_ms: parse_field(parts[2], line_no, "start_ms")?,
                    bpm_milli: parse_field(parts[3], line_no, "bpm_milli")?,
                    time_signature: TimeSignature {
                        numerator: parse_field(sig_parts[0], line_no, "numerator")?,
                        denominator: parse_field(sig_parts[1], line_no, "denominator")?,
                    },
                };
                seg.validate()?;
                segments.push(seg);
            }
            Some("EV") => {
                if parts.len() < 9 {
                    return Err(CaptureError::CodecError {
                        line: line_no,
                        detail: "EV 行字段数量不足".to_string(),
                    });
                }
                let kind = decode_event_kind(&parts[8..], line_no)?;
                kind.validate()?;
                let transport_state =
                    CaptureTransportState::from_token(parts[7]).ok_or_else(|| {
                        CaptureError::CodecError {
                            line: line_no,
                            detail: "未知的走带状态标识".to_string(),
                        }
                    })?;
                let channel = parse_field::<u8>(parts[6], line_no, "channel")?;
                if channel > MAX_MIDI_CHANNEL {
                    return Err(CaptureError::InvalidChannel { channel });
                }
                events.push(CapturedMidiEvent {
                    sequence_id: parse_field(parts[1], line_no, "sequence_id")?,
                    timestamp_ms: parse_field(parts[2], line_no, "timestamp_ms")?,
                    sample_frame: parse_field(parts[3], line_no, "sample_frame")?,
                    tick: parse_field(parts[4], line_no, "tick")?,
                    port_id: parse_field(parts[5], line_no, "port_id")?,
                    channel,
                    transport_state,
                    kind,
                });
            }
            _ => {
                return Err(CaptureError::CodecError {
                    line: line_no,
                    detail: "遇到未知记录标签".to_string(),
                });
            }
        }
    }

    let cfg = config.ok_or_else(|| CaptureError::CodecError {
        line: 2,
        detail: "缺少 CFG 配置记录".to_string(),
    })?;
    let tempo_map = TempoMap::from_segments(cfg.ppq, cfg.sample_rate, segments)?;
    Ok((cfg, tempo_map, events))
}

fn parse_field<T: std::str::FromStr>(
    raw: &str,
    line: usize,
    name: &str,
) -> Result<T, CaptureError> {
    raw.parse::<T>().map_err(|_| CaptureError::CodecError {
        line,
        detail: format!("字段 {} 数值解析失败：{}", name, raw),
    })
}

fn encode_event_kind(kind: RawMidiEventKind) -> String {
    match kind {
        RawMidiEventKind::NoteOn { note, velocity } => format!("ON {} {}", note, velocity),
        RawMidiEventKind::NoteOff { note, velocity } => format!("OFF {} {}", note, velocity),
        RawMidiEventKind::ControlChange { controller, value } => {
            format!("CC {} {}", controller, value)
        }
        RawMidiEventKind::PitchBend { value } => format!("PB {}", value),
        RawMidiEventKind::ChannelPressure { value } => format!("CP {}", value),
        RawMidiEventKind::PolyAftertouch { note, value } => format!("PA {} {}", note, value),
        RawMidiEventKind::ProgramChange { program } => format!("PC {}", program),
        RawMidiEventKind::ClockPulse => "CLK".to_string(),
        RawMidiEventKind::AllNotesOff => "ANO".to_string(),
        RawMidiEventKind::AllSoundOff => "ASO".to_string(),
        RawMidiEventKind::ResetAllControllers => "RAC".to_string(),
    }
}

fn decode_event_kind(parts: &[&str], line: usize) -> Result<RawMidiEventKind, CaptureError> {
    match parts[0] {
        "ON" if parts.len() == 3 => Ok(RawMidiEventKind::NoteOn {
            note: parse_field(parts[1], line, "note")?,
            velocity: parse_field(parts[2], line, "velocity")?,
        }),
        "OFF" if parts.len() == 3 => Ok(RawMidiEventKind::NoteOff {
            note: parse_field(parts[1], line, "note")?,
            velocity: parse_field(parts[2], line, "velocity")?,
        }),
        "CC" if parts.len() == 3 => Ok(RawMidiEventKind::ControlChange {
            controller: parse_field(parts[1], line, "controller")?,
            value: parse_field(parts[2], line, "value")?,
        }),
        "PB" if parts.len() == 2 => Ok(RawMidiEventKind::PitchBend {
            value: parse_field(parts[1], line, "pitch_bend")?,
        }),
        "CP" if parts.len() == 2 => Ok(RawMidiEventKind::ChannelPressure {
            value: parse_field(parts[1], line, "channel_pressure")?,
        }),
        "PA" if parts.len() == 3 => Ok(RawMidiEventKind::PolyAftertouch {
            note: parse_field(parts[1], line, "note")?,
            value: parse_field(parts[2], line, "value")?,
        }),
        "PC" if parts.len() == 2 => Ok(RawMidiEventKind::ProgramChange {
            program: parse_field(parts[1], line, "program")?,
        }),
        "CLK" if parts.len() == 1 => Ok(RawMidiEventKind::ClockPulse),
        "ANO" if parts.len() == 1 => Ok(RawMidiEventKind::AllNotesOff),
        "ASO" if parts.len() == 1 => Ok(RawMidiEventKind::AllSoundOff),
        "RAC" if parts.len() == 1 => Ok(RawMidiEventKind::ResetAllControllers),
        _ => Err(CaptureError::CodecError {
            line,
            detail: "无法解析的 MIDI 事件类型或参数个数".to_string(),
        }),
    }
}

fn apply_latency_compensation(timestamp_ms: u64, comp_ms: i32) -> u64 {
    if comp_ms >= 0 {
        timestamp_ms.saturating_add(comp_ms as u64)
    } else {
        timestamp_ms.saturating_sub(i64::from(comp_ms).unsigned_abs())
    }
}

fn isqrt_u128(value: u128) -> u128 {
    if value < 2 {
        return value;
    }
    let mut x = value;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = fnv1a_u8(hash, b);
    }
    hash
}

fn fnv1a_event_kind(mut hash: u64, kind: RawMidiEventKind) -> u64 {
    match kind {
        RawMidiEventKind::NoteOn { note, velocity } => {
            hash = fnv1a_u8(hash, 1);
            hash = fnv1a_u8(hash, note);
            fnv1a_u8(hash, velocity)
        }
        RawMidiEventKind::NoteOff { note, velocity } => {
            hash = fnv1a_u8(hash, 2);
            hash = fnv1a_u8(hash, note);
            fnv1a_u8(hash, velocity)
        }
        RawMidiEventKind::ControlChange { controller, value } => {
            hash = fnv1a_u8(hash, 3);
            hash = fnv1a_u8(hash, controller);
            fnv1a_u8(hash, value)
        }
        RawMidiEventKind::PitchBend { value } => {
            hash = fnv1a_u8(hash, 4);
            for b in value.to_le_bytes() {
                hash = fnv1a_u8(hash, b);
            }
            hash
        }
        RawMidiEventKind::ChannelPressure { value } => {
            hash = fnv1a_u8(hash, 5);
            fnv1a_u8(hash, value)
        }
        RawMidiEventKind::PolyAftertouch { note, value } => {
            hash = fnv1a_u8(hash, 6);
            hash = fnv1a_u8(hash, note);
            fnv1a_u8(hash, value)
        }
        RawMidiEventKind::ProgramChange { program } => {
            hash = fnv1a_u8(hash, 7);
            fnv1a_u8(hash, program)
        }
        RawMidiEventKind::ClockPulse => fnv1a_u8(hash, 8),
        RawMidiEventKind::AllNotesOff => fnv1a_u8(hash, 9),
        RawMidiEventKind::AllSoundOff => fnv1a_u8(hash, 10),
        RawMidiEventKind::ResetAllControllers => fnv1a_u8(hash, 11),
    }
}

fn fingerprint_take(
    origin_ms: u64,
    origin_tick: u64,
    notes: &[RecoveredNote],
    automation: &[RecoveredAutomationEvent],
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_u64(hash, origin_ms);
    hash = fnv1a_u64(hash, origin_tick);
    hash = fnv1a_u64(hash, notes.len() as u64);
    for n in notes {
        hash = fnv1a_u8(hash, n.port_id);
        hash = fnv1a_u8(hash, n.channel);
        hash = fnv1a_u8(hash, n.pitch);
        hash = fnv1a_u8(hash, n.velocity);
        hash = fnv1a_u64(hash, n.start_tick);
        hash = fnv1a_u64(hash, n.duration_tick);
    }
    hash = fnv1a_u64(hash, automation.len() as u64);
    for a in automation {
        hash = fnv1a_u64(hash, a.offset_tick);
        hash = fnv1a_event_kind(hash, a.kind);
    }
    hash
}

#[cfg(test)]
mod tests;
