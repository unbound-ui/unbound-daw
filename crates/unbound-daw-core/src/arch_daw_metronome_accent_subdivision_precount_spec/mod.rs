use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MIN_GAIN_DB_MILLI: i32 = -60_000;
const MAX_GAIN_DB_MILLI: i32 = 6_000;
const MIN_PITCH_HZ: u32 = 200;
const MAX_PITCH_HZ: u32 = 8_000;
const MIN_CLICK_DURATION_MS: u16 = 2;
const MAX_CLICK_DURATION_MS: u16 = 120;
const MIN_PITCH_SHIFT_CENTS: i16 = -1_200;
const MAX_PITCH_SHIFT_CENTS: i16 = 1_200;
const MAX_PRECOUNT_BARS: u8 = 8;
const MAX_PRECOUNT_BEATS: u8 = 32;
const MAX_MIDI_VALUE: u8 = 127;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AccentLevel {
    Silent,
    Subdivision,
    Normal,
    SecondaryAccent,
    PrimaryAccent,
}

impl AccentLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Silent => "静音",
            Self::Subdivision => "细分弱拍",
            Self::Normal => "常规拍",
            Self::SecondaryAccent => "次重音",
            Self::PrimaryAccent => "主重音",
        }
    }

    pub fn is_audible(self) -> bool {
        !matches!(self, Self::Silent)
    }

    pub fn all_audible() -> [Self; 4] {
        [
            Self::Subdivision,
            Self::Normal,
            Self::SecondaryAccent,
            Self::PrimaryAccent,
        ]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SubdivisionMode {
    None,
    Duplet,
    Triplet,
    Quadruplet,
    Quintuplet,
    Sextuplet,
    CompoundPulse,
}

impl SubdivisionMode {
    pub fn pulses_per_beat(self) -> u8 {
        match self {
            Self::None => 1,
            Self::Duplet => 2,
            Self::Triplet | Self::CompoundPulse => 3,
            Self::Quadruplet => 4,
            Self::Quintuplet => 5,
            Self::Sextuplet => 6,
        }
    }

    pub fn supports_swing(self) -> bool {
        matches!(self, Self::Duplet | Self::Quadruplet | Self::Sextuplet)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MetronomeRunMode {
    Off,
    PlayAndRecord,
    RecordOnly,
    PrecountOnly,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PrecountUnit {
    Bars(u8),
    Beats(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PrecountPhase {
    Idle,
    WaitingForTrigger,
    CountingIn,
    RecordingActive,
    PlaybackActive,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ClickRole {
    Precount,
    Transport,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MetronomeSpecError {
    InvalidPpq { ppq: u32 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidBpmMilli { bpm_milli: u32 },
    InvalidGroupingSum { required: u8, actual: u16 },
    EmptyGroupingUnit,
    InvalidAccentPatternLength { required: u8, actual: usize },
    InvalidSwingRatio { ratio_permille: u16 },
    SwingUnsupportedForSubdivision { mode: SubdivisionMode },
    InvalidPrecountCount { count: u8 },
    InvalidGainDbMilli { gain_db_milli: i32 },
    InvalidPitchHz { pitch_hz: u32 },
    InvalidClickDurationMs { duration_ms: u16 },
    InvalidMidiValue { value: u8 },
    InvalidPitchShiftCents { cents: i16 },
    EmptyOutputBusId,
    MissingVoiceProfile { level: AccentLevel },
    EmptyTempoTimeline,
    InvalidWindowRange { start_tick: i64, end_tick: i64 },
    TickDivisionNotExact { ppq: u32, denominator: u8 },
    ArithmeticOverflow,
    ScheduleInvariantViolation { detail: String },
}

impl fmt::Display for MetronomeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(
                f,
                "每四分音符刻度数无效：{ppq}（允许范围 {MIN_PPQ} 至 {MAX_PPQ}）"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz（允许范围 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz）"
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}（分子需为 1 至 32，分母需为 1/2/4/8/16/32）"
            ),
            Self::InvalidBpmMilli { bpm_milli } => write!(
                f,
                "速度值无效：{bpm_milli} 毫拍每分（允许范围 {MIN_BPM_MILLI} 至 {MAX_BPM_MILLI}）"
            ),
            Self::InvalidGroupingSum { required, actual } => write!(
                f,
                "重音分组拍数之和不匹配：期望 {required} 拍，实际 {actual} 拍"
            ),
            Self::EmptyGroupingUnit => write!(f, "重音分组中存在拍数为 0 的无效分段"),
            Self::InvalidAccentPatternLength { required, actual } => write!(
                f,
                "自定义重音序列长度与拍号分子不一致：期望 {required}，实际 {actual}"
            ),
            Self::InvalidSwingRatio { ratio_permille } => write!(
                f,
                "摇摆比例无效：{ratio_permille}‰（允许范围 {MIN_SWING_PERMILLE}‰ 至 {MAX_SWING_PERMILLE}‰）"
            ),
            Self::SwingUnsupportedForSubdivision { mode } => {
                write!(f, "当前细分模式 {:?} 不支持非均分摇摆偏移", mode)
            }
            Self::InvalidPrecountCount { count } => write!(
                f,
                "预备拍计数配置无效：{count}（小节数需为 1 至 {MAX_PRECOUNT_BARS}，拍数需为 1 至 {MAX_PRECOUNT_BEATS}）"
            ),
            Self::InvalidGainDbMilli { gain_db_milli } => write!(
                f,
                "增益值无效：{gain_db_milli} 毫分贝（允许范围 {MIN_GAIN_DB_MILLI} 至 {MAX_GAIN_DB_MILLI}）"
            ),
            Self::InvalidPitchHz { pitch_hz } => write!(
                f,
                "点击音高频率无效：{pitch_hz} Hz（允许范围 {MIN_PITCH_HZ} 至 {MAX_PITCH_HZ} Hz）"
            ),
            Self::InvalidClickDurationMs { duration_ms } => write!(
                f,
                "点击音持续时长无效：{duration_ms} 毫秒（允许范围 {MIN_CLICK_DURATION_MS} 至 {MAX_CLICK_DURATION_MS} 毫秒）"
            ),
            Self::InvalidMidiValue { value } => write!(
                f,
                "MIDI 音符或力度值越界：{value}（允许范围 0 至 {MAX_MIDI_VALUE}）"
            ),
            Self::InvalidPitchShiftCents { cents } => write!(
                f,
                "预备拍音高偏移无效：{cents} 音分（允许范围 {MIN_PITCH_SHIFT_CENTS} 至 {MAX_PITCH_SHIFT_CENTS} 音分）"
            ),
            Self::EmptyOutputBusId => write!(f, "节拍器输出总线标识不能为空"),
            Self::MissingVoiceProfile { level } => {
                write!(f, "缺少重音等级「{}」对应的音色配置", level.label_zh())
            }
            Self::EmptyTempoTimeline => write!(f, "速度与拍号时间轴不能为空"),
            Self::InvalidWindowRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "调度时间窗口无效：起始刻度 {start_tick} 必须小于结束刻度 {end_tick}"
            ),
            Self::TickDivisionNotExact { ppq, denominator } => write!(
                f,
                "每四分音符刻度数 {ppq} 无法被拍号分母 {denominator} 整除换算为整数拍长"
            ),
            Self::ArithmeticOverflow => write!(f, "节拍器时间刻度或采样帧换算发生算术溢出"),
            Self::ScheduleInvariantViolation { detail } => {
                write!(f, "节拍器调度不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for MetronomeSpecError {}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MetronomeTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MetronomeTimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, MetronomeSpecError> {
        let valid_denominator = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denominator {
            return Err(MetronomeSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn is_compound(self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn ticks_per_beat(self, ppq: u32) -> Result<u64, MetronomeSpecError> {
        validate_ppq(ppq)?;
        let whole_note_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
        let denom = u64::from(self.denominator);
        if whole_note_ticks % denom != 0 {
            return Err(MetronomeSpecError::TickDivisionNotExact {
                ppq,
                denominator: self.denominator,
            });
        }
        Ok(whole_note_ticks / denom)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, MetronomeSpecError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or(MetronomeSpecError::ArithmeticOverflow)
    }

    pub fn default_grouping(self) -> Vec<u8> {
        if self.is_compound() {
            let groups = usize::from(self.numerator / 3);
            return vec![3; groups];
        }
        match self.numerator {
            5 => vec![3, 2],
            7 => vec![3, 2, 2],
            10 => vec![3, 3, 2, 2],
            11 => vec![3, 3, 3, 2],
            n => vec![n],
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AccentPattern {
    pub time_signature: MetronomeTimeSignature,
    pub grouping: Vec<u8>,
    pub beat_levels: Vec<AccentLevel>,
}

impl AccentPattern {
    pub fn from_time_signature(
        time_signature: MetronomeTimeSignature,
    ) -> Result<Self, MetronomeSpecError> {
        let grouping = time_signature.default_grouping();
        Self::from_grouping(time_signature, grouping)
    }

    pub fn from_grouping(
        time_signature: MetronomeTimeSignature,
        grouping: Vec<u8>,
    ) -> Result<Self, MetronomeSpecError> {
        if grouping.is_empty() {
            return Err(MetronomeSpecError::EmptyGroupingUnit);
        }
        let mut sum: u16 = 0;
        for &unit in &grouping {
            if unit == 0 {
                return Err(MetronomeSpecError::EmptyGroupingUnit);
            }
            sum = sum.saturating_add(u16::from(unit));
        }
        if sum != u16::from(time_signature.numerator) {
            return Err(MetronomeSpecError::InvalidGroupingSum {
                required: time_signature.numerator,
                actual: sum,
            });
        }
        let mut beat_levels = Vec::with_capacity(usize::from(time_signature.numerator));
        for (group_idx, &group_len) in grouping.iter().enumerate() {
            for pos_in_group in 0..group_len {
                let level = if group_idx == 0 && pos_in_group == 0 {
                    AccentLevel::PrimaryAccent
                } else if pos_in_group == 0 {
                    AccentLevel::SecondaryAccent
                } else {
                    AccentLevel::Normal
                };
                beat_levels.push(level);
            }
        }
        Ok(Self {
            time_signature,
            grouping,
            beat_levels,
        })
    }

    pub fn custom(
        time_signature: MetronomeTimeSignature,
        beat_levels: Vec<AccentLevel>,
    ) -> Result<Self, MetronomeSpecError> {
        if beat_levels.len() != usize::from(time_signature.numerator) {
            return Err(MetronomeSpecError::InvalidAccentPatternLength {
                required: time_signature.numerator,
                actual: beat_levels.len(),
            });
        }
        let grouping = time_signature.default_grouping();
        Ok(Self {
            time_signature,
            grouping,
            beat_levels,
        })
    }

    pub fn level_for_beat(&self, beat_index_0based: u8) -> AccentLevel {
        match self.beat_levels.get(usize::from(beat_index_0based)) {
            Some(&level) => level,
            None => AccentLevel::Normal,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AccentVoiceProfile {
    pub gain_db_milli: i32,
    pub pitch_hz: u32,
    pub click_duration_ms: u16,
    pub midi_note: u8,
    pub midi_velocity: u8,
}

impl AccentVoiceProfile {
    pub fn new(
        gain_db_milli: i32,
        pitch_hz: u32,
        click_duration_ms: u16,
        midi_note: u8,
        midi_velocity: u8,
    ) -> Result<Self, MetronomeSpecError> {
        validate_gain(gain_db_milli)?;
        if !(MIN_PITCH_HZ..=MAX_PITCH_HZ).contains(&pitch_hz) {
            return Err(MetronomeSpecError::InvalidPitchHz { pitch_hz });
        }
        if !(MIN_CLICK_DURATION_MS..=MAX_CLICK_DURATION_MS).contains(&click_duration_ms) {
            return Err(MetronomeSpecError::InvalidClickDurationMs {
                duration_ms: click_duration_ms,
            });
        }
        if midi_note > MAX_MIDI_VALUE {
            return Err(MetronomeSpecError::InvalidMidiValue { value: midi_note });
        }
        if midi_velocity > MAX_MIDI_VALUE {
            return Err(MetronomeSpecError::InvalidMidiValue {
                value: midi_velocity,
            });
        }
        Ok(Self {
            gain_db_milli,
            pitch_hz,
            click_duration_ms,
            midi_note,
            midi_velocity,
        })
    }

    pub fn default_voice_bank() -> BTreeMap<AccentLevel, Self> {
        let mut bank = BTreeMap::new();
        bank.insert(
            AccentLevel::PrimaryAccent,
            Self {
                gain_db_milli: 0,
                pitch_hz: 1_760,
                click_duration_ms: 18,
                midi_note: 76,
                midi_velocity: 118,
            },
        );
        bank.insert(
            AccentLevel::SecondaryAccent,
            Self {
                gain_db_milli: -2_500,
                pitch_hz: 1_320,
                click_duration_ms: 15,
                midi_note: 76,
                midi_velocity: 96,
            },
        );
        bank.insert(
            AccentLevel::Normal,
            Self {
                gain_db_milli: -4_500,
                pitch_hz: 1_000,
                click_duration_ms: 12,
                midi_note: 77,
                midi_velocity: 84,
            },
        );
        bank.insert(
            AccentLevel::Subdivision,
            Self {
                gain_db_milli: -9_000,
                pitch_hz: 780,
                click_duration_ms: 8,
                midi_note: 37,
                midi_velocity: 56,
            },
        );
        bank
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SwingSpec {
    pub ratio_permille: u16,
}

impl SwingSpec {
    pub fn straight() -> Self {
        Self {
            ratio_permille: MIN_SWING_PERMILLE,
        }
    }

    pub fn new(ratio_permille: u16) -> Result<Self, MetronomeSpecError> {
        if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&ratio_permille) {
            return Err(MetronomeSpecError::InvalidSwingRatio { ratio_permille });
        }
        Ok(Self { ratio_permille })
    }

    pub fn is_straight(self) -> bool {
        self.ratio_permille == MIN_SWING_PERMILLE
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SubdivisionPolicy {
    pub mode: SubdivisionMode,
    pub swing: SwingSpec,
    pub audible_during_precount: bool,
    pub audible_during_playback: bool,
    pub audible_during_recording: bool,
    pub subdivision_gain_offset_db_milli: i32,
}

impl SubdivisionPolicy {
    pub fn validate(&self) -> Result<(), MetronomeSpecError> {
        if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&self.swing.ratio_permille) {
            return Err(MetronomeSpecError::InvalidSwingRatio {
                ratio_permille: self.swing.ratio_permille,
            });
        }
        if !self.swing.is_straight() && !self.mode.supports_swing() {
            return Err(MetronomeSpecError::SwingUnsupportedForSubdivision { mode: self.mode });
        }
        validate_gain(self.subdivision_gain_offset_db_milli)?;
        Ok(())
    }

    pub fn compute_beat_subdivision_offsets(
        &self,
        ticks_per_beat: u64,
    ) -> Result<Vec<u64>, MetronomeSpecError> {
        self.validate()?;
        let pulses = u64::from(self.mode.pulses_per_beat());
        if pulses <= 1 {
            return Ok(vec![0]);
        }
        let mut offsets = Vec::with_capacity(usize::from(self.mode.pulses_per_beat()));
        offsets.push(0);
        if self.swing.is_straight() {
            for idx in 1..pulses {
                let numer = ticks_per_beat
                    .checked_mul(idx)
                    .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                let offset = (numer + pulses / 2) / pulses;
                offsets.push(offset);
            }
            return Ok(offsets);
        }
        let pair_count = pulses / 2;
        for idx in 1..pulses {
            let pair_idx = idx / 2;
            let pair_start_numer = ticks_per_beat
                .checked_mul(pair_idx)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            let pair_end_numer = ticks_per_beat
                .checked_mul(pair_idx + 1)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            let pair_start = (pair_start_numer + pair_count / 2) / pair_count;
            let pair_end = (pair_end_numer + pair_count / 2) / pair_count;
            if idx % 2 == 0 {
                offsets.push(pair_start);
            } else {
                let pair_span = pair_end.saturating_sub(pair_start);
                let swing_delta = pair_span
                    .checked_mul(u64::from(self.swing.ratio_permille))
                    .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                let offset = pair_start + (swing_delta + 500) / 1_000;
                offsets.push(offset);
            }
        }
        Ok(offsets)
    }

    pub fn is_subdivision_audible(&self, role: ClickRole, is_recording: bool) -> bool {
        if self.mode == SubdivisionMode::None {
            return false;
        }
        match role {
            ClickRole::Precount => self.audible_during_precount,
            ClickRole::Transport => {
                if is_recording {
                    self.audible_during_recording
                } else {
                    self.audible_during_playback
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PrecountConfig {
    pub enabled: bool,
    pub unit: PrecountUnit,
    pub wait_for_midi_note: bool,
    pub auto_punch_in: bool,
    pub preroll_audio_monitoring: bool,
    pub distinct_precount_pitch_shift_cents: i16,
}

impl PrecountConfig {
    pub fn validate(&self) -> Result<(), MetronomeSpecError> {
        match self.unit {
            PrecountUnit::Bars(bars) => {
                if bars == 0 || bars > MAX_PRECOUNT_BARS {
                    return Err(MetronomeSpecError::InvalidPrecountCount { count: bars });
                }
            }
            PrecountUnit::Beats(beats) => {
                if beats == 0 || beats > MAX_PRECOUNT_BEATS {
                    return Err(MetronomeSpecError::InvalidPrecountCount { count: beats });
                }
            }
        }
        if !(MIN_PITCH_SHIFT_CENTS..=MAX_PITCH_SHIFT_CENTS)
            .contains(&self.distinct_precount_pitch_shift_cents)
        {
            return Err(MetronomeSpecError::InvalidPitchShiftCents {
                cents: self.distinct_precount_pitch_shift_cents,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TempoMeterSegment {
    pub start_tick: i64,
    pub bpm_milli: u32,
    pub accent_pattern: AccentPattern,
}

impl TempoMeterSegment {
    pub fn new(
        start_tick: i64,
        bpm_milli: u32,
        accent_pattern: AccentPattern,
    ) -> Result<Self, MetronomeSpecError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
            return Err(MetronomeSpecError::InvalidBpmMilli { bpm_milli });
        }
        Ok(Self {
            start_tick,
            bpm_milli,
            accent_pattern,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TempoMeterTimeline {
    segments: BTreeMap<i64, TempoMeterSegment>,
}

impl TempoMeterTimeline {
    pub fn from_segments(segments: Vec<TempoMeterSegment>) -> Result<Self, MetronomeSpecError> {
        if segments.is_empty() {
            return Err(MetronomeSpecError::EmptyTempoTimeline);
        }
        let mut map = BTreeMap::new();
        for seg in segments {
            if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&seg.bpm_milli) {
                return Err(MetronomeSpecError::InvalidBpmMilli {
                    bpm_milli: seg.bpm_milli,
                });
            }
            map.insert(seg.start_tick, seg);
        }
        Ok(Self { segments: map })
    }

    pub fn segment_at_tick(&self, tick: i64) -> Result<&TempoMeterSegment, MetronomeSpecError> {
        if let Some((_, seg)) = self.segments.range(..=tick).next_back() {
            return Ok(seg);
        }
        self.segments
            .values()
            .next()
            .ok_or(MetronomeSpecError::EmptyTempoTimeline)
    }

    pub fn next_change_after(&self, tick: i64) -> Option<i64> {
        self.segments
            .range((
                core::ops::Bound::Excluded(tick),
                core::ops::Bound::Unbounded,
            ))
            .next()
            .map(|(&k, _)| k)
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn tick_offset_to_samples(
        &self,
        origin_tick: i64,
        target_tick: i64,
        ppq: u32,
        sample_rate_hz: u32,
    ) -> Result<u64, MetronomeSpecError> {
        validate_ppq(ppq)?;
        validate_sample_rate(sample_rate_hz)?;
        if target_tick <= origin_tick {
            return Ok(0);
        }
        let mut cursor = origin_tick;
        let mut total_samples: u128 = 0;
        while cursor < target_tick {
            let seg = self.segment_at_tick(cursor)?;
            let next_boundary = match self.next_change_after(cursor) {
                Some(next_tick) if next_tick < target_tick => next_tick,
                _ => target_tick,
            };
            let span_ticks = next_boundary
                .checked_sub(cursor)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            let span_u128 =
                u128::try_from(span_ticks).map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let numer = span_u128
                .checked_mul(60_000)
                .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            let denom = u128::from(seg.bpm_milli)
                .checked_mul(u128::from(ppq))
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            if denom == 0 {
                return Err(MetronomeSpecError::ArithmeticOverflow);
            }
            let seg_samples = (numer + denom / 2) / denom;
            total_samples = total_samples
                .checked_add(seg_samples)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            cursor = next_boundary;
        }
        u64::try_from(total_samples).map_err(|_| MetronomeSpecError::ArithmeticOverflow)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrecountSpan {
    pub precount_start_tick: i64,
    pub record_start_tick: i64,
    pub total_precount_beats: u16,
    pub total_precount_ticks: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrecountCountdownView {
    pub phase: PrecountPhase,
    pub remaining_bars: u8,
    pub remaining_beats: u16,
    pub current_bar_index: i32,
    pub current_beat_number_1based: u8,
    pub progress_permille: u16,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MetronomeClickEvent {
    pub tick: i64,
    pub sample_frame: u64,
    pub bar_index: i32,
    pub beat_number_1based: u8,
    pub subdivision_index: u8,
    pub accent: AccentLevel,
    pub role: ClickRole,
    pub pitch_hz: u32,
    pub gain_db_milli: i32,
    pub click_duration_samples: u32,
    pub midi_note: u8,
    pub midi_velocity: u8,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MetronomeScheduleSummary {
    pub total_events: usize,
    pub counts_by_accent: BTreeMap<AccentLevel, usize>,
    pub counts_by_role: BTreeMap<ClickRole, usize>,
    pub active_bars: BTreeSet<i32>,
    pub first_sample_frame: Option<u64>,
    pub last_sample_frame: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MetronomeSessionConfig {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub run_mode: MetronomeRunMode,
    pub subdivision: SubdivisionPolicy,
    pub precount: PrecountConfig,
    pub voice_profiles: BTreeMap<AccentLevel, AccentVoiceProfile>,
    pub master_gain_db_milli: i32,
    pub output_bus_id: String,
}

impl MetronomeSessionConfig {
    pub fn validate(&self) -> Result<(), MetronomeSpecError> {
        validate_ppq(self.ppq)?;
        validate_sample_rate(self.sample_rate_hz)?;
        self.subdivision.validate()?;
        self.precount.validate()?;
        validate_gain(self.master_gain_db_milli)?;
        if self.output_bus_id.trim().is_empty() {
            return Err(MetronomeSpecError::EmptyOutputBusId);
        }
        for level in AccentLevel::all_audible() {
            let profile = self
                .voice_profiles
                .get(&level)
                .ok_or(MetronomeSpecError::MissingVoiceProfile { level })?;
            AccentVoiceProfile::new(
                profile.gain_db_milli,
                profile.pitch_hz,
                profile.click_duration_ms,
                profile.midi_note,
                profile.midi_velocity,
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MetronomeScheduler {
    pub config: MetronomeSessionConfig,
    pub timeline: TempoMeterTimeline,
}

impl MetronomeScheduler {
    pub fn new(
        config: MetronomeSessionConfig,
        timeline: TempoMeterTimeline,
    ) -> Result<Self, MetronomeSpecError> {
        config.validate()?;
        Ok(Self { config, timeline })
    }

    pub fn compute_precount_span(
        &self,
        record_start_tick: i64,
    ) -> Result<PrecountSpan, MetronomeSpecError> {
        self.config.precount.validate()?;
        if !self.config.precount.enabled {
            return Ok(PrecountSpan {
                precount_start_tick: record_start_tick,
                record_start_tick,
                total_precount_beats: 0,
                total_precount_ticks: 0,
            });
        }
        let seg = self.timeline.segment_at_tick(record_start_tick)?;
        let sig = seg.accent_pattern.time_signature;
        let beat_ticks = sig.ticks_per_beat(self.config.ppq)?;
        let total_beats: u16 = match self.config.precount.unit {
            PrecountUnit::Bars(bars) => u16::from(bars)
                .checked_mul(u16::from(sig.numerator))
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
            PrecountUnit::Beats(beats) => u16::from(beats),
        };
        let total_ticks = beat_ticks
            .checked_mul(u64::from(total_beats))
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
        let total_ticks_i64 =
            i64::try_from(total_ticks).map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
        let precount_start_tick = record_start_tick
            .checked_sub(total_ticks_i64)
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
        Ok(PrecountSpan {
            precount_start_tick,
            record_start_tick,
            total_precount_beats: total_beats,
            total_precount_ticks: total_ticks,
        })
    }

    pub fn evaluate_precount_state(
        &self,
        current_tick: i64,
        record_start_tick: i64,
        is_recording_armed: bool,
        midi_trigger_received: bool,
    ) -> Result<PrecountCountdownView, MetronomeSpecError> {
        if !is_recording_armed {
            let seg = self.timeline.segment_at_tick(current_tick)?;
            let sig = seg.accent_pattern.time_signature;
            let beat_ticks = i64::try_from(sig.ticks_per_beat(self.config.ppq)?)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let bar_ticks = i64::try_from(sig.ticks_per_bar(self.config.ppq)?)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let rel_tick = current_tick.saturating_sub(seg.start_tick);
            let bar_index = i32::try_from(rel_tick.div_euclid(bar_ticks))
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
                .saturating_add(1);
            let tick_in_bar = rel_tick.rem_euclid(bar_ticks);
            let beat_num = u8::try_from(tick_in_bar / beat_ticks)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
                .saturating_add(1);
            return Ok(PrecountCountdownView {
                phase: PrecountPhase::PlaybackActive,
                remaining_bars: 0,
                remaining_beats: 0,
                current_bar_index: bar_index,
                current_beat_number_1based: beat_num,
                progress_permille: 1_000,
            });
        }

        let span = self.compute_precount_span(record_start_tick)?;
        if !self.config.precount.enabled || span.total_precount_beats == 0 {
            if self.config.precount.wait_for_midi_note && !midi_trigger_received {
                return Ok(PrecountCountdownView {
                    phase: PrecountPhase::WaitingForTrigger,
                    remaining_bars: 0,
                    remaining_beats: 0,
                    current_bar_index: 0,
                    current_beat_number_1based: 1,
                    progress_permille: 0,
                });
            }
            return Ok(PrecountCountdownView {
                phase: PrecountPhase::RecordingActive,
                remaining_bars: 0,
                remaining_beats: 0,
                current_bar_index: 1,
                current_beat_number_1based: 1,
                progress_permille: 1_000,
            });
        }

        if current_tick < span.precount_start_tick {
            return Ok(PrecountCountdownView {
                phase: PrecountPhase::Idle,
                remaining_bars: match self.config.precount.unit {
                    PrecountUnit::Bars(b) => b,
                    PrecountUnit::Beats(_) => 1,
                },
                remaining_beats: span.total_precount_beats,
                current_bar_index: 0,
                current_beat_number_1based: 1,
                progress_permille: 0,
            });
        }

        if self.config.precount.wait_for_midi_note
            && !midi_trigger_received
            && current_tick == span.precount_start_tick
        {
            return Ok(PrecountCountdownView {
                phase: PrecountPhase::WaitingForTrigger,
                remaining_bars: match self.config.precount.unit {
                    PrecountUnit::Bars(b) => b,
                    PrecountUnit::Beats(_) => 1,
                },
                remaining_beats: span.total_precount_beats,
                current_bar_index: 0,
                current_beat_number_1based: 1,
                progress_permille: 0,
            });
        }

        if current_tick >= record_start_tick {
            let phase = if self.config.precount.auto_punch_in {
                PrecountPhase::RecordingActive
            } else {
                PrecountPhase::PlaybackActive
            };
            let seg = self.timeline.segment_at_tick(current_tick)?;
            let sig = seg.accent_pattern.time_signature;
            let beat_ticks = i64::try_from(sig.ticks_per_beat(self.config.ppq)?)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let bar_ticks = i64::try_from(sig.ticks_per_bar(self.config.ppq)?)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let rel_tick = current_tick.saturating_sub(record_start_tick);
            let bar_index = i32::try_from(rel_tick / bar_ticks)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
                .saturating_add(1);
            let beat_num = u8::try_from((rel_tick % bar_ticks) / beat_ticks)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
                .saturating_add(1);
            return Ok(PrecountCountdownView {
                phase,
                remaining_bars: 0,
                remaining_beats: 0,
                current_bar_index: bar_index,
                current_beat_number_1based: beat_num,
                progress_permille: 1_000,
            });
        }

        let seg = self.timeline.segment_at_tick(record_start_tick)?;
        let sig = seg.accent_pattern.time_signature;
        let beat_ticks = sig.ticks_per_beat(self.config.ppq)?;
        let elapsed_ticks = u64::try_from(current_tick - span.precount_start_tick)
            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
        let elapsed_beats = u16::try_from(elapsed_ticks / beat_ticks)
            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
        let remaining_beats = span.total_precount_beats.saturating_sub(elapsed_beats);
        let numer = u16::from(sig.numerator);
        let remaining_bars_u16 = (remaining_beats + numer - 1) / numer;
        let remaining_bars =
            u8::try_from(remaining_bars_u16).map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
        let current_bar_index = -i32::from(remaining_bars);
        let beat_in_bar = u8::try_from(elapsed_beats % numer)
            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
            .saturating_add(1);
        let progress = if span.total_precount_ticks == 0 {
            1_000
        } else {
            let scaled = u128::from(elapsed_ticks)
                .checked_mul(1_000)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?
                / u128::from(span.total_precount_ticks);
            u16::try_from(scaled.min(1_000)).map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
        };
        Ok(PrecountCountdownView {
            phase: PrecountPhase::CountingIn,
            remaining_bars,
            remaining_beats,
            current_bar_index,
            current_beat_number_1based: beat_in_bar,
            progress_permille: progress,
        })
    }

    pub fn plan_window(
        &self,
        start_tick: i64,
        end_tick: i64,
        record_start_tick: i64,
        is_recording: bool,
    ) -> Result<Vec<MetronomeClickEvent>, MetronomeSpecError> {
        if start_tick >= end_tick {
            return Err(MetronomeSpecError::InvalidWindowRange {
                start_tick,
                end_tick,
            });
        }
        if self.config.run_mode == MetronomeRunMode::Off {
            return Ok(Vec::new());
        }

        let span = if is_recording && self.config.precount.enabled {
            Some(self.compute_precount_span(record_start_tick)?)
        } else {
            None
        };

        let mut events = Vec::new();

        if let Some(ref precount_span) = span {
            let pre_lo = start_tick.max(precount_span.precount_start_tick);
            let pre_hi = end_tick.min(precount_span.record_start_tick);
            if pre_lo < pre_hi {
                let seg = self.timeline.segment_at_tick(record_start_tick)?;
                let sig = seg.accent_pattern.time_signature;
                let beat_ticks = sig.ticks_per_beat(self.config.ppq)?;
                let beat_ticks_i64 = i64::try_from(beat_ticks)
                    .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
                let sub_offsets = self
                    .config
                    .subdivision
                    .compute_beat_subdivision_offsets(beat_ticks)?;
                let include_sub = self
                    .config
                    .subdivision
                    .is_subdivision_audible(ClickRole::Precount, true);
                let numer = u16::from(sig.numerator);

                for beat_seq in 0..precount_span.total_precount_beats {
                    let beat_tick = precount_span
                        .precount_start_tick
                        .checked_add(
                            i64::from(beat_seq)
                                .checked_mul(beat_ticks_i64)
                                .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
                        )
                        .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                    let remaining_beats = precount_span.total_precount_beats - beat_seq;
                    let remaining_bars = (remaining_beats + numer - 1) / numer;
                    let bar_index = -i32::from(remaining_bars);
                    let beat_idx_in_bar = u8::try_from(beat_seq % numer)
                        .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
                    let main_level = seg.accent_pattern.level_for_beat(beat_idx_in_bar);

                    for (sub_idx, &sub_offset) in sub_offsets.iter().enumerate() {
                        if sub_idx > 0 && !include_sub {
                            continue;
                        }
                        let sub_offset_i64 = i64::try_from(sub_offset)
                            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
                        let ev_tick = beat_tick
                            .checked_add(sub_offset_i64)
                            .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                        if ev_tick < pre_lo || ev_tick >= pre_hi {
                            continue;
                        }
                        let accent = if sub_idx == 0 {
                            main_level
                        } else {
                            AccentLevel::Subdivision
                        };
                        if !accent.is_audible() {
                            continue;
                        }
                        let event = self.build_click_event(
                            start_tick,
                            ev_tick,
                            bar_index,
                            beat_idx_in_bar + 1,
                            u8::try_from(sub_idx)
                                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?,
                            accent,
                            ClickRole::Precount,
                        )?;
                        events.push(event);
                    }
                }
            }
        }

        let transport_audible = match self.config.run_mode {
            MetronomeRunMode::Off => false,
            MetronomeRunMode::PlayAndRecord => true,
            MetronomeRunMode::RecordOnly => is_recording,
            MetronomeRunMode::PrecountOnly => false,
        };

        if transport_audible {
            let trans_lo = if is_recording && self.config.precount.enabled {
                start_tick.max(record_start_tick)
            } else {
                start_tick
            };
            let trans_hi = end_tick;
            if trans_lo < trans_hi {
                self.append_transport_events(
                    start_tick,
                    trans_lo,
                    trans_hi,
                    is_recording,
                    &mut events,
                )?;
            }
        }

        events.sort_by_key(|ev| (ev.tick, ev.subdivision_index));
        Self::validate_invariants(&events)?;
        Ok(events)
    }

    fn append_transport_events(
        &self,
        window_origin_tick: i64,
        range_start: i64,
        range_end: i64,
        is_recording: bool,
        out: &mut Vec<MetronomeClickEvent>,
    ) -> Result<(), MetronomeSpecError> {
        let include_sub = self
            .config
            .subdivision
            .is_subdivision_audible(ClickRole::Transport, is_recording);
        let mut cursor = range_start;
        while cursor < range_end {
            let seg = self.timeline.segment_at_tick(cursor)?;
            let seg_end = match self.timeline.next_change_after(cursor) {
                Some(next_tick) if next_tick < range_end => next_tick,
                _ => range_end,
            };
            let sig = seg.accent_pattern.time_signature;
            let beat_ticks = sig.ticks_per_beat(self.config.ppq)?;
            let beat_ticks_i64 =
                i64::try_from(beat_ticks).map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let bar_ticks_i64 = i64::try_from(sig.ticks_per_bar(self.config.ppq)?)
                .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
            let sub_offsets = self
                .config
                .subdivision
                .compute_beat_subdivision_offsets(beat_ticks)?;

            let rel_start = cursor
                .checked_sub(seg.start_tick)
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            let first_beat_seq = rel_start.div_euclid(beat_ticks_i64);
            let mut beat_tick = seg
                .start_tick
                .checked_add(
                    first_beat_seq
                        .checked_mul(beat_ticks_i64)
                        .ok_or(MetronomeSpecError::ArithmeticOverflow)?,
                )
                .ok_or(MetronomeSpecError::ArithmeticOverflow)?;

            while beat_tick < seg_end {
                let rel_beat = beat_tick
                    .checked_sub(seg.start_tick)
                    .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                let bar_index = i32::try_from(rel_beat.div_euclid(bar_ticks_i64))
                    .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?
                    .saturating_add(1);
                let tick_in_bar = rel_beat.rem_euclid(bar_ticks_i64);
                let beat_idx_in_bar = u8::try_from(tick_in_bar / beat_ticks_i64)
                    .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
                let main_level = seg.accent_pattern.level_for_beat(beat_idx_in_bar);

                for (sub_idx, &sub_offset) in sub_offsets.iter().enumerate() {
                    if sub_idx > 0 && !include_sub {
                        continue;
                    }
                    let sub_offset_i64 = i64::try_from(sub_offset)
                        .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
                    let ev_tick = beat_tick
                        .checked_add(sub_offset_i64)
                        .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
                    if ev_tick < cursor || ev_tick >= seg_end {
                        continue;
                    }
                    let accent = if sub_idx == 0 {
                        main_level
                    } else {
                        AccentLevel::Subdivision
                    };
                    if !accent.is_audible() {
                        continue;
                    }
                    let event = self.build_click_event(
                        window_origin_tick,
                        ev_tick,
                        bar_index,
                        beat_idx_in_bar + 1,
                        u8::try_from(sub_idx)
                            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?,
                        accent,
                        ClickRole::Transport,
                    )?;
                    out.push(event);
                }

                beat_tick = beat_tick
                    .checked_add(beat_ticks_i64)
                    .ok_or(MetronomeSpecError::ArithmeticOverflow)?;
            }
            cursor = seg_end;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn build_click_event(
        &self,
        window_origin_tick: i64,
        tick: i64,
        bar_index: i32,
        beat_number_1based: u8,
        subdivision_index: u8,
        accent: AccentLevel,
        role: ClickRole,
    ) -> Result<MetronomeClickEvent, MetronomeSpecError> {
        let profile = self
            .config
            .voice_profiles
            .get(&accent)
            .ok_or(MetronomeSpecError::MissingVoiceProfile { level: accent })?;
        let sample_frame = self.timeline.tick_offset_to_samples(
            window_origin_tick,
            tick,
            self.config.ppq,
            self.config.sample_rate_hz,
        )?;
        let pitch_hz = if role == ClickRole::Precount
            && self.config.precount.distinct_precount_pitch_shift_cents != 0
        {
            apply_cents_shift(
                profile.pitch_hz,
                self.config.precount.distinct_precount_pitch_shift_cents,
            )
        } else {
            profile.pitch_hz
        };
        let extra_sub_gain = if accent == AccentLevel::Subdivision {
            self.config.subdivision.subdivision_gain_offset_db_milli
        } else {
            0
        };
        let combined_gain = profile
            .gain_db_milli
            .saturating_add(self.config.master_gain_db_milli)
            .saturating_add(extra_sub_gain)
            .clamp(MIN_GAIN_DB_MILLI, MAX_GAIN_DB_MILLI);
        let duration_samples_u64 = (u64::from(self.config.sample_rate_hz)
            .checked_mul(u64::from(profile.click_duration_ms))
            .ok_or(MetronomeSpecError::ArithmeticOverflow)?
            + 500)
            / 1_000;
        let click_duration_samples = u32::try_from(duration_samples_u64.max(1))
            .map_err(|_| MetronomeSpecError::ArithmeticOverflow)?;
        Ok(MetronomeClickEvent {
            tick,
            sample_frame,
            bar_index,
            beat_number_1based,
            subdivision_index,
            accent,
            role,
            pitch_hz,
            gain_db_milli: combined_gain,
            click_duration_samples,
            midi_note: profile.midi_note,
            midi_velocity: profile.midi_velocity,
        })
    }

    pub fn summarize_schedule(events: &[MetronomeClickEvent]) -> MetronomeScheduleSummary {
        let mut counts_by_accent = BTreeMap::new();
        let mut counts_by_role = BTreeMap::new();
        let mut active_bars = BTreeSet::new();
        for ev in events {
            *counts_by_accent.entry(ev.accent).or_insert(0) += 1;
            *counts_by_role.entry(ev.role).or_insert(0) += 1;
            active_bars.insert(ev.bar_index);
        }
        let first_sample_frame = events.first().map(|e| e.sample_frame);
        let last_sample_frame = events.last().map(|e| e.sample_frame);
        MetronomeScheduleSummary {
            total_events: events.len(),
            counts_by_accent,
            counts_by_role,
            active_bars,
            first_sample_frame,
            last_sample_frame,
        }
    }

    pub fn validate_invariants(events: &[MetronomeClickEvent]) -> Result<(), MetronomeSpecError> {
        let mut prev_tick: Option<i64> = None;
        let mut prev_sample: Option<u64> = None;
        for ev in events {
            if !ev.accent.is_audible() {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("调度序列中不得包含静音点击事件"),
                });
            }
            if ev.beat_number_1based == 0 {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("拍序号必须从 1 开始"),
                });
            }
            if ev.click_duration_samples == 0 {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("点击音采样持续时长必须大于 0"),
                });
            }
            if ev.midi_note > MAX_MIDI_VALUE || ev.midi_velocity > MAX_MIDI_VALUE {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("点击事件包含越界的 MIDI 音符或力度"),
                });
            }
            if let Some(pt) = prev_tick
                && ev.tick < pt
            {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("点击事件刻度未按单调非递减顺序排列"),
                });
            }
            if let Some(ps) = prev_sample
                && ev.sample_frame < ps
            {
                return Err(MetronomeSpecError::ScheduleInvariantViolation {
                    detail: String::from("点击事件采样帧未按单调非递减顺序排列"),
                });
            }
            prev_tick = Some(ev.tick);
            prev_sample = Some(ev.sample_frame);
        }
        Ok(())
    }
}

fn validate_ppq(ppq: u32) -> Result<(), MetronomeSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(MetronomeSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), MetronomeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(MetronomeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_gain(gain_db_milli: i32) -> Result<(), MetronomeSpecError> {
    if !(MIN_GAIN_DB_MILLI..=MAX_GAIN_DB_MILLI).contains(&gain_db_milli) {
        return Err(MetronomeSpecError::InvalidGainDbMilli { gain_db_milli });
    }
    Ok(())
}

fn apply_cents_shift(base_hz: u32, cents: i16) -> u32 {
    let ratio = 2.0_f64.powf(f64::from(cents) / 1_200.0);
    let shifted = (f64::from(base_hz) * ratio).round();
    if shifted <= f64::from(MIN_PITCH_HZ) {
        MIN_PITCH_HZ
    } else if shifted >= f64::from(MAX_PITCH_HZ) {
        MAX_PITCH_HZ
    } else {
        shifted as u32
    }
}

#[cfg(test)]
mod tests;
