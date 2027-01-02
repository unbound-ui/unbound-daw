use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_IDENTIFIER_LEN: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 22_050;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 320.0;
const TICKS_PER_BEAT: u16 = 960;
const MIN_FADE_OUT_MS: f64 = 1.0;
const MAX_FADE_OUT_MS: f64 = 500.0;
const MIN_FADE_IN_MS: f64 = 5.0;
const MAX_FADE_IN_MS: f64 = 5_000.0;
const MAX_ZERO_CROSS_MS: f64 = 10.0;
const MIN_DUCK_DB: f64 = -96.0;
const MAX_DUCK_DB: f64 = -3.0;
const MIN_NOMINAL_DB: f64 = -60.0;
const MAX_NOMINAL_DB: f64 = 12.0;
const SILENCE_GAIN_FLOOR: f64 = 1.0e-6;
const DC_OFFSET_LIMIT: f64 = 0.25;
const CLIP_THRESHOLD: f64 = 0.999;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum PanicMuteError {
    InvalidIdentifier(String),
    InvalidParameter {
        field: String,
        detail: String,
    },
    DuplicateStem(String),
    StemNotFound(String),
    DuplicateZone(String),
    ZoneNotFound(String),
    InvalidTransition {
        from: String,
        to: String,
        reason: String,
    },
    GuardrailBlocked {
        reason: String,
    },
    ResyncWindowUnavailable {
        reason: String,
    },
    LatencyDriftExceeded {
        drift_samples: i64,
        limit_samples: i64,
    },
    ConfirmationRequired {
        action: String,
        required_hits: u8,
        current_hits: u8,
    },
    CooldownActive {
        remaining_ms: u64,
    },
    AuditIntegrityFailed {
        expected: u64,
        actual: u64,
    },
    TimeRegression {
        last_ms: u64,
        provided_ms: u64,
    },
}

impl fmt::Display for PanicMuteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier(detail) => write!(f, "标识符校验失败：{}", detail),
            Self::InvalidParameter { field, detail } => {
                write!(f, "参数 {} 配置无效：{}", field, detail)
            }
            Self::DuplicateStem(id) => write!(f, "伴奏分轨 {} 已存在，禁止重复注册", id),
            Self::StemNotFound(id) => write!(f, "未找到指定的伴奏分轨：{}", id),
            Self::DuplicateZone(id) => write!(f, "路由保护区 {} 已存在，禁止重复注册", id),
            Self::ZoneNotFound(id) => write!(f, "未找到指定的路由保护区：{}", id),
            Self::InvalidTransition { from, to, reason } => {
                write!(f, "不允许从状态 {} 迁移至 {}：{}", from, to, reason)
            }
            Self::GuardrailBlocked { reason } => {
                write!(f, "演出现场保护联锁已拦截本次操作：{}", reason)
            }
            Self::ResyncWindowUnavailable { reason } => {
                write!(f, "重同步切入窗口不可用：{}", reason)
            }
            Self::LatencyDriftExceeded {
                drift_samples,
                limit_samples,
            } => write!(
                f,
                "相位漂移 {} 采样超出允许上限 {} 采样，拒绝盲目切入",
                drift_samples, limit_samples
            ),
            Self::ConfirmationRequired {
                action,
                required_hits,
                current_hits,
            } => write!(
                f,
                "高危操作 {} 需要二次确认防误触（当前 {}/{} 次）",
                action, current_hits, required_hits
            ),
            Self::CooldownActive { remaining_ms } => {
                write!(f, "处于演出现场防抖冷却期内，剩余 {} 毫秒", remaining_ms)
            }
            Self::AuditIntegrityFailed { expected, actual } => write!(
                f,
                "现场保护审计摘要校验失败：期望 {:#018x}，实际 {:#018x}",
                expected, actual
            ),
            Self::TimeRegression {
                last_ms,
                provided_ms,
            } => write!(
                f,
                "单调时钟发生回退：上次 {} 毫秒，当前输入 {} 毫秒",
                last_ms, provided_ms
            ),
        }
    }
}

impl std::error::Error for PanicMuteError {}

fn validate_identifier_text(raw: &str, kind_label: &str) -> Result<String, PanicMuteError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PanicMuteError::InvalidIdentifier(format!(
            "{}不能为空",
            kind_label
        )));
    }
    if trimmed.len() > MAX_IDENTIFIER_LEN {
        return Err(PanicMuteError::InvalidIdentifier(format!(
            "{}长度 {} 超过上限 {}",
            kind_label,
            trimmed.len(),
            MAX_IDENTIFIER_LEN
        )));
    }
    for ch in trimmed.chars() {
        let allowed =
            ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ':' || ch == '.';
        if !allowed {
            return Err(PanicMuteError::InvalidIdentifier(format!(
                "{}包含非法字符 {}",
                kind_label, ch
            )));
        }
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StemId(String);

impl StemId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PanicMuteError> {
        Ok(Self(validate_identifier_text(raw.as_ref(), "分轨标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ZoneId(String);

impl ZoneId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PanicMuteError> {
        Ok(Self(validate_identifier_text(raw.as_ref(), "路由区标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TriggerSourceId(String);

impl TriggerSourceId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, PanicMuteError> {
        Ok(Self(validate_identifier_text(raw.as_ref(), "触发源标识")?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TriggerSourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRateHz(u32);

impl SampleRateHz {
    pub fn new(hz: u32) -> Result<Self, PanicMuteError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(PanicMuteError::InvalidParameter {
                field: "采样率".to_string(),
                detail: format!(
                    "{} Hz 超出有效范围 {}..={} Hz",
                    hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        Ok(Self(hz))
    }

    pub fn hz(self) -> u32 {
        self.0
    }

    pub fn ms_to_samples(self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        ((ms * f64::from(self.0)) / 1000.0).round() as u64
    }

    pub fn samples_to_ms(self, samples: u64) -> f64 {
        (samples as f64 * 1000.0) / f64::from(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MeterSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, PanicMuteError> {
        if numerator == 0 || numerator > 16 {
            return Err(PanicMuteError::InvalidParameter {
                field: "拍号分子".to_string(),
                detail: format!("{} 超出有效范围 1..=16", numerator),
            });
        }
        if !matches!(denominator, 2 | 4 | 8 | 16) {
            return Err(PanicMuteError::InvalidParameter {
                field: "拍号分母".to_string(),
                detail: format!("{} 必须为 2、4、8 或 16", denominator),
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beats_per_bar(self) -> u8 {
        self.numerator
    }

    pub fn beat_duration_ms(self, bpm: f64) -> f64 {
        let quarter_ms = 60_000.0 / bpm;
        quarter_ms * (4.0 / f64::from(self.denominator))
    }

    pub fn bar_duration_ms(self, bpm: f64) -> f64 {
        self.beat_duration_ms(bpm) * f64::from(self.numerator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicalClockPosition {
    pub sample_pos: u64,
    pub bar: u32,
    pub beat: u8,
    pub tick_in_beat: u16,
    pub bpm: f64,
    pub meter: MeterSignature,
}

impl MusicalClockPosition {
    pub fn new(
        sample_pos: u64,
        bar: u32,
        beat: u8,
        tick_in_beat: u16,
        bpm: f64,
        meter: MeterSignature,
    ) -> Result<Self, PanicMuteError> {
        if bar == 0 {
            return Err(PanicMuteError::InvalidParameter {
                field: "小节号".to_string(),
                detail: "小节号必须从 1 开始".to_string(),
            });
        }
        if beat == 0 || beat > meter.numerator {
            return Err(PanicMuteError::InvalidParameter {
                field: "拍号位置".to_string(),
                detail: format!("拍号 {} 超出小节拍数 1..={}", beat, meter.numerator),
            });
        }
        if tick_in_beat >= TICKS_PER_BEAT {
            return Err(PanicMuteError::InvalidParameter {
                field: "拍内刻度".to_string(),
                detail: format!("拍内刻度 {} 必须小于 {}", tick_in_beat, TICKS_PER_BEAT),
            });
        }
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(PanicMuteError::InvalidParameter {
                field: "速度".to_string(),
                detail: format!("速度必须为有限值且位于 {}..={} BPM", MIN_BPM, MAX_BPM),
            });
        }
        Ok(Self {
            sample_pos,
            bar,
            beat,
            tick_in_beat,
            bpm,
            meter,
        })
    }

    pub fn samples_per_beat(self, sample_rate: SampleRateHz) -> f64 {
        (self.meter.beat_duration_ms(self.bpm) * f64::from(sample_rate.hz())) / 1000.0
    }

    pub fn samples_per_bar(self, sample_rate: SampleRateHz) -> f64 {
        self.samples_per_beat(sample_rate) * f64::from(self.meter.numerator)
    }

    pub fn advance_samples(&mut self, delta_samples: u64, sample_rate: SampleRateHz) {
        if delta_samples == 0 {
            return;
        }
        self.sample_pos = self.sample_pos.saturating_add(delta_samples);
        let spb = self.samples_per_beat(sample_rate);
        if spb <= 0.0 {
            return;
        }
        let current_ticks_total =
            f64::from(self.tick_in_beat) + (delta_samples as f64 / spb) * f64::from(TICKS_PER_BEAT);
        let total_ticks_u64 = current_ticks_total.floor() as u64;
        let beat_advance = total_ticks_u64 / u64::from(TICKS_PER_BEAT);
        self.tick_in_beat = (total_ticks_u64 % u64::from(TICKS_PER_BEAT)) as u16;

        let zero_based_beat = u64::from(self.beat - 1).saturating_add(beat_advance);
        let beats_per_bar = u64::from(self.meter.numerator);
        let bar_advance = zero_based_beat / beats_per_bar;
        self.beat = (zero_based_beat % beats_per_bar) as u8 + 1;
        self.bar = self.bar.saturating_add(bar_advance as u32);
    }

    pub fn next_boundary(
        self,
        mode: ResyncQuantizeMode,
        sample_rate: SampleRateHz,
    ) -> Result<(u64, u32, u8), PanicMuteError> {
        let spb = self.samples_per_beat(sample_rate);
        let current_beat_progress = f64::from(self.tick_in_beat) / f64::from(TICKS_PER_BEAT);
        let remaining_in_beat = (1.0 - current_beat_progress).max(0.0);

        match mode {
            ResyncQuantizeMode::ImmediateSmooth => Ok((self.sample_pos, self.bar, self.beat)),
            ResyncQuantizeMode::NextBeat => {
                let beats_to_wait = if self.tick_in_beat == 0 {
                    1.0
                } else {
                    remaining_in_beat
                };
                let delta = (beats_to_wait * spb).round() as u64;
                let (next_bar, next_beat) = if self.beat >= self.meter.numerator {
                    (self.bar.saturating_add(1), 1)
                } else {
                    (self.bar, self.beat + 1)
                };
                Ok((self.sample_pos.saturating_add(delta), next_bar, next_beat))
            }
            ResyncQuantizeMode::NextHalfBar => {
                let half_bar_beats = (self.meter.numerator / 2).max(1);
                let current_zero_beat = self.beat - 1;
                let next_half_zero = ((current_zero_beat / half_bar_beats) + 1) * half_bar_beats;
                let (target_bar, target_beat, whole_beats_ahead) =
                    if next_half_zero >= self.meter.numerator {
                        (
                            self.bar.saturating_add(1),
                            1,
                            self.meter.numerator - current_zero_beat,
                        )
                    } else {
                        (
                            self.bar,
                            next_half_zero + 1,
                            next_half_zero - current_zero_beat,
                        )
                    };
                let exact_beats = f64::from(whole_beats_ahead) - current_beat_progress;
                let delta = (exact_beats.max(0.0) * spb).round() as u64;
                Ok((
                    self.sample_pos.saturating_add(delta),
                    target_bar,
                    target_beat,
                ))
            }
            ResyncQuantizeMode::NextBarDownbeat => {
                let remaining_whole_beats = self.meter.numerator - (self.beat - 1);
                let exact_beats = f64::from(remaining_whole_beats) - current_beat_progress;
                let delta = (exact_beats.max(0.0) * spb).round() as u64;
                Ok((
                    self.sample_pos.saturating_add(delta),
                    self.bar.saturating_add(1),
                    1,
                ))
            }
            ResyncQuantizeMode::NextSectionMarker(target_bar) => {
                if target_bar <= self.bar {
                    return Err(PanicMuteError::ResyncWindowUnavailable {
                        reason: format!(
                            "目标段落小节 {} 不晚于当前小节 {}，无法向前对齐",
                            target_bar, self.bar
                        ),
                    });
                }
                let bars_ahead = target_bar - self.bar;
                let remaining_this_bar =
                    f64::from(self.meter.numerator - (self.beat - 1)) - current_beat_progress;
                let extra_full_bars = f64::from(bars_ahead - 1) * f64::from(self.meter.numerator);
                let total_beats = remaining_this_bar + extra_full_bars;
                let delta = (total_beats.max(0.0) * spb).round() as u64;
                Ok((self.sample_pos.saturating_add(delta), target_bar, 1))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemCategory {
    ClickTrack,
    CueGuide,
    TimecodeSync,
    BackingDrums,
    BackingBass,
    BackingSynth,
    BackingVocals,
    BackingFx,
    AmbientBed,
}

impl StemCategory {
    pub fn is_stage_critical_sync(self) -> bool {
        matches!(self, Self::ClickTrack | Self::CueGuide | Self::TimecodeSync)
    }

    pub fn is_audience_backing(self) -> bool {
        matches!(
            self,
            Self::BackingDrums
                | Self::BackingBass
                | Self::BackingSynth
                | Self::BackingVocals
                | Self::BackingFx
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClickTrack => "节拍器轨",
            Self::CueGuide => "导唱提示轨",
            Self::TimecodeSync => "时间码同步轨",
            Self::BackingDrums => "伴奏鼓组轨",
            Self::BackingBass => "伴奏贝斯轨",
            Self::BackingSynth => "伴奏合成器轨",
            Self::BackingVocals => "伴奏和声轨",
            Self::BackingFx => "伴奏音效轨",
            Self::AmbientBed => "氛围救场垫音轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanicActionPolicy {
    SafeFadeMute,
    HardZeroCrossingMute,
    PreserveInEarOnly,
    PreserveAlways,
    DuckToFloorDb(f64),
}

impl PanicActionPolicy {
    pub fn validate(self) -> Result<(), PanicMuteError> {
        if let Self::DuckToFloorDb(db) = self
            && (!db.is_finite() || !(MIN_DUCK_DB..=MAX_DUCK_DB).contains(&db))
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "压低底噪电平".to_string(),
                detail: format!("必须为有限值且位于 {}..={} dB", MIN_DUCK_DB, MAX_DUCK_DB),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    EqualPowerCosine,
    LogarithmicFastDrop,
    SCurveSmooth,
}

impl FadeCurveKind {
    pub fn evaluate_fade_out(self, progress_01: f64) -> f64 {
        let p = progress_01.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - p,
            Self::EqualPowerCosine => (p * core::f64::consts::FRAC_PI_2).cos().max(0.0),
            Self::LogarithmicFastDrop => {
                let k = 6.0;
                ((1.0 - p) * k).exp_m1() / k.exp_m1()
            }
            Self::SCurveSmooth => 0.5 * (1.0 + (p * core::f64::consts::PI).cos()),
        }
    }

    pub fn evaluate_fade_in(self, progress_01: f64) -> f64 {
        let p = progress_01.clamp(0.0, 1.0);
        match self {
            Self::Linear => p,
            Self::EqualPowerCosine => (p * core::f64::consts::FRAC_PI_2).sin().clamp(0.0, 1.0),
            Self::LogarithmicFastDrop => 1.0 - Self::LogarithmicFastDrop.evaluate_fade_out(p),
            Self::SCurveSmooth => 0.5 * (1.0 - (p * core::f64::consts::PI).cos()),
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_GAIN_FLOOR {
        return -120.0;
    }
    20.0 * linear.log10()
}

pub fn find_zero_crossing_offset(samples: &[f64], max_lookahead: usize) -> usize {
    if samples.len() < 2 || max_lookahead == 0 {
        return 0;
    }
    let limit = max_lookahead.min(samples.len() - 1);
    for idx in 0..limit {
        let a = samples[idx];
        let b = samples[idx + 1];
        if !a.is_finite() || !b.is_finite() {
            return idx;
        }
        if a == 0.0 || (a > 0.0 && b <= 0.0) || (a < 0.0 && b >= 0.0) {
            return idx + 1;
        }
    }
    let mut best_idx = 0;
    let mut best_abs = samples[0].abs();
    for (idx, sample) in samples.iter().enumerate().take(limit + 1) {
        if sample.is_finite() && sample.abs() < best_abs {
            best_abs = sample.abs();
            best_idx = idx;
        }
    }
    best_idx
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingZoneConfig {
    pub zone_id: ZoneId,
    pub display_name: String,
    pub feeds_foh: bool,
    pub feeds_iem: bool,
    pub feeds_broadcast_record: bool,
    pub allow_panic_mute: bool,
}

impl RoutingZoneConfig {
    pub fn validate(&self) -> Result<(), PanicMuteError> {
        if self.display_name.trim().is_empty() {
            return Err(PanicMuteError::InvalidParameter {
                field: "路由区名称".to_string(),
                detail: "路由区显示名称不能为空".to_string(),
            });
        }
        if !self.feeds_foh && !self.feeds_iem && !self.feeds_broadcast_record {
            return Err(PanicMuteError::InvalidParameter {
                field: "路由区输出目标".to_string(),
                detail: format!("路由区 {} 至少需要启用一个输出母线", self.zone_id),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackingStemConfig {
    pub stem_id: StemId,
    pub display_name: String,
    pub category: StemCategory,
    pub zone_id: ZoneId,
    pub foh_policy: PanicActionPolicy,
    pub iem_policy: PanicActionPolicy,
    pub recovery_tier: u8,
    pub nominal_gain_db: f64,
    pub fade_out_ms_override: Option<f64>,
    pub fade_in_ms_override: Option<f64>,
    pub allow_selective_recovery: bool,
}

impl BackingStemConfig {
    pub fn validate(&self) -> Result<(), PanicMuteError> {
        if self.display_name.trim().is_empty() {
            return Err(PanicMuteError::InvalidParameter {
                field: "分轨名称".to_string(),
                detail: format!("分轨 {} 显示名称不能为空", self.stem_id),
            });
        }
        self.foh_policy.validate()?;
        self.iem_policy.validate()?;
        if !self.nominal_gain_db.is_finite()
            || !(MIN_NOMINAL_DB..=MAX_NOMINAL_DB).contains(&self.nominal_gain_db)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "标称增益".to_string(),
                detail: format!(
                    "分轨 {} 标称增益必须位于 {}..={} dB",
                    self.stem_id, MIN_NOMINAL_DB, MAX_NOMINAL_DB
                ),
            });
        }
        if let Some(ms) = self.fade_out_ms_override
            && (!ms.is_finite() || !(MIN_FADE_OUT_MS..=MAX_FADE_OUT_MS).contains(&ms))
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "分轨淡出时长".to_string(),
                detail: format!(
                    "分轨 {} 淡出时长必须位于 {}..={} 毫秒",
                    self.stem_id, MIN_FADE_OUT_MS, MAX_FADE_OUT_MS
                ),
            });
        }
        if let Some(ms) = self.fade_in_ms_override
            && (!ms.is_finite() || !(MIN_FADE_IN_MS..=MAX_FADE_IN_MS).contains(&ms))
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "分轨淡入时长".to_string(),
                detail: format!(
                    "分轨 {} 淡入时长必须位于 {}..={} 毫秒",
                    self.stem_id, MIN_FADE_IN_MS, MAX_FADE_IN_MS
                ),
            });
        }
        Ok(())
    }

    pub fn nominal_linear_gain(&self) -> f64 {
        db_to_linear(self.nominal_gain_db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicTriggerKind {
    OperatorHotKey,
    FootswitchMidiCc,
    OscRemoteEmergency,
    AudioDropoutWatchdog,
    DcOffsetOrClipDetector,
    ClockDesyncWatchdog,
    HardwareInterfaceFault,
}

impl PanicTriggerKind {
    pub fn is_automated_watchdog(self) -> bool {
        matches!(
            self,
            Self::AudioDropoutWatchdog
                | Self::DcOffsetOrClipDetector
                | Self::ClockDesyncWatchdog
                | Self::HardwareInterfaceFault
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OperatorHotKey => "控台快捷键",
            Self::FootswitchMidiCc => "脚踏板控制信号",
            Self::OscRemoteEmergency => "远程紧急指令",
            Self::AudioDropoutWatchdog => "音频断流看门狗",
            Self::DcOffsetOrClipDetector => "直流偏移与削波保护",
            Self::ClockDesyncWatchdog => "主时钟失步看门狗",
            Self::HardwareInterfaceFault => "硬件音频接口故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanicSeverity {
    SoftHold,
    EmergencyMute,
    TotalStageKill,
}

impl PanicSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoftHold => "软保护静音",
            Self::EmergencyMute => "紧急安全淡出静音",
            Self::TotalStageKill => "全场总断锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResyncQuantizeMode {
    ImmediateSmooth,
    NextBeat,
    NextHalfBar,
    NextBarDownbeat,
    NextSectionMarker(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStage {
    Armed,
    FadingOut,
    PanicMuted,
    ResyncQueued,
    FadingIn,
    StageLocked,
}

impl RecoveryStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Armed => "正常演出待命",
            Self::FadingOut => "安全淡出中",
            Self::PanicMuted => "已安全静音并跟踪时间轴",
            Self::ResyncQueued => "已排队等待重同步切入",
            Self::FadingIn => "重同步淡入恢复中",
            Self::StageLocked => "全场故障锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageProtectionPolicy {
    pub sample_rate: SampleRateHz,
    pub default_fade_out_ms: f64,
    pub emergency_fade_out_ms: f64,
    pub default_fade_in_ms: f64,
    pub fade_out_curve: FadeCurveKind,
    pub fade_in_curve: FadeCurveKind,
    pub zero_crossing_max_delay_ms: f64,
    pub trigger_debounce_ms: u64,
    pub rearm_cooldown_ms: u64,
    pub total_kill_requires_double_hit: bool,
    pub double_hit_window_ms: u64,
    pub keep_timeline_running_on_panic: bool,
    pub protect_click_and_cue_on_panic: bool,
    pub max_allowed_phase_drift_ms: f64,
    pub ambient_bed_fallback_enabled: bool,
    pub ambient_bed_duck_db: f64,
}

impl StageProtectionPolicy {
    pub fn arena_tour_preset(sample_rate: SampleRateHz) -> Self {
        Self {
            sample_rate,
            default_fade_out_ms: 18.0,
            emergency_fade_out_ms: 6.0,
            default_fade_in_ms: 120.0,
            fade_out_curve: FadeCurveKind::EqualPowerCosine,
            fade_in_curve: FadeCurveKind::SCurveSmooth,
            zero_crossing_max_delay_ms: 2.5,
            trigger_debounce_ms: 250,
            rearm_cooldown_ms: 800,
            total_kill_requires_double_hit: true,
            double_hit_window_ms: 1_500,
            keep_timeline_running_on_panic: true,
            protect_click_and_cue_on_panic: true,
            max_allowed_phase_drift_ms: 4.0,
            ambient_bed_fallback_enabled: true,
            ambient_bed_duck_db: -18.0,
        }
    }

    pub fn club_live_preset(sample_rate: SampleRateHz) -> Self {
        Self {
            sample_rate,
            default_fade_out_ms: 12.0,
            emergency_fade_out_ms: 4.0,
            default_fade_in_ms: 80.0,
            fade_out_curve: FadeCurveKind::EqualPowerCosine,
            fade_in_curve: FadeCurveKind::EqualPowerCosine,
            zero_crossing_max_delay_ms: 2.0,
            trigger_debounce_ms: 180,
            rearm_cooldown_ms: 500,
            total_kill_requires_double_hit: true,
            double_hit_window_ms: 1_200,
            keep_timeline_running_on_panic: true,
            protect_click_and_cue_on_panic: true,
            max_allowed_phase_drift_ms: 6.0,
            ambient_bed_fallback_enabled: true,
            ambient_bed_duck_db: -22.0,
        }
    }

    pub fn broadcast_strict_preset(sample_rate: SampleRateHz) -> Self {
        Self {
            sample_rate,
            default_fade_out_ms: 25.0,
            emergency_fade_out_ms: 8.0,
            default_fade_in_ms: 180.0,
            fade_out_curve: FadeCurveKind::SCurveSmooth,
            fade_in_curve: FadeCurveKind::SCurveSmooth,
            zero_crossing_max_delay_ms: 3.0,
            trigger_debounce_ms: 300,
            rearm_cooldown_ms: 1_000,
            total_kill_requires_double_hit: true,
            double_hit_window_ms: 2_000,
            keep_timeline_running_on_panic: true,
            protect_click_and_cue_on_panic: true,
            max_allowed_phase_drift_ms: 1.5,
            ambient_bed_fallback_enabled: false,
            ambient_bed_duck_db: -24.0,
        }
    }

    pub fn validate(&self) -> Result<(), PanicMuteError> {
        if !self.default_fade_out_ms.is_finite()
            || !(MIN_FADE_OUT_MS..=MAX_FADE_OUT_MS).contains(&self.default_fade_out_ms)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "默认淡出时长".to_string(),
                detail: format!("必须位于 {}..={} 毫秒", MIN_FADE_OUT_MS, MAX_FADE_OUT_MS),
            });
        }
        if !self.emergency_fade_out_ms.is_finite()
            || !(MIN_FADE_OUT_MS..=self.default_fade_out_ms).contains(&self.emergency_fade_out_ms)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "紧急淡出时长".to_string(),
                detail: format!(
                    "必须位于 {}..={} 毫秒且不大于默认淡出时长",
                    MIN_FADE_OUT_MS, self.default_fade_out_ms
                ),
            });
        }
        if !self.default_fade_in_ms.is_finite()
            || !(MIN_FADE_IN_MS..=MAX_FADE_IN_MS).contains(&self.default_fade_in_ms)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "默认淡入时长".to_string(),
                detail: format!("必须位于 {}..={} 毫秒", MIN_FADE_IN_MS, MAX_FADE_IN_MS),
            });
        }
        if !self.zero_crossing_max_delay_ms.is_finite()
            || !(0.0..=MAX_ZERO_CROSS_MS).contains(&self.zero_crossing_max_delay_ms)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "过零捕捉最大延迟".to_string(),
                detail: format!("必须位于 0.0..={} 毫秒", MAX_ZERO_CROSS_MS),
            });
        }
        if self.total_kill_requires_double_hit && self.double_hit_window_ms < 200 {
            return Err(PanicMuteError::InvalidParameter {
                field: "双击确认窗口".to_string(),
                detail: "启用双确认防误触时窗口不得小于 200 毫秒".to_string(),
            });
        }
        if !self.max_allowed_phase_drift_ms.is_finite()
            || self.max_allowed_phase_drift_ms <= 0.0
            || self.max_allowed_phase_drift_ms > 50.0
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "最大允许相位漂移".to_string(),
                detail: "必须大于 0 且不超过 50 毫秒".to_string(),
            });
        }
        if !self.ambient_bed_duck_db.is_finite()
            || !(MIN_DUCK_DB..=MAX_DUCK_DB).contains(&self.ambient_bed_duck_db)
        {
            return Err(PanicMuteError::InvalidParameter {
                field: "氛围垫音压低电平".to_string(),
                detail: format!("必须位于 {}..={} dB", MIN_DUCK_DB, MAX_DUCK_DB),
            });
        }
        Ok(())
    }

    pub fn max_phase_drift_samples(&self) -> i64 {
        self.sample_rate
            .ms_to_samples(self.max_allowed_phase_drift_ms) as i64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainRampState {
    pub current_gain: f64,
    pub start_gain: f64,
    pub target_gain: f64,
    pub elapsed_samples: u64,
    pub duration_samples: u64,
    pub curve: FadeCurveKind,
    pub is_fade_in: bool,
    pub delay_samples: u64,
}

impl GainRampState {
    pub fn steady(gain: f64) -> Self {
        let clamped = gain.max(0.0);
        Self {
            current_gain: clamped,
            start_gain: clamped,
            target_gain: clamped,
            elapsed_samples: 0,
            duration_samples: 0,
            curve: FadeCurveKind::EqualPowerCosine,
            is_fade_in: false,
            delay_samples: 0,
        }
    }

    pub fn start_ramp(
        &mut self,
        target_gain: f64,
        duration_samples: u64,
        delay_samples: u64,
        curve: FadeCurveKind,
        is_fade_in: bool,
    ) {
        self.start_gain = self.current_gain;
        self.target_gain = target_gain.max(0.0);
        self.elapsed_samples = 0;
        self.duration_samples = duration_samples;
        self.delay_samples = delay_samples;
        self.curve = curve;
        self.is_fade_in = is_fade_in;
        if duration_samples == 0 && delay_samples == 0 {
            self.current_gain = self.target_gain;
        }
    }

    pub fn is_active(&self) -> bool {
        self.delay_samples > 0
            || (self.duration_samples > 0 && self.elapsed_samples < self.duration_samples)
    }

    pub fn next_sample_gain(&mut self) -> f64 {
        if self.delay_samples > 0 {
            self.delay_samples -= 1;
            return self.current_gain;
        }
        if self.duration_samples == 0 || self.elapsed_samples >= self.duration_samples {
            self.current_gain = self.target_gain;
            return self.current_gain;
        }
        self.elapsed_samples += 1;
        let progress = self.elapsed_samples as f64 / self.duration_samples as f64;
        let weight = if self.is_fade_in {
            self.curve.evaluate_fade_in(progress)
        } else {
            1.0 - self.curve.evaluate_fade_out(progress)
        };
        self.current_gain = self.start_gain + (self.target_gain - self.start_gain) * weight;
        if self.elapsed_samples >= self.duration_samples {
            self.current_gain = self.target_gain;
        }
        self.current_gain
    }

    pub fn advance_samples(&mut self, delta: u64) {
        if delta == 0 {
            return;
        }
        let mut remaining = delta;
        if self.delay_samples > 0 {
            let consumed = remaining.min(self.delay_samples);
            self.delay_samples -= consumed;
            remaining -= consumed;
        }
        if remaining == 0 {
            return;
        }
        if self.duration_samples == 0 {
            self.current_gain = self.target_gain;
            return;
        }
        self.elapsed_samples = self
            .elapsed_samples
            .saturating_add(remaining)
            .min(self.duration_samples);
        let progress = self.elapsed_samples as f64 / self.duration_samples as f64;
        let weight = if self.is_fade_in {
            self.curve.evaluate_fade_in(progress)
        } else {
            1.0 - self.curve.evaluate_fade_out(progress)
        };
        self.current_gain = self.start_gain + (self.target_gain - self.start_gain) * weight;
        if self.elapsed_samples >= self.duration_samples {
            self.current_gain = self.target_gain;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemRuntimeState {
    pub foh_ramp: GainRampState,
    pub iem_ramp: GainRampState,
    pub panic_muted_foh: bool,
    pub panic_muted_iem: bool,
    pub preserved_by_guardrail: bool,
    pub zero_crossing_snap_samples: u64,
    pub dc_anomaly_blocks: u64,
    pub clip_events: u64,
}

impl StemRuntimeState {
    pub fn from_config(config: &BackingStemConfig) -> Self {
        let nominal = config.nominal_linear_gain();
        Self {
            foh_ramp: GainRampState::steady(nominal),
            iem_ramp: GainRampState::steady(nominal),
            panic_muted_foh: false,
            panic_muted_iem: false,
            preserved_by_guardrail: false,
            zero_crossing_snap_samples: 0,
            dc_anomaly_blocks: 0,
            clip_events: 0,
        }
    }

    pub fn is_fading(&self) -> bool {
        self.foh_ramp.is_active() || self.iem_ramp.is_active()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemRecoverySchedule {
    pub stem_id: StemId,
    pub entry_sample: u64,
    pub fade_in_samples: u64,
    pub target_foh_gain: f64,
    pub target_iem_gain: f64,
    pub curve: FadeCurveKind,
    pub recovery_tier: u8,
    pub applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResyncPlan {
    pub target_entry_sample: u64,
    pub target_bar: u32,
    pub target_beat: u8,
    pub wait_ms: f64,
    pub phase_drift_samples: i64,
    pub quantize_mode: ResyncQuantizeMode,
    pub stem_schedules: BTreeMap<StemId, StemRecoverySchedule>,
    pub ambient_bed_restore_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanicTriggerOutcome {
    pub new_stage: RecoveryStage,
    pub severity: PanicSeverity,
    pub muted_foh_stems: BTreeSet<StemId>,
    pub muted_iem_stems: BTreeSet<StemId>,
    pub preserved_sync_stems: BTreeSet<StemId>,
    pub ambient_fallback_stems: BTreeSet<StemId>,
    pub applied_fade_out_ms: f64,
    pub zero_crossing_offset_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineStepReport {
    pub stage_before: RecoveryStage,
    pub stage_after: RecoveryStage,
    pub current_sample_pos: u64,
    pub current_bar: u32,
    pub current_beat: u8,
    pub activated_recovery_stems: BTreeSet<StemId>,
    pub timeline_frozen: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockRenderMetrics {
    pub stem_id: StemId,
    pub frames_processed: usize,
    pub foh_peak_abs: f64,
    pub iem_peak_abs: f64,
    pub dc_offset_detected: bool,
    pub sanitized_non_finite_samples: usize,
    pub clip_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicAuditKind {
    ZoneRegistered,
    StemRegistered,
    SectionMarkerRegistered,
    PanicConfirmationPending,
    PanicTriggered,
    ResyncScheduled,
    ResyncCancelled,
    ResyncStemActivated,
    RecoveryCompleted,
    StageUnlocked,
    GuardrailPreservedSync,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanicAuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub sample_pos: u64,
    pub kind: PanicAuditKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageHealthSnapshot {
    pub stage: RecoveryStage,
    pub current_sample_pos: u64,
    pub current_bar: u32,
    pub current_beat: u8,
    pub total_stems: usize,
    pub muted_foh_count: usize,
    pub muted_iem_count: usize,
    pub preserved_sync_count: usize,
    pub active_ramps_count: usize,
    pub has_pending_resync: bool,
    pub total_audit_events: usize,
    pub audit_digest: u64,
}

#[derive(Debug, Clone)]
pub struct BackingTrackPanicEngine {
    policy: StageProtectionPolicy,
    zones: BTreeMap<ZoneId, RoutingZoneConfig>,
    stems: BTreeMap<StemId, BackingStemConfig>,
    runtime: BTreeMap<StemId, StemRuntimeState>,
    section_markers: BTreeMap<u32, String>,
    stage: RecoveryStage,
    clock: MusicalClockPosition,
    last_event_ms: u64,
    last_panic_ms: Option<u64>,
    last_severity: Option<PanicSeverity>,
    pending_confirmations: BTreeMap<TriggerSourceId, (u64, u8)>,
    active_resync_plan: Option<ResyncPlan>,
    audit_log: Vec<PanicAuditEvent>,
}

impl BackingTrackPanicEngine {
    pub fn new(
        policy: StageProtectionPolicy,
        initial_clock: MusicalClockPosition,
    ) -> Result<Self, PanicMuteError> {
        policy.validate()?;
        Ok(Self {
            policy,
            zones: BTreeMap::new(),
            stems: BTreeMap::new(),
            runtime: BTreeMap::new(),
            section_markers: BTreeMap::new(),
            stage: RecoveryStage::Armed,
            clock: initial_clock,
            last_event_ms: 0,
            last_panic_ms: None,
            last_severity: None,
            pending_confirmations: BTreeMap::new(),
            active_resync_plan: None,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &StageProtectionPolicy {
        &self.policy
    }

    pub fn stage(&self) -> RecoveryStage {
        self.stage
    }

    pub fn clock(&self) -> MusicalClockPosition {
        self.clock
    }

    pub fn active_resync_plan(&self) -> Option<&ResyncPlan> {
        self.active_resync_plan.as_ref()
    }

    pub fn audit_log(&self) -> &[PanicAuditEvent] {
        &self.audit_log
    }

    pub fn stem_runtime(&self, stem_id: &StemId) -> Option<&StemRuntimeState> {
        self.runtime.get(stem_id)
    }

    pub fn register_zone(&mut self, zone: RoutingZoneConfig) -> Result<(), PanicMuteError> {
        zone.validate()?;
        if self.zones.contains_key(&zone.zone_id) {
            return Err(PanicMuteError::DuplicateZone(zone.zone_id.to_string()));
        }
        let zone_id = zone.zone_id.clone();
        let name = zone.display_name.clone();
        self.zones.insert(zone_id.clone(), zone);
        self.push_audit(
            self.last_event_ms,
            PanicAuditKind::ZoneRegistered,
            format!("注册路由保护区 {}（{}）", zone_id, name),
        );
        Ok(())
    }

    pub fn register_stem(&mut self, stem: BackingStemConfig) -> Result<(), PanicMuteError> {
        stem.validate()?;
        if !self.zones.contains_key(&stem.zone_id) {
            return Err(PanicMuteError::ZoneNotFound(stem.zone_id.to_string()));
        }
        if self.stems.contains_key(&stem.stem_id) {
            return Err(PanicMuteError::DuplicateStem(stem.stem_id.to_string()));
        }
        let stem_id = stem.stem_id.clone();
        let category_label = stem.category.label_zh();
        let runtime_state = StemRuntimeState::from_config(&stem);
        self.stems.insert(stem_id.clone(), stem);
        self.runtime.insert(stem_id.clone(), runtime_state);
        self.push_audit(
            self.last_event_ms,
            PanicAuditKind::StemRegistered,
            format!("注册分轨 {}（{}）", stem_id, category_label),
        );
        Ok(())
    }

    pub fn register_section_marker(
        &mut self,
        bar: u32,
        label: impl Into<String>,
    ) -> Result<(), PanicMuteError> {
        if bar == 0 {
            return Err(PanicMuteError::InvalidParameter {
                field: "段落小节号".to_string(),
                detail: "段落小节号必须大于 0".to_string(),
            });
        }
        let title = label.into();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(PanicMuteError::InvalidParameter {
                field: "段落名称".to_string(),
                detail: "段落标记名称不能为空".to_string(),
            });
        }
        self.section_markers.insert(bar, trimmed.to_string());
        self.push_audit(
            self.last_event_ms,
            PanicAuditKind::SectionMarkerRegistered,
            format!("登记演出段落标记：第 {} 小节 {}", bar, trimmed),
        );
        Ok(())
    }

    fn verify_monotonic_time(&mut self, now_ms: u64) -> Result<(), PanicMuteError> {
        if now_ms < self.last_event_ms {
            return Err(PanicMuteError::TimeRegression {
                last_ms: self.last_event_ms,
                provided_ms: now_ms,
            });
        }
        self.last_event_ms = now_ms;
        Ok(())
    }

    fn push_audit(&mut self, timestamp_ms: u64, kind: PanicAuditKind, detail: String) {
        let seq = (self.audit_log.len() as u64) + 1;
        self.audit_log.push(PanicAuditEvent {
            seq,
            timestamp_ms,
            sample_pos: self.clock.sample_pos,
            kind,
            detail,
        });
    }

    pub fn trigger_panic(
        &mut self,
        source: TriggerSourceId,
        kind: PanicTriggerKind,
        severity: PanicSeverity,
        now_ms: u64,
        lookahead_samples: Option<&[f64]>,
    ) -> Result<PanicTriggerOutcome, PanicMuteError> {
        self.verify_monotonic_time(now_ms)?;

        if self.stems.is_empty() {
            return Err(PanicMuteError::GuardrailBlocked {
                reason: "尚未注册任何伴奏分轨，无法执行紧急静音".to_string(),
            });
        }

        if let Some(prev_panic_ms) = self.last_panic_ms {
            let elapsed = now_ms.saturating_sub(prev_panic_ms);
            let is_escalating = self.last_severity.is_some_and(|prev| severity > prev);
            if elapsed < self.policy.trigger_debounce_ms
                && !is_escalating
                && !kind.is_automated_watchdog()
            {
                return Err(PanicMuteError::CooldownActive {
                    remaining_ms: self.policy.trigger_debounce_ms - elapsed,
                });
            }
        }

        if severity == PanicSeverity::TotalStageKill
            && self.policy.total_kill_requires_double_hit
            && !kind.is_automated_watchdog()
        {
            let entry = self.pending_confirmations.get(&source).copied();
            let valid_prev = entry
                .filter(|(ts, _)| now_ms.saturating_sub(*ts) <= self.policy.double_hit_window_ms);
            match valid_prev {
                Some((_, hits)) if hits >= 1 => {
                    self.pending_confirmations.remove(&source);
                }
                _ => {
                    self.pending_confirmations
                        .insert(source.clone(), (now_ms, 1));
                    self.push_audit(
                        now_ms,
                        PanicAuditKind::PanicConfirmationPending,
                        format!("触发源 {} 请求全场总断，等待窗口内二次确认", source),
                    );
                    return Err(PanicMuteError::ConfirmationRequired {
                        action: severity.label_zh().to_string(),
                        required_hits: 2,
                        current_hits: 1,
                    });
                }
            }
        }

        let max_zc_samples =
            self.policy
                .sample_rate
                .ms_to_samples(self.policy.zero_crossing_max_delay_ms) as usize;
        let zc_offset = match lookahead_samples {
            Some(buf) => find_zero_crossing_offset(buf, max_zc_samples),
            None => 0,
        };

        let base_fade_ms = match severity {
            PanicSeverity::SoftHold => self.policy.default_fade_out_ms,
            PanicSeverity::EmergencyMute | PanicSeverity::TotalStageKill => {
                self.policy.emergency_fade_out_ms
            }
        };

        let mut muted_foh_stems = BTreeSet::new();
        let mut muted_iem_stems = BTreeSet::new();
        let mut preserved_sync_stems = BTreeSet::new();
        let mut ambient_fallback_stems = BTreeSet::new();

        for (stem_id, cfg) in &self.stems {
            let Some(zone) = self.zones.get(&cfg.zone_id) else {
                continue;
            };
            let Some(rt) = self.runtime.get_mut(stem_id) else {
                continue;
            };

            let effective_fade_ms = match cfg.fade_out_ms_override {
                Some(ms) => ms,
                None => base_fade_ms,
            };
            let effective_fade_samples = self
                .policy
                .sample_rate
                .ms_to_samples(effective_fade_ms)
                .max(1);
            let curve = match severity {
                PanicSeverity::SoftHold => self.policy.fade_out_curve,
                PanicSeverity::EmergencyMute => FadeCurveKind::EqualPowerCosine,
                PanicSeverity::TotalStageKill => FadeCurveKind::LogarithmicFastDrop,
            };

            let sync_protected = self.policy.protect_click_and_cue_on_panic
                && cfg.category.is_stage_critical_sync()
                && severity != PanicSeverity::TotalStageKill;

            if !zone.allow_panic_mute && severity != PanicSeverity::TotalStageKill {
                rt.preserved_by_guardrail = true;
                preserved_sync_stems.insert(stem_id.clone());
                continue;
            }

            if sync_protected {
                rt.preserved_by_guardrail = true;
                rt.panic_muted_foh = false;
                rt.panic_muted_iem = false;
                preserved_sync_stems.insert(stem_id.clone());
                continue;
            }

            if cfg.category == StemCategory::AmbientBed
                && self.policy.ambient_bed_fallback_enabled
                && severity != PanicSeverity::TotalStageKill
            {
                let floor_gain = db_to_linear(self.policy.ambient_bed_duck_db);
                rt.foh_ramp.start_ramp(
                    floor_gain,
                    effective_fade_samples,
                    zc_offset as u64,
                    FadeCurveKind::SCurveSmooth,
                    floor_gain > rt.foh_ramp.current_gain,
                );
                rt.panic_muted_foh = false;
                rt.preserved_by_guardrail = true;
                ambient_fallback_stems.insert(stem_id.clone());
                continue;
            }

            if zone.feeds_foh {
                let (foh_target, foh_muted, foh_dur) = match (severity, cfg.foh_policy) {
                    (PanicSeverity::TotalStageKill, _) => (0.0, true, effective_fade_samples),
                    (_, PanicActionPolicy::PreserveAlways) => (cfg.nominal_linear_gain(), false, 0),
                    (_, PanicActionPolicy::DuckToFloorDb(db)) => {
                        (db_to_linear(db), false, effective_fade_samples)
                    }
                    (_, PanicActionPolicy::HardZeroCrossingMute) => {
                        let fast_samples = self.policy.sample_rate.ms_to_samples(2.0).max(1);
                        (0.0, true, fast_samples)
                    }
                    (_, PanicActionPolicy::SafeFadeMute | PanicActionPolicy::PreserveInEarOnly) => {
                        (0.0, true, effective_fade_samples)
                    }
                };
                if foh_muted {
                    rt.foh_ramp
                        .start_ramp(foh_target, foh_dur, zc_offset as u64, curve, false);
                    rt.panic_muted_foh = true;
                    rt.zero_crossing_snap_samples = zc_offset as u64;
                    muted_foh_stems.insert(stem_id.clone());
                } else if foh_dur > 0 {
                    rt.foh_ramp
                        .start_ramp(foh_target, foh_dur, zc_offset as u64, curve, false);
                    rt.panic_muted_foh = false;
                }
            }

            if zone.feeds_iem {
                let (iem_target, iem_muted) = match (severity, cfg.iem_policy) {
                    (PanicSeverity::TotalStageKill, _) => (0.0, true),
                    (
                        _,
                        PanicActionPolicy::PreserveAlways | PanicActionPolicy::PreserveInEarOnly,
                    ) => (cfg.nominal_linear_gain(), false),
                    (_, PanicActionPolicy::DuckToFloorDb(db)) => (db_to_linear(db), false),
                    (
                        _,
                        PanicActionPolicy::SafeFadeMute | PanicActionPolicy::HardZeroCrossingMute,
                    ) => (0.0, true),
                };
                if iem_muted {
                    rt.iem_ramp.start_ramp(
                        iem_target,
                        effective_fade_samples,
                        zc_offset as u64,
                        curve,
                        false,
                    );
                    rt.panic_muted_iem = true;
                    muted_iem_stems.insert(stem_id.clone());
                } else if (iem_target - rt.iem_ramp.current_gain).abs() > SILENCE_GAIN_FLOOR {
                    rt.iem_ramp.start_ramp(
                        iem_target,
                        effective_fade_samples,
                        zc_offset as u64,
                        curve,
                        false,
                    );
                    rt.panic_muted_iem = false;
                }
            }
        }

        self.active_resync_plan = None;
        self.last_panic_ms = Some(now_ms);
        self.last_severity = Some(severity);
        self.stage = match severity {
            PanicSeverity::TotalStageKill => RecoveryStage::StageLocked,
            PanicSeverity::SoftHold | PanicSeverity::EmergencyMute => RecoveryStage::FadingOut,
        };

        if !preserved_sync_stems.is_empty() {
            self.push_audit(
                now_ms,
                PanicAuditKind::GuardrailPreservedSync,
                format!(
                    "演出现场保护联锁保留 {} 条同步与提示分轨持续输出",
                    preserved_sync_stems.len()
                ),
            );
        }
        self.push_audit(
            now_ms,
            PanicAuditKind::PanicTriggered,
            format!(
                "由 {}（{}）触发 {}，淡出 {} 毫秒，FOH 静音 {} 轨，IEM 静音 {} 轨",
                source,
                kind.label_zh(),
                severity.label_zh(),
                base_fade_ms,
                muted_foh_stems.len(),
                muted_iem_stems.len()
            ),
        );

        Ok(PanicTriggerOutcome {
            new_stage: self.stage,
            severity,
            muted_foh_stems,
            muted_iem_stems,
            preserved_sync_stems,
            ambient_fallback_stems,
            applied_fade_out_ms: base_fade_ms,
            zero_crossing_offset_samples: zc_offset,
        })
    }

    pub fn unlock_stage_lock(
        &mut self,
        operator: TriggerSourceId,
        now_ms: u64,
    ) -> Result<(), PanicMuteError> {
        self.verify_monotonic_time(now_ms)?;
        if self.stage != RecoveryStage::StageLocked {
            return Err(PanicMuteError::InvalidTransition {
                from: self.stage.label_zh().to_string(),
                to: RecoveryStage::PanicMuted.label_zh().to_string(),
                reason: "仅全场故障锁定状态支持显式解锁".to_string(),
            });
        }
        if let Some(prev_panic_ms) = self.last_panic_ms {
            let elapsed = now_ms.saturating_sub(prev_panic_ms);
            if elapsed < self.policy.rearm_cooldown_ms {
                return Err(PanicMuteError::CooldownActive {
                    remaining_ms: self.policy.rearm_cooldown_ms - elapsed,
                });
            }
        }
        self.stage = RecoveryStage::PanicMuted;
        self.push_audit(
            now_ms,
            PanicAuditKind::StageUnlocked,
            format!(
                "操作员 {} 已解除全场故障锁定，进入安全静音待恢复状态",
                operator
            ),
        );
        Ok(())
    }

    pub fn schedule_resync_recovery(
        &mut self,
        mode: ResyncQuantizeMode,
        stagger_ms_per_tier: f64,
        phase_drift_samples: i64,
        now_ms: u64,
        selected_stems: Option<&BTreeSet<StemId>>,
    ) -> Result<ResyncPlan, PanicMuteError> {
        self.verify_monotonic_time(now_ms)?;

        if self.stage == RecoveryStage::StageLocked {
            return Err(PanicMuteError::GuardrailBlocked {
                reason: "系统处于全场故障锁定状态，必须先人工核查并解除锁定后才可重同步切入"
                    .to_string(),
            });
        }
        if !matches!(
            self.stage,
            RecoveryStage::PanicMuted | RecoveryStage::FadingOut | RecoveryStage::ResyncQueued
        ) {
            return Err(PanicMuteError::InvalidTransition {
                from: self.stage.label_zh().to_string(),
                to: RecoveryStage::ResyncQueued.label_zh().to_string(),
                reason: "当前不处于安全静音或淡出状态，无需排队重同步切入".to_string(),
            });
        }
        if !stagger_ms_per_tier.is_finite() || !(0.0..=2_000.0).contains(&stagger_ms_per_tier) {
            return Err(PanicMuteError::InvalidParameter {
                field: "分层错峰间隔".to_string(),
                detail: "错峰间隔必须为有限值且位于 0..=2000 毫秒".to_string(),
            });
        }

        if let Some(prev_panic_ms) = self.last_panic_ms {
            let elapsed = now_ms.saturating_sub(prev_panic_ms);
            if elapsed < self.policy.rearm_cooldown_ms {
                return Err(PanicMuteError::CooldownActive {
                    remaining_ms: self.policy.rearm_cooldown_ms - elapsed,
                });
            }
        }

        let max_drift = self.policy.max_phase_drift_samples();
        if phase_drift_samples.abs() > max_drift {
            return Err(PanicMuteError::LatencyDriftExceeded {
                drift_samples: phase_drift_samples,
                limit_samples: max_drift,
            });
        }

        if let ResyncQuantizeMode::NextSectionMarker(target_bar) = mode
            && !self.section_markers.contains_key(&target_bar)
        {
            return Err(PanicMuteError::ResyncWindowUnavailable {
                reason: format!("第 {} 小节未登记演出段落标记", target_bar),
            });
        }

        let (entry_sample, target_bar, target_beat) =
            self.clock.next_boundary(mode, self.policy.sample_rate)?;
        let wait_samples = entry_sample.saturating_sub(self.clock.sample_pos);
        let wait_ms = self.policy.sample_rate.samples_to_ms(wait_samples);

        if let Some(selected) = selected_stems {
            for id in selected {
                let Some(cfg) = self.stems.get(id) else {
                    return Err(PanicMuteError::StemNotFound(id.to_string()));
                };
                if !cfg.allow_selective_recovery {
                    return Err(PanicMuteError::GuardrailBlocked {
                        reason: format!("分轨 {} 不允许单独选择性恢复，须随全组同步切入", id),
                    });
                }
            }
        }

        let mut stem_schedules = BTreeMap::new();
        for (stem_id, cfg) in &self.stems {
            if let Some(selected) = selected_stems
                && !selected.contains(stem_id)
            {
                continue;
            }
            let Some(rt) = self.runtime.get(stem_id) else {
                continue;
            };
            let needs_restore = rt.panic_muted_foh
                || rt.panic_muted_iem
                || (cfg.category == StemCategory::AmbientBed
                    && (rt.foh_ramp.current_gain - cfg.nominal_linear_gain()).abs()
                        > SILENCE_GAIN_FLOOR);
            if !needs_restore {
                continue;
            }

            let tier_delay_ms = f64::from(cfg.recovery_tier) * stagger_ms_per_tier;
            let tier_delay_samples = self.policy.sample_rate.ms_to_samples(tier_delay_ms);
            let fade_in_ms = match cfg.fade_in_ms_override {
                Some(ms) => ms,
                None => self.policy.default_fade_in_ms,
            };
            let fade_in_samples = self.policy.sample_rate.ms_to_samples(fade_in_ms).max(1);
            let nominal = cfg.nominal_linear_gain();

            stem_schedules.insert(
                stem_id.clone(),
                StemRecoverySchedule {
                    stem_id: stem_id.clone(),
                    entry_sample: entry_sample.saturating_add(tier_delay_samples),
                    fade_in_samples,
                    target_foh_gain: nominal,
                    target_iem_gain: nominal,
                    curve: self.policy.fade_in_curve,
                    recovery_tier: cfg.recovery_tier,
                    applied: false,
                },
            );
        }

        if stem_schedules.is_empty() {
            return Err(PanicMuteError::ResyncWindowUnavailable {
                reason: "当前没有处于静音或压低状态的分轨需要恢复".to_string(),
            });
        }

        let plan = ResyncPlan {
            target_entry_sample: entry_sample,
            target_bar,
            target_beat,
            wait_ms,
            phase_drift_samples,
            quantize_mode: mode,
            stem_schedules,
            ambient_bed_restore_ms: self.policy.default_fade_in_ms,
        };

        self.active_resync_plan = Some(plan.clone());
        self.stage = RecoveryStage::ResyncQueued;
        self.push_audit(
            now_ms,
            PanicAuditKind::ResyncScheduled,
            format!(
                "已规划重同步切入：目标第 {} 小节第 {} 拍（等待 {:.1} 毫秒），共 {} 轨待恢复",
                target_bar,
                target_beat,
                wait_ms,
                plan.stem_schedules.len()
            ),
        );
        Ok(plan)
    }

    pub fn cancel_resync_recovery(&mut self, now_ms: u64) -> Result<(), PanicMuteError> {
        self.verify_monotonic_time(now_ms)?;
        if self.stage != RecoveryStage::ResyncQueued {
            return Err(PanicMuteError::InvalidTransition {
                from: self.stage.label_zh().to_string(),
                to: RecoveryStage::PanicMuted.label_zh().to_string(),
                reason: "当前没有已排队的重同步切入计划可取消".to_string(),
            });
        }
        self.active_resync_plan = None;
        self.stage = RecoveryStage::PanicMuted;
        self.push_audit(
            now_ms,
            PanicAuditKind::ResyncCancelled,
            "已取消排队中的重同步切入计划，维持安全静音状态".to_string(),
        );
        Ok(())
    }

    pub fn advance_timeline(
        &mut self,
        delta_samples: u64,
        now_ms: u64,
    ) -> Result<TimelineStepReport, PanicMuteError> {
        self.verify_monotonic_time(now_ms)?;
        let stage_before = self.stage;
        let timeline_frozen = !self.policy.keep_timeline_running_on_panic
            && matches!(
                self.stage,
                RecoveryStage::PanicMuted | RecoveryStage::StageLocked
            );

        if !timeline_frozen {
            self.clock
                .advance_samples(delta_samples, self.policy.sample_rate);
        }

        for rt in self.runtime.values_mut() {
            rt.foh_ramp.advance_samples(delta_samples);
            rt.iem_ramp.advance_samples(delta_samples);
        }

        let mut activated_recovery_stems = BTreeSet::new();
        if let Some(plan) = self.active_resync_plan.as_mut() {
            for (stem_id, sched) in &mut plan.stem_schedules {
                if !sched.applied && self.clock.sample_pos >= sched.entry_sample {
                    if let Some(rt) = self.runtime.get_mut(stem_id) {
                        rt.foh_ramp.start_ramp(
                            sched.target_foh_gain,
                            sched.fade_in_samples,
                            0,
                            sched.curve,
                            true,
                        );
                        rt.iem_ramp.start_ramp(
                            sched.target_iem_gain,
                            sched.fade_in_samples,
                            0,
                            sched.curve,
                            true,
                        );
                        rt.panic_muted_foh = false;
                        rt.panic_muted_iem = false;
                        rt.preserved_by_guardrail = false;
                    }
                    sched.applied = true;
                    activated_recovery_stems.insert(stem_id.clone());
                }
            }
        }

        if !activated_recovery_stems.is_empty() {
            self.stage = RecoveryStage::FadingIn;
            self.push_audit(
                now_ms,
                PanicAuditKind::ResyncStemActivated,
                format!(
                    "到达重同步切入边界，启动 {} 条分轨平滑淡入",
                    activated_recovery_stems.len()
                ),
            );
        }

        let any_ramp_active = self.runtime.values().any(StemRuntimeState::is_fading);
        let all_scheduled_applied = match self.active_resync_plan.as_ref() {
            Some(plan) => plan.stem_schedules.values().all(|s| s.applied),
            None => true,
        };

        match self.stage {
            RecoveryStage::FadingOut if !any_ramp_active => {
                self.stage = RecoveryStage::PanicMuted;
            }
            RecoveryStage::FadingIn if !any_ramp_active && all_scheduled_applied => {
                self.active_resync_plan = None;
                let any_still_muted = self
                    .runtime
                    .values()
                    .any(|rt| rt.panic_muted_foh || rt.panic_muted_iem);
                if any_still_muted {
                    self.stage = RecoveryStage::PanicMuted;
                } else {
                    self.stage = RecoveryStage::Armed;
                    self.push_audit(
                        now_ms,
                        PanicAuditKind::RecoveryCompleted,
                        "所有伴奏分轨已完成重同步切入，系统恢复正常演出待命".to_string(),
                    );
                }
            }
            _ => {}
        }

        Ok(TimelineStepReport {
            stage_before,
            stage_after: self.stage,
            current_sample_pos: self.clock.sample_pos,
            current_bar: self.clock.bar,
            current_beat: self.clock.beat,
            activated_recovery_stems,
            timeline_frozen,
        })
    }

    pub fn render_stem_block(
        &mut self,
        stem_id: &StemId,
        foh_buf: &mut [f64],
        iem_buf: &mut [f64],
    ) -> Result<BlockRenderMetrics, PanicMuteError> {
        if foh_buf.len() != iem_buf.len() {
            return Err(PanicMuteError::InvalidParameter {
                field: "音频缓冲长度".to_string(),
                detail: format!(
                    "FOH 缓冲长度 {} 与 IEM 缓冲长度 {} 不一致",
                    foh_buf.len(),
                    iem_buf.len()
                ),
            });
        }
        let Some(rt) = self.runtime.get_mut(stem_id) else {
            return Err(PanicMuteError::StemNotFound(stem_id.to_string()));
        };

        let frames = foh_buf.len();
        let mut foh_peak_abs = 0.0_f64;
        let mut iem_peak_abs = 0.0_f64;
        let mut foh_sum = 0.0_f64;
        let mut sanitized_non_finite_samples = 0_usize;
        let mut clip_count = 0_usize;

        for idx in 0..frames {
            let foh_gain = rt.foh_ramp.next_sample_gain();
            let iem_gain = rt.iem_ramp.next_sample_gain();

            let raw_foh = if foh_buf[idx].is_finite() {
                foh_buf[idx]
            } else {
                sanitized_non_finite_samples += 1;
                0.0
            };
            let raw_iem = if iem_buf[idx].is_finite() {
                iem_buf[idx]
            } else {
                sanitized_non_finite_samples += 1;
                0.0
            };

            let out_foh = (raw_foh * foh_gain).clamp(-1.0, 1.0);
            let out_iem = (raw_iem * iem_gain).clamp(-1.0, 1.0);
            foh_buf[idx] = out_foh;
            iem_buf[idx] = out_iem;

            let abs_f = out_foh.abs();
            let abs_i = out_iem.abs();
            if abs_f > foh_peak_abs {
                foh_peak_abs = abs_f;
            }
            if abs_i > iem_peak_abs {
                iem_peak_abs = abs_i;
            }
            if abs_f >= CLIP_THRESHOLD {
                clip_count += 1;
            }
            foh_sum += out_foh;
        }

        let dc_offset_detected = frames > 0 && (foh_sum / frames as f64).abs() > DC_OFFSET_LIMIT;
        if dc_offset_detected {
            rt.dc_anomaly_blocks = rt.dc_anomaly_blocks.saturating_add(1);
        }
        if clip_count > 0 {
            rt.clip_events = rt.clip_events.saturating_add(clip_count as u64);
        }

        Ok(BlockRenderMetrics {
            stem_id: stem_id.clone(),
            frames_processed: frames,
            foh_peak_abs,
            iem_peak_abs,
            dc_offset_detected,
            sanitized_non_finite_samples,
            clip_count,
        })
    }

    pub fn compute_audit_digest(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let mix_bytes = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(FNV1A_PRIME);
            }
        };

        mix_bytes(&mut hash, &self.policy.sample_rate.hz().to_le_bytes());
        mix_bytes(
            &mut hash,
            &self.policy.default_fade_out_ms.to_bits().to_le_bytes(),
        );
        mix_bytes(
            &mut hash,
            &self.policy.emergency_fade_out_ms.to_bits().to_le_bytes(),
        );
        mix_bytes(
            &mut hash,
            &self.policy.default_fade_in_ms.to_bits().to_le_bytes(),
        );
        mix_bytes(&mut hash, &[self.stage as u8]);
        mix_bytes(&mut hash, &(self.stems.len() as u64).to_le_bytes());

        for event in &self.audit_log {
            mix_bytes(&mut hash, &event.seq.to_le_bytes());
            mix_bytes(&mut hash, &event.timestamp_ms.to_le_bytes());
            mix_bytes(&mut hash, &event.sample_pos.to_le_bytes());
            mix_bytes(&mut hash, &[event.kind as u8]);
            mix_bytes(&mut hash, event.detail.as_bytes());
        }
        hash
    }

    pub fn verify_audit_digest(&self, expected: u64) -> Result<(), PanicMuteError> {
        let actual = self.compute_audit_digest();
        if actual != expected {
            return Err(PanicMuteError::AuditIntegrityFailed { expected, actual });
        }
        Ok(())
    }

    pub fn health_snapshot(&self) -> StageHealthSnapshot {
        let muted_foh_count = self
            .runtime
            .values()
            .filter(|rt| rt.panic_muted_foh)
            .count();
        let muted_iem_count = self
            .runtime
            .values()
            .filter(|rt| rt.panic_muted_iem)
            .count();
        let preserved_sync_count = self
            .runtime
            .values()
            .filter(|rt| rt.preserved_by_guardrail)
            .count();
        let active_ramps_count = self.runtime.values().filter(|rt| rt.is_fading()).count();

        StageHealthSnapshot {
            stage: self.stage,
            current_sample_pos: self.clock.sample_pos,
            current_bar: self.clock.bar,
            current_beat: self.clock.beat,
            total_stems: self.stems.len(),
            muted_foh_count,
            muted_iem_count,
            preserved_sync_count,
            active_ramps_count,
            has_pending_resync: self.active_resync_plan.is_some(),
            total_audit_events: self.audit_log.len(),
            audit_digest: self.compute_audit_digest(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageSafetyAuditItem {
    pub code: String,
    pub passed: bool,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageReadinessReport {
    pub ready_for_show: bool,
    pub items: Vec<StageSafetyAuditItem>,
    pub registered_zones: usize,
    pub registered_stems: usize,
    pub sync_stems_protected: usize,
    pub estimated_max_panic_latency_ms: f64,
}

pub fn evaluate_stage_readiness(engine: &BackingTrackPanicEngine) -> StageReadinessReport {
    let mut items = Vec::new();
    let policy = engine.policy();

    let has_stems = !engine.stems.is_empty();
    items.push(StageSafetyAuditItem {
        code: "STEM_INVENTORY".to_string(),
        passed: has_stems,
        summary: if has_stems {
            format!("已登记 {} 条演出现场伴奏分轨", engine.stems.len())
        } else {
            "尚未登记任何伴奏分轨，演出现场不可用".to_string()
        },
    });

    let sync_stems_protected = engine
        .stems
        .values()
        .filter(|s| s.category.is_stage_critical_sync())
        .count();
    let sync_guard_ok = policy.protect_click_and_cue_on_panic;
    items.push(StageSafetyAuditItem {
        code: "SYNC_GUARDRAIL".to_string(),
        passed: sync_guard_ok,
        summary: if sync_guard_ok {
            format!(
                "节拍器与导唱联锁保护已开启（覆盖 {} 条关键同步轨）",
                sync_stems_protected
            )
        } else {
            "未开启节拍器与导唱联锁保护，紧急静音可能导致乐队失步".to_string()
        },
    });

    let timeline_ok = policy.keep_timeline_running_on_panic;
    items.push(StageSafetyAuditItem {
        code: "TIMELINE_CONTINUITY".to_string(),
        passed: timeline_ok,
        summary: if timeline_ok {
            "紧急静音时时间轴静默跟踪已开启，支持无缝重同步切入".to_string()
        } else {
            "静音冻结时间轴模式下将无法直接对齐原拍位重同步切入".to_string()
        },
    });

    let double_hit_ok = policy.total_kill_requires_double_hit;
    items.push(StageSafetyAuditItem {
        code: "TOTAL_KILL_DOUBLE_HIT".to_string(),
        passed: double_hit_ok,
        summary: if double_hit_ok {
            format!(
                "全场总断双击防误触已开启（窗口 {} 毫秒）",
                policy.double_hit_window_ms
            )
        } else {
            "全场总断未启用双击防误触，存在单次误触全场失声风险".to_string()
        },
    });

    let estimated_max_panic_latency_ms =
        policy.emergency_fade_out_ms + policy.zero_crossing_max_delay_ms;
    let latency_ok = estimated_max_panic_latency_ms <= 25.0;
    items.push(StageSafetyAuditItem {
        code: "PANIC_LATENCY_BUDGET".to_string(),
        passed: latency_ok,
        summary: format!(
            "紧急淡出叠加过零等待最坏耗时 {:.1} 毫秒（目标不超过 25.0 毫秒）",
            estimated_max_panic_latency_ms
        ),
    });

    let ready_for_show = items.iter().all(|item| item.passed);
    StageReadinessReport {
        ready_for_show,
        items,
        registered_zones: engine.zones.len(),
        registered_stems: engine.stems.len(),
        sync_stems_protected,
        estimated_max_panic_latency_ms,
    }
}

#[cfg(test)]
mod tests;
