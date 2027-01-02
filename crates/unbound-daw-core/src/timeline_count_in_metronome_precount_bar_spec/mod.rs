use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PrecountBarSpecError {
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidPrecountBars {
        bars: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSubdivision {
        subdivision: u8,
    },
    InvalidVelocity {
        label: &'static str,
        value: u8,
    },
    InvalidPitchHz {
        label: &'static str,
        pitch_hz: f64,
    },
    InvalidPickupBeat {
        pickup_beats: u32,
        beats_per_bar: u32,
    },
    InvalidBeatIndex {
        beat_index: u16,
        numerator: u16,
    },
    InvalidMutedBarIndex {
        bar_index: u16,
        precount_bars: u16,
    },
    InvalidPunchInBar {
        punch_in_bar: u32,
    },
    InvalidOffsetTicks {
        offset_ticks: i64,
    },
    EmptyAccentPattern,
    ScheduleOverflow,
    NonMonotonicTiming {
        event_index: usize,
    },
    UnknownPreset {
        name: String,
    },
}

impl fmt::Display for PrecountBarSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "无效拍号：{numerator}/{denominator}，分子须在 1..=32 且分母须为 1..=32 的二次幂"
            ),
            Self::InvalidBpm { bpm } => {
                write!(f, "无效速度值：{bpm} BPM，须为有限数值且位于 20.0..=400.0")
            }
            Self::InvalidPrecountBars { bars } => {
                write!(f, "无效预备小节数：{bars}，须位于 0..=16")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效采样率：{sample_rate_hz} Hz，须位于 8000..=384000")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "无效时钟分辨率：{ppq} PPQ，须位于 24..=9600")
            }
            Self::InvalidSubdivision { subdivision } => {
                write!(f, "无效细分倍率：{subdivision}，仅支持 1、2、3、4、6、8")
            }
            Self::InvalidVelocity { label, value } => {
                write!(f, "无效力度值（{label}）：{value}，须位于 1..=127")
            }
            Self::InvalidPitchHz { label, pitch_hz } => {
                write!(
                    f,
                    "无效音高频率（{label}）：{pitch_hz} Hz，须为有限数值且位于 20.0..=20000.0"
                )
            }
            Self::InvalidPickupBeat {
                pickup_beats,
                beats_per_bar,
            } => write!(
                f,
                "无效弱起拍数：{pickup_beats}，须小于每小节拍数 {beats_per_bar}"
            ),
            Self::InvalidBeatIndex {
                beat_index,
                numerator,
            } => write!(
                f,
                "无效拍位索引：{beat_index}，当前拍号有效范围为 0..{numerator}"
            ),
            Self::InvalidMutedBarIndex {
                bar_index,
                precount_bars,
            } => write!(
                f,
                "无效静音预备小节索引：{bar_index}，有效范围为 0..{precount_bars}"
            ),
            Self::InvalidPunchInBar { punch_in_bar } => {
                write!(f, "无效切入小节号：{punch_in_bar}，须大于等于 1")
            }
            Self::InvalidOffsetTicks { offset_ticks } => {
                write!(f, "无效切入拍位偏移刻数：{offset_ticks}，超出允许范围")
            }
            Self::EmptyAccentPattern => write!(f, "重音模式不能为空"),
            Self::ScheduleOverflow => write!(f, "预备拍时间轴刻数或采样点计算溢出"),
            Self::NonMonotonicTiming { event_index } => {
                write!(f, "预备拍事件索引 {event_index} 的时间戳不满足单调递增约束")
            }
            Self::UnknownPreset { name } => write!(f, "未知预备拍节拍器预设：{name}"),
        }
    }
}

impl Error for PrecountBarSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClickAccentLevel {
    PrimaryDownbeat,
    SecondaryAccent,
    NormalBeat,
    SubdivisionTick,
    Muted,
}

impl ClickAccentLevel {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::PrimaryDownbeat => 4,
            Self::SecondaryAccent => 3,
            Self::NormalBeat => 2,
            Self::SubdivisionTick => 1,
            Self::Muted => 0,
        }
    }

    pub fn default_velocity(self) -> u8 {
        match self {
            Self::PrimaryDownbeat => 122,
            Self::SecondaryAccent => 98,
            Self::NormalBeat => 78,
            Self::SubdivisionTick => 50,
            Self::Muted => 0,
        }
    }

    pub fn default_pitch_hz(self) -> f64 {
        match self {
            Self::PrimaryDownbeat => 1760.0,
            Self::SecondaryAccent => 1320.0,
            Self::NormalBeat => 990.0,
            Self::SubdivisionTick => 740.0,
            Self::Muted => 0.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryDownbeat => "强拍重音",
            Self::SecondaryAccent => "次强拍重音",
            Self::NormalBeat => "常规拍",
            Self::SubdivisionTick => "细分拍",
            Self::Muted => "静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountInMode {
    FixedBars,
    PickupAligned,
    FreeLeadIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarAlignmentPolicy {
    SnapToBarStart,
    PreserveBeatPhase,
    LeadInFromPickup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentRulePreset {
    Standard,
    Waltz,
    Compound,
    OddMeterStrongWeak,
    Backbeat,
    SilentDownbeat,
    Uniform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetronomeLeadInBehavior {
    AlwaysPlayDuringPrecount,
    OnlyWhenRecording,
    MuteLastBeatCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, PrecountBarSpecError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), PrecountBarSpecError> {
        let denom_ok = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !denom_ok {
            return Err(PrecountBarSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn is_compound(&self) -> bool {
        self.numerator >= 6 && self.numerator.is_multiple_of(3) && self.denominator >= 8
    }

    pub fn beat_duration_quarter_notes(&self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn quarter_notes_per_bar(&self) -> f64 {
        f64::from(self.numerator) * self.beat_duration_quarter_notes()
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<i64, PrecountBarSpecError> {
        self.validate()?;
        validate_ppq(ppq)?;
        let raw = (i64::from(ppq) * 4) / i64::from(self.denominator);
        if raw <= 0 {
            return Err(PrecountBarSpecError::ScheduleOverflow);
        }
        Ok(raw)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<i64, PrecountBarSpecError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(i64::from(self.numerator))
            .ok_or(PrecountBarSpecError::ScheduleOverflow)
    }

    pub fn beat_duration_ms(&self, bpm: f64) -> Result<f64, PrecountBarSpecError> {
        self.validate()?;
        validate_bpm(bpm)?;
        let qn_ms = 60_000.0 / bpm;
        Ok(qn_ms * self.beat_duration_quarter_notes())
    }

    pub fn bar_duration_ms(&self, bpm: f64) -> Result<f64, PrecountBarSpecError> {
        let beat_ms = self.beat_duration_ms(bpm)?;
        Ok(beat_ms * f64::from(self.numerator))
    }

    pub fn samples_per_beat(
        &self,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<f64, PrecountBarSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let beat_ms = self.beat_duration_ms(bpm)?;
        Ok(beat_ms * f64::from(sample_rate_hz) / 1000.0)
    }

    pub fn samples_per_bar(
        &self,
        bpm: f64,
        sample_rate_hz: u32,
    ) -> Result<f64, PrecountBarSpecError> {
        let beat_samples = self.samples_per_beat(bpm, sample_rate_hz)?;
        Ok(beat_samples * f64::from(self.numerator))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccentToneConfig {
    pub primary_velocity: u8,
    pub secondary_velocity: u8,
    pub normal_velocity: u8,
    pub subdivision_velocity: u8,
    pub primary_pitch_hz: f64,
    pub secondary_pitch_hz: f64,
    pub normal_pitch_hz: f64,
    pub subdivision_pitch_hz: f64,
}

impl Default for AccentToneConfig {
    fn default() -> Self {
        Self {
            primary_velocity: ClickAccentLevel::PrimaryDownbeat.default_velocity(),
            secondary_velocity: ClickAccentLevel::SecondaryAccent.default_velocity(),
            normal_velocity: ClickAccentLevel::NormalBeat.default_velocity(),
            subdivision_velocity: ClickAccentLevel::SubdivisionTick.default_velocity(),
            primary_pitch_hz: ClickAccentLevel::PrimaryDownbeat.default_pitch_hz(),
            secondary_pitch_hz: ClickAccentLevel::SecondaryAccent.default_pitch_hz(),
            normal_pitch_hz: ClickAccentLevel::NormalBeat.default_pitch_hz(),
            subdivision_pitch_hz: ClickAccentLevel::SubdivisionTick.default_pitch_hz(),
        }
    }
}

impl AccentToneConfig {
    pub fn validate(&self) -> Result<(), PrecountBarSpecError> {
        validate_velocity("强拍力度", self.primary_velocity)?;
        validate_velocity("次强拍力度", self.secondary_velocity)?;
        validate_velocity("常规拍力度", self.normal_velocity)?;
        validate_velocity("细分拍力度", self.subdivision_velocity)?;
        validate_pitch_hz("强拍音高", self.primary_pitch_hz)?;
        validate_pitch_hz("次强拍音高", self.secondary_pitch_hz)?;
        validate_pitch_hz("常规拍音高", self.normal_pitch_hz)?;
        validate_pitch_hz("细分拍音高", self.subdivision_pitch_hz)?;
        Ok(())
    }

    pub fn for_level(&self, level: ClickAccentLevel) -> (u8, f64) {
        match level {
            ClickAccentLevel::PrimaryDownbeat => (self.primary_velocity, self.primary_pitch_hz),
            ClickAccentLevel::SecondaryAccent => (self.secondary_velocity, self.secondary_pitch_hz),
            ClickAccentLevel::NormalBeat => (self.normal_velocity, self.normal_pitch_hz),
            ClickAccentLevel::SubdivisionTick => {
                (self.subdivision_velocity, self.subdivision_pitch_hz)
            }
            ClickAccentLevel::Muted => (0, 0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrecountBarConfig {
    pub precount_bars: u16,
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub subdivision: u8,
    pub mode: CountInMode,
    pub alignment_policy: BarAlignmentPolicy,
    pub lead_in_behavior: MetronomeLeadInBehavior,
    pub accent_preset: AccentRulePreset,
    pub pickup_beats: u32,
    pub punch_in_bar: u32,
    pub punch_in_beat_offset_ticks: i64,
    pub tone: AccentToneConfig,
    pub custom_accents: BTreeMap<u16, ClickAccentLevel>,
    pub muted_bars: BTreeSet<u16>,
}

impl Default for PrecountBarConfig {
    fn default() -> Self {
        Self {
            precount_bars: 2,
            bpm: 120.0,
            sample_rate_hz: 48_000,
            ppq: 960,
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            subdivision: 1,
            mode: CountInMode::FixedBars,
            alignment_policy: BarAlignmentPolicy::SnapToBarStart,
            lead_in_behavior: MetronomeLeadInBehavior::AlwaysPlayDuringPrecount,
            accent_preset: AccentRulePreset::Standard,
            pickup_beats: 0,
            punch_in_bar: 1,
            punch_in_beat_offset_ticks: 0,
            tone: AccentToneConfig::default(),
            custom_accents: BTreeMap::new(),
            muted_bars: BTreeSet::new(),
        }
    }
}

impl PrecountBarConfig {
    pub fn validate(&self) -> Result<(), PrecountBarSpecError> {
        self.time_signature.validate()?;
        validate_bpm(self.bpm)?;
        validate_sample_rate(self.sample_rate_hz)?;
        validate_ppq(self.ppq)?;
        if self.precount_bars > 16 {
            return Err(PrecountBarSpecError::InvalidPrecountBars {
                bars: self.precount_bars,
            });
        }
        if !matches!(self.subdivision, 1 | 2 | 3 | 4 | 6 | 8) {
            return Err(PrecountBarSpecError::InvalidSubdivision {
                subdivision: self.subdivision,
            });
        }
        if self.punch_in_bar == 0 {
            return Err(PrecountBarSpecError::InvalidPunchInBar {
                punch_in_bar: self.punch_in_bar,
            });
        }
        let bar_ticks = self.time_signature.ticks_per_bar(self.ppq)?;
        if self.punch_in_beat_offset_ticks < -bar_ticks
            || self.punch_in_beat_offset_ticks > bar_ticks
        {
            return Err(PrecountBarSpecError::InvalidOffsetTicks {
                offset_ticks: self.punch_in_beat_offset_ticks,
            });
        }
        let beats_per_bar = u32::from(self.time_signature.numerator);
        if self.pickup_beats >= beats_per_bar {
            return Err(PrecountBarSpecError::InvalidPickupBeat {
                pickup_beats: self.pickup_beats,
                beats_per_bar,
            });
        }
        self.tone.validate()?;
        for &beat_idx in self.custom_accents.keys() {
            if beat_idx >= self.time_signature.numerator {
                return Err(PrecountBarSpecError::InvalidBeatIndex {
                    beat_index: beat_idx,
                    numerator: self.time_signature.numerator,
                });
            }
        }
        for &bar_idx in &self.muted_bars {
            if bar_idx >= self.precount_bars {
                return Err(PrecountBarSpecError::InvalidMutedBarIndex {
                    bar_index: bar_idx,
                    precount_bars: self.precount_bars,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInClickEvent {
    pub event_index: usize,
    pub bar_offset: i32,
    pub beat_in_bar: u16,
    pub subdivision_index: u8,
    pub tick_position: i64,
    pub time_ms: f64,
    pub sample_position: u64,
    pub accent: ClickAccentLevel,
    pub velocity: u8,
    pub pitch_hz: f64,
    pub is_muted: bool,
    pub is_bar_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrecountBarSummary {
    pub total_events: usize,
    pub audible_events: usize,
    pub muted_events: usize,
    pub total_precount_ticks: u64,
    pub total_duration_ms: f64,
    pub total_samples: u64,
    pub effective_punch_in_tick: i64,
    pub aligned_start_bar: i32,
    pub accent_distribution: BTreeMap<ClickAccentLevel, usize>,
    pub first_downbeat_ms: Option<f64>,
    pub bar_boundaries_ticks: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentAuditReport {
    pub is_bar_aligned: bool,
    pub has_monotonic_ticks: bool,
    pub has_monotonic_samples: bool,
    pub downbeat_interval_consistent: bool,
    pub min_click_gap_ms: f64,
    pub max_drift_samples: i64,
    pub warning_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInSchedule {
    pub config: PrecountBarConfig,
    pub events: Vec<CountInClickEvent>,
    pub summary: PrecountBarSummary,
}

impl CountInSchedule {
    pub fn events_in_bar(&self, bar_offset: i32) -> Vec<&CountInClickEvent> {
        self.events
            .iter()
            .filter(|ev| ev.bar_offset == bar_offset)
            .collect()
    }

    pub fn downbeats(&self) -> Vec<&CountInClickEvent> {
        self.events.iter().filter(|ev| ev.is_bar_downbeat).collect()
    }

    pub fn audible_events(&self) -> Vec<&CountInClickEvent> {
        self.events.iter().filter(|ev| !ev.is_muted).collect()
    }

    pub fn find_event_at_sample(&self, sample_pos: u64) -> Option<&CountInClickEvent> {
        self.events
            .iter()
            .rev()
            .find(|ev| ev.sample_position <= sample_pos)
    }

    pub fn next_click_after_ms(&self, current_ms: f64) -> Option<&CountInClickEvent> {
        self.events.iter().find(|ev| ev.time_ms > current_ms)
    }

    pub fn is_aligned_to_bar(&self) -> bool {
        if self.config.precount_bars == 0 && self.config.pickup_beats == 0 {
            return true;
        }
        let Ok(bar_ticks) = self.config.time_signature.ticks_per_bar(self.config.ppq) else {
            return false;
        };
        if bar_ticks <= 0 {
            return false;
        }
        match self.config.alignment_policy {
            BarAlignmentPolicy::SnapToBarStart => {
                self.summary.effective_punch_in_tick % bar_ticks == 0
            }
            BarAlignmentPolicy::PreserveBeatPhase => {
                let Ok(beat_ticks) = self.config.time_signature.ticks_per_beat(self.config.ppq)
                else {
                    return false;
                };
                beat_ticks > 0 && self.summary.effective_punch_in_tick % beat_ticks == 0
            }
            BarAlignmentPolicy::LeadInFromPickup => {
                let Ok(beat_ticks) = self.config.time_signature.ticks_per_beat(self.config.ppq)
                else {
                    return false;
                };
                beat_ticks > 0 && self.summary.effective_punch_in_tick % beat_ticks == 0
            }
        }
    }

    pub fn validate_monotonic(&self) -> Result<(), PrecountBarSpecError> {
        for pair in self.events.windows(2) {
            if let [prev, next] = pair {
                if next.tick_position < prev.tick_position
                    || next.sample_position < prev.sample_position
                    || next.time_ms < prev.time_ms
                {
                    return Err(PrecountBarSpecError::NonMonotonicTiming {
                        event_index: next.event_index,
                    });
                }
            }
        }
        Ok(())
    }
}

fn validate_bpm(bpm: f64) -> Result<(), PrecountBarSpecError> {
    if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
        return Err(PrecountBarSpecError::InvalidBpm { bpm });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PrecountBarSpecError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(PrecountBarSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), PrecountBarSpecError> {
    if !(24..=9_600).contains(&ppq) {
        return Err(PrecountBarSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_velocity(label: &'static str, value: u8) -> Result<(), PrecountBarSpecError> {
    if value == 0 || value > 127 {
        return Err(PrecountBarSpecError::InvalidVelocity { label, value });
    }
    Ok(())
}

fn validate_pitch_hz(label: &'static str, pitch_hz: f64) -> Result<(), PrecountBarSpecError> {
    if !pitch_hz.is_finite() || !(20.0..=20_000.0).contains(&pitch_hz) {
        return Err(PrecountBarSpecError::InvalidPitchHz { label, pitch_hz });
    }
    Ok(())
}

pub fn resolve_accent_pattern(
    sig: &TimeSignature,
    preset: AccentRulePreset,
    custom_accents: &BTreeMap<u16, ClickAccentLevel>,
) -> Result<Vec<ClickAccentLevel>, PrecountBarSpecError> {
    sig.validate()?;
    let n = usize::from(sig.numerator);
    if n == 0 {
        return Err(PrecountBarSpecError::EmptyAccentPattern);
    }
    let mut pattern = Vec::with_capacity(n);
    for beat in 0..sig.numerator {
        let level = match preset {
            AccentRulePreset::Standard => {
                if beat == 0 {
                    ClickAccentLevel::PrimaryDownbeat
                } else if sig.numerator == 4 && beat == 2 {
                    ClickAccentLevel::SecondaryAccent
                } else if sig.numerator > 4
                    && sig.numerator.is_multiple_of(2)
                    && beat == sig.numerator / 2
                {
                    ClickAccentLevel::SecondaryAccent
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::Waltz => {
                if beat == 0 {
                    ClickAccentLevel::PrimaryDownbeat
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::Compound => {
                if beat == 0 {
                    ClickAccentLevel::PrimaryDownbeat
                } else if beat.is_multiple_of(3) {
                    ClickAccentLevel::SecondaryAccent
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::OddMeterStrongWeak => {
                if beat == 0 {
                    ClickAccentLevel::PrimaryDownbeat
                } else if sig.numerator == 5 && beat == 3 {
                    ClickAccentLevel::SecondaryAccent
                } else if sig.numerator == 7 && (beat == 2 || beat == 4) {
                    ClickAccentLevel::SecondaryAccent
                } else if sig.numerator == 9 && (beat == 3 || beat == 6) {
                    ClickAccentLevel::SecondaryAccent
                } else if sig.numerator == 11 && (beat == 3 || beat == 6 || beat == 9) {
                    ClickAccentLevel::SecondaryAccent
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::Backbeat => {
                if beat == 0 {
                    ClickAccentLevel::PrimaryDownbeat
                } else if beat % 2 == 1 {
                    ClickAccentLevel::SecondaryAccent
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::SilentDownbeat => {
                if beat == 0 {
                    ClickAccentLevel::Muted
                } else {
                    ClickAccentLevel::NormalBeat
                }
            }
            AccentRulePreset::Uniform => ClickAccentLevel::NormalBeat,
        };
        pattern.push(level);
    }

    for (&beat_idx, &override_level) in custom_accents {
        if beat_idx >= sig.numerator {
            return Err(PrecountBarSpecError::InvalidBeatIndex {
                beat_index: beat_idx,
                numerator: sig.numerator,
            });
        }
        pattern[usize::from(beat_idx)] = override_level;
    }

    Ok(pattern)
}

pub fn compute_aligned_precount_start_tick(
    config: &PrecountBarConfig,
) -> Result<i64, PrecountBarSpecError> {
    config.validate()?;
    let bar_ticks = config.time_signature.ticks_per_bar(config.ppq)?;
    let beat_ticks = config.time_signature.ticks_per_beat(config.ppq)?;
    let base_punch_tick = i64::from(config.punch_in_bar - 1)
        .checked_mul(bar_ticks)
        .ok_or(PrecountBarSpecError::ScheduleOverflow)?;

    let effective_punch_tick = match config.alignment_policy {
        BarAlignmentPolicy::SnapToBarStart => base_punch_tick,
        BarAlignmentPolicy::PreserveBeatPhase => {
            let offset_beats = config.punch_in_beat_offset_ticks / beat_ticks;
            base_punch_tick
                .checked_add(
                    offset_beats
                        .checked_mul(beat_ticks)
                        .ok_or(PrecountBarSpecError::ScheduleOverflow)?,
                )
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?
        }
        BarAlignmentPolicy::LeadInFromPickup => {
            let pickup_ticks = i64::from(config.pickup_beats)
                .checked_mul(beat_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
            base_punch_tick
                .checked_sub(pickup_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?
        }
    };

    let precount_ticks = i64::from(config.precount_bars)
        .checked_mul(bar_ticks)
        .ok_or(PrecountBarSpecError::ScheduleOverflow)?;

    effective_punch_tick
        .checked_sub(precount_ticks)
        .ok_or(PrecountBarSpecError::ScheduleOverflow)
}

pub fn build_count_in_schedule(
    config: PrecountBarConfig,
) -> Result<CountInSchedule, PrecountBarSpecError> {
    config.validate()?;
    let pattern = resolve_accent_pattern(
        &config.time_signature,
        config.accent_preset,
        &config.custom_accents,
    )?;

    let bar_ticks = config.time_signature.ticks_per_bar(config.ppq)?;
    let beat_ticks = config.time_signature.ticks_per_beat(config.ppq)?;
    let beat_ms = config.time_signature.beat_duration_ms(config.bpm)?;
    let subdiv_i64 = i64::from(config.subdivision);
    let subdiv_f64 = f64::from(config.subdivision);
    let sample_rate_f64 = f64::from(config.sample_rate_hz);

    let effective_punch_in_tick = match config.alignment_policy {
        BarAlignmentPolicy::SnapToBarStart => i64::from(config.punch_in_bar - 1)
            .checked_mul(bar_ticks)
            .ok_or(PrecountBarSpecError::ScheduleOverflow)?,
        BarAlignmentPolicy::PreserveBeatPhase => {
            let base = i64::from(config.punch_in_bar - 1)
                .checked_mul(bar_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
            let offset_beats = config.punch_in_beat_offset_ticks / beat_ticks;
            base.checked_add(
                offset_beats
                    .checked_mul(beat_ticks)
                    .ok_or(PrecountBarSpecError::ScheduleOverflow)?,
            )
            .ok_or(PrecountBarSpecError::ScheduleOverflow)?
        }
        BarAlignmentPolicy::LeadInFromPickup => {
            let base = i64::from(config.punch_in_bar - 1)
                .checked_mul(bar_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
            let pickup_ticks = i64::from(config.pickup_beats)
                .checked_mul(beat_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
            base.checked_sub(pickup_ticks)
                .ok_or(PrecountBarSpecError::ScheduleOverflow)?
        }
    };

    let aligned_start_bar = i32::from(config.punch_in_bar as i16) - i32::from(config.precount_bars);
    let total_precount_ticks = (u64::from(config.precount_bars))
        .checked_mul(bar_ticks as u64)
        .ok_or(PrecountBarSpecError::ScheduleOverflow)?;

    let mut events = Vec::new();
    let mut accent_distribution = BTreeMap::new();
    let mut bar_boundaries_ticks = Vec::with_capacity(usize::from(config.precount_bars));
    let mut audible_events = 0usize;
    let mut muted_events = 0usize;
    let mut first_downbeat_ms = None;

    let total_beats =
        usize::from(config.precount_bars) * usize::from(config.time_signature.numerator);
    let last_beat_global = total_beats.saturating_sub(1);

    for bar_idx in 0..config.precount_bars {
        let bar_offset = -i32::from(config.precount_bars - bar_idx);
        let bar_start_rel_tick = i64::from(bar_offset)
            .checked_mul(bar_ticks)
            .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
        bar_boundaries_ticks.push(bar_start_rel_tick);
        let bar_is_muted = config.muted_bars.contains(&bar_idx);

        for beat_idx in 0..config.time_signature.numerator {
            let global_beat_idx = usize::from(bar_idx)
                * usize::from(config.time_signature.numerator)
                + usize::from(beat_idx);
            let is_last_beat_mute = config.lead_in_behavior
                == MetronomeLeadInBehavior::MuteLastBeatCue
                && global_beat_idx == last_beat_global;

            for sub_idx in 0..config.subdivision {
                let tick_in_bar = i64::from(beat_idx)
                    .checked_mul(beat_ticks)
                    .and_then(|v| v.checked_add((beat_ticks * i64::from(sub_idx)) / subdiv_i64))
                    .ok_or(PrecountBarSpecError::ScheduleOverflow)?;
                let tick_position = bar_start_rel_tick
                    .checked_add(tick_in_bar)
                    .ok_or(PrecountBarSpecError::ScheduleOverflow)?;

                let elapsed_beats = f64::from(bar_idx) * f64::from(config.time_signature.numerator)
                    + f64::from(beat_idx)
                    + f64::from(sub_idx) / subdiv_f64;
                let time_ms = elapsed_beats * beat_ms;
                let sample_position = (time_ms * sample_rate_f64 / 1000.0).round() as u64;

                let base_accent = if sub_idx == 0 {
                    pattern[usize::from(beat_idx)]
                } else {
                    ClickAccentLevel::SubdivisionTick
                };
                let is_bar_downbeat = beat_idx == 0 && sub_idx == 0;
                let accent = if bar_is_muted || is_last_beat_mute {
                    ClickAccentLevel::Muted
                } else {
                    base_accent
                };
                let is_muted = accent == ClickAccentLevel::Muted;
                let (velocity, pitch_hz) = config.tone.for_level(accent);

                if is_muted {
                    muted_events += 1;
                } else {
                    audible_events += 1;
                }
                if is_bar_downbeat && first_downbeat_ms.is_none() {
                    first_downbeat_ms = Some(time_ms);
                }

                *accent_distribution.entry(accent).or_insert(0) += 1;
                events.push(CountInClickEvent {
                    event_index: events.len(),
                    bar_offset,
                    beat_in_bar: beat_idx,
                    subdivision_index: sub_idx,
                    tick_position,
                    time_ms,
                    sample_position,
                    accent,
                    velocity,
                    pitch_hz,
                    is_muted,
                    is_bar_downbeat,
                });
            }
        }
    }

    let total_duration_ms =
        f64::from(config.precount_bars) * config.time_signature.bar_duration_ms(config.bpm)?;
    let total_samples = (total_duration_ms * sample_rate_f64 / 1000.0).round() as u64;

    let summary = PrecountBarSummary {
        total_events: events.len(),
        audible_events,
        muted_events,
        total_precount_ticks,
        total_duration_ms,
        total_samples,
        effective_punch_in_tick,
        aligned_start_bar,
        accent_distribution,
        first_downbeat_ms,
        bar_boundaries_ticks,
    };

    let schedule = CountInSchedule {
        config,
        events,
        summary,
    };
    schedule.validate_monotonic()?;
    Ok(schedule)
}

pub fn verify_bar_alignment_report(
    schedule: &CountInSchedule,
) -> Result<AlignmentAuditReport, PrecountBarSpecError> {
    let has_monotonic_ticks = schedule
        .events
        .windows(2)
        .all(|pair| pair[1].tick_position >= pair[0].tick_position);
    let has_monotonic_samples = schedule
        .events
        .windows(2)
        .all(|pair| pair[1].sample_position >= pair[0].sample_position);
    let is_bar_aligned = schedule.is_aligned_to_bar();

    let bar_ticks = schedule
        .config
        .time_signature
        .ticks_per_bar(schedule.config.ppq)?;
    let downbeats = schedule.downbeats();
    let downbeat_interval_consistent = downbeats
        .windows(2)
        .all(|pair| pair[1].tick_position - pair[0].tick_position == bar_ticks);

    let min_click_gap_ms = schedule
        .events
        .windows(2)
        .map(|pair| pair[1].time_ms - pair[0].time_ms)
        .fold(f64::INFINITY, f64::min);
    let min_click_gap_ms = if min_click_gap_ms.is_finite() {
        min_click_gap_ms
    } else {
        0.0
    };

    let expected_step_samples = schedule
        .config
        .time_signature
        .samples_per_beat(schedule.config.bpm, schedule.config.sample_rate_hz)?
        / f64::from(schedule.config.subdivision);
    let mut max_drift_samples = 0i64;
    for (idx, ev) in schedule.events.iter().enumerate() {
        let expected = (expected_step_samples * idx as f64).round() as i64;
        let drift = (ev.sample_position as i64 - expected).abs();
        if drift > max_drift_samples {
            max_drift_samples = drift;
        }
    }

    let mut warning_notes = Vec::new();
    if !is_bar_aligned {
        warning_notes.push("预备拍切入点未严格对齐到小节起点".to_string());
    }
    if !has_monotonic_ticks || !has_monotonic_samples {
        warning_notes.push("存在非单调递增的事件时间戳或采样点".to_string());
    }
    if !downbeat_interval_consistent {
        warning_notes.push("强拍之间的刻数间隔与当前拍号小节长度不一致".to_string());
    }
    if max_drift_samples > 1 {
        warning_notes.push(format!("采样点累积舍入偏移达到 {max_drift_samples} 采样点"));
    }
    if schedule.config.precount_bars > 0 && schedule.summary.audible_events == 0 {
        warning_notes.push("当前预备拍配置下所有节拍器提示音均被静音".to_string());
    }

    Ok(AlignmentAuditReport {
        is_bar_aligned,
        has_monotonic_ticks,
        has_monotonic_samples,
        downbeat_interval_consistent,
        min_click_gap_ms,
        max_drift_samples,
        warning_notes,
    })
}

pub fn preset_config_by_name(name: &str) -> Result<PrecountBarConfig, PrecountBarSpecError> {
    let mut config = PrecountBarConfig::default();
    match name {
        "standard_4_4" => {
            config.precount_bars = 2;
            config.time_signature = TimeSignature::new(4, 4)?;
            config.accent_preset = AccentRulePreset::Standard;
        }
        "waltz_3_4" => {
            config.precount_bars = 2;
            config.time_signature = TimeSignature::new(3, 4)?;
            config.accent_preset = AccentRulePreset::Waltz;
        }
        "compound_6_8" => {
            config.precount_bars = 1;
            config.time_signature = TimeSignature::new(6, 8)?;
            config.accent_preset = AccentRulePreset::Compound;
        }
        "odd_5_4" => {
            config.precount_bars = 1;
            config.time_signature = TimeSignature::new(5, 4)?;
            config.accent_preset = AccentRulePreset::OddMeterStrongWeak;
        }
        "odd_7_8" => {
            config.precount_bars = 2;
            config.time_signature = TimeSignature::new(7, 8)?;
            config.accent_preset = AccentRulePreset::OddMeterStrongWeak;
        }
        "pickup_4_4" => {
            config.precount_bars = 1;
            config.time_signature = TimeSignature::new(4, 4)?;
            config.mode = CountInMode::PickupAligned;
            config.alignment_policy = BarAlignmentPolicy::LeadInFromPickup;
            config.pickup_beats = 1;
        }
        _ => {
            return Err(PrecountBarSpecError::UnknownPreset {
                name: name.to_string(),
            });
        }
    }
    config.validate()?;
    Ok(config)
}

#[cfg(test)]
mod tests;
