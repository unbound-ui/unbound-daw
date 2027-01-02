use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn default_min_sample_rate() -> u32 {
    8_000
}

fn default_max_sample_rate() -> u32 {
    768_000
}

fn default_min_bpm() -> f64 {
    20.0
}

fn default_max_bpm() -> f64 {
    400.0
}

fn default_max_count_in_bars() -> u16 {
    16
}

fn default_max_numerator() -> u16 {
    32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HudColorArgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl HudColorArgb {
    pub fn from_rgb_bytes(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha_ratio(self, ratio: f64) -> Self {
        let clamped = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scaled = (f64::from(self.a) * clamped).round().clamp(0.0, 255.0);
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: scaled as u8,
        }
    }

    pub fn blend_over(self, background: Self) -> Self {
        let src_a = f64::from(self.a) / 255.0;
        let inv_a = 1.0 - src_a;
        let r = (f64::from(self.r) * src_a + f64::from(background.r) * inv_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        let g = (f64::from(self.g) * src_a + f64::from(background.g) * inv_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        let b = (f64::from(self.b) * src_a + f64::from(background.b) * inv_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        let a = (f64::from(self.a) + f64::from(background.a) * inv_a)
            .round()
            .clamp(0.0, 255.0) as u8;
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HudError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        reason: &'static str,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPunchRange {
        reason: &'static str,
    },
    InvalidRollDuration {
        reason: &'static str,
    },
    InvalidCountInBars {
        bars: u16,
    },
    InvalidViewportSize {
        reason: &'static str,
    },
    InvalidFlashConfig {
        reason: &'static str,
    },
    InvalidBeatPosition {
        reason: &'static str,
    },
    Overflow {
        context: &'static str,
    },
    StateTransitionError {
        from: &'static str,
        to: &'static str,
    },
    UnknownPreset {
        name: String,
    },
}

impl fmt::Display for HudError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，必须在 {} 至 {} Hz 之间",
                    default_min_sample_rate(),
                    default_max_sample_rate()
                )
            }
            Self::InvalidTempo { reason } => write!(f, "速度参数无效：{reason}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须为 1..={} 且分母须为 1/2/4/8/16/32",
                default_max_numerator()
            ),
            Self::InvalidPunchRange { reason } => write!(f, "插录区间无效：{reason}"),
            Self::InvalidRollDuration { reason } => write!(f, "预卷或尾卷时长无效：{reason}"),
            Self::InvalidCountInBars { bars } => {
                write!(
                    f,
                    "预备拍小节数无效：{bars}，必须在 1 至 {} 之间",
                    default_max_count_in_bars()
                )
            }
            Self::InvalidViewportSize { reason } => write!(f, "抬头视图尺寸无效：{reason}"),
            Self::InvalidFlashConfig { reason } => write!(f, "闪烁指示配置无效：{reason}"),
            Self::InvalidBeatPosition { reason } => write!(f, "拍位参数无效：{reason}"),
            Self::Overflow { context } => write!(f, "数值计算溢出或越界：{context}"),
            Self::StateTransitionError { from, to } => {
                write!(f, "预备拍状态机不允许从「{from}」切换至「{to}」")
            }
            Self::UnknownPreset { name } => write!(f, "未找到指定的抬头视图预设：{name}"),
        }
    }
}

impl std::error::Error for HudError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, HudError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), HudError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > default_max_numerator() || !valid_denom {
            return Err(HudError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beats_per_bar(&self) -> u16 {
        self.numerator
    }

    pub fn quarter_notes_per_beat(&self) -> f64 {
        4.0 / f64::from(self.denominator)
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportTimingContext {
    pub sample_rate_hz: u32,
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub timeline_end_samples: u64,
}

impl TransportTimingContext {
    pub fn new(
        sample_rate_hz: u32,
        bpm: f64,
        time_signature: TimeSignature,
        timeline_end_samples: u64,
    ) -> Result<Self, HudError> {
        let ctx = Self {
            sample_rate_hz,
            bpm,
            time_signature,
            timeline_end_samples,
        };
        ctx.validate()?;
        Ok(ctx)
    }

    pub fn validate(&self) -> Result<(), HudError> {
        if self.sample_rate_hz < default_min_sample_rate()
            || self.sample_rate_hz > default_max_sample_rate()
        {
            return Err(HudError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.bpm.is_finite() || self.bpm < default_min_bpm() || self.bpm > default_max_bpm() {
            return Err(HudError::InvalidTempo {
                reason: "BPM 必须为 20.0 至 400.0 之间的有限数值",
            });
        }
        self.time_signature.validate()?;
        if self.timeline_end_samples == 0 {
            return Err(HudError::InvalidPunchRange {
                reason: "时间线总长度必须大于 0 采样点",
            });
        }
        Ok(())
    }

    pub fn samples_per_beat(&self) -> Result<f64, HudError> {
        self.validate()?;
        let seconds_per_quarter = 60.0 / self.bpm;
        let seconds_per_beat = seconds_per_quarter * self.time_signature.quarter_notes_per_beat();
        let samples = seconds_per_beat * f64::from(self.sample_rate_hz);
        if !samples.is_finite() || samples <= 0.0 {
            return Err(HudError::Overflow {
                context: "每拍采样数计算异常",
            });
        }
        Ok(samples)
    }

    pub fn samples_per_bar(&self) -> Result<f64, HudError> {
        let spb = self.samples_per_beat()?;
        let bar_samples = spb * f64::from(self.time_signature.beats_per_bar());
        if !bar_samples.is_finite() || bar_samples <= 0.0 {
            return Err(HudError::Overflow {
                context: "每小节采样数计算异常",
            });
        }
        Ok(bar_samples)
    }

    pub fn seconds_to_samples(&self, seconds: f64) -> Result<u64, HudError> {
        self.validate()?;
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(HudError::InvalidRollDuration {
                reason: "秒数必须为非负有限数值",
            });
        }
        let raw = seconds * f64::from(self.sample_rate_hz);
        if !raw.is_finite() || raw > u64::MAX as f64 {
            return Err(HudError::Overflow {
                context: "秒数换算采样点溢出",
            });
        }
        Ok(raw.round() as u64)
    }

    pub fn samples_to_seconds(&self, samples: u64) -> Result<f64, HudError> {
        self.validate()?;
        Ok(samples as f64 / f64::from(self.sample_rate_hz))
    }

    pub fn samples_to_ms(&self, samples: u64) -> Result<f64, HudError> {
        Ok(self.samples_to_seconds(samples)? * 1_000.0)
    }

    pub fn bars_to_samples(&self, bars: f64) -> Result<u64, HudError> {
        if !bars.is_finite() || bars < 0.0 {
            return Err(HudError::InvalidRollDuration {
                reason: "小节数必须为非负有限数值",
            });
        }
        let raw = bars * self.samples_per_bar()?;
        if !raw.is_finite() || raw > u64::MAX as f64 {
            return Err(HudError::Overflow {
                context: "小节数换算采样点溢出",
            });
        }
        Ok(raw.round() as u64)
    }

    pub fn beats_to_samples(&self, beats: f64) -> Result<u64, HudError> {
        if !beats.is_finite() || beats < 0.0 {
            return Err(HudError::InvalidRollDuration {
                reason: "拍数必须为非负有限数值",
            });
        }
        let raw = beats * self.samples_per_beat()?;
        if !raw.is_finite() || raw > u64::MAX as f64 {
            return Err(HudError::Overflow {
                context: "拍数换算采样点溢出",
            });
        }
        Ok(raw.round() as u64)
    }

    pub fn clamp_sample_position(&self, pos: u64) -> u64 {
        pos.min(self.timeline_end_samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PunchMode {
    Disabled,
    PunchInOnly,
    PunchOutOnly,
    PunchInAndOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PunchZone {
    Inactive,
    BeforePreRoll,
    InPreRoll,
    ActivePunch,
    InPostRoll,
    AfterPostRoll,
}

impl PunchZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Inactive => "未启用插录",
            Self::BeforePreRoll => "预卷前",
            Self::InPreRoll => "预卷中",
            Self::ActivePunch => "插录中",
            Self::InPostRoll => "尾卷中",
            Self::AfterPostRoll => "尾卷后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRangeSpec {
    pub start_samples: u64,
    pub end_samples: u64,
    pub mode: PunchMode,
    pub armed: bool,
    pub pre_roll_enabled: bool,
    pub post_roll_enabled: bool,
}

impl PunchRangeSpec {
    pub fn validate(&self, ctx: &TransportTimingContext) -> Result<(), HudError> {
        ctx.validate()?;
        if self.mode == PunchMode::Disabled {
            return Ok(());
        }
        if self.start_samples >= self.end_samples {
            return Err(HudError::InvalidPunchRange {
                reason: "插录起点必须严格小于终点",
            });
        }
        if self.end_samples > ctx.timeline_end_samples {
            return Err(HudError::InvalidPunchRange {
                reason: "插录终点超出时间线总长度",
            });
        }
        Ok(())
    }

    pub fn duration_samples(&self) -> u64 {
        self.end_samples.saturating_sub(self.start_samples)
    }

    pub fn contains(&self, sample_pos: u64) -> bool {
        self.mode != PunchMode::Disabled
            && sample_pos >= self.start_samples
            && sample_pos < self.end_samples
    }

    pub fn classify_position(&self, sample_pos: u64, roll: &ResolvedRollWindow) -> PunchZone {
        if self.mode == PunchMode::Disabled {
            return PunchZone::Inactive;
        }
        if sample_pos < roll.pre_roll_start_samples {
            return PunchZone::BeforePreRoll;
        }
        if sample_pos < self.start_samples {
            return PunchZone::InPreRoll;
        }
        if sample_pos < self.end_samples {
            return PunchZone::ActivePunch;
        }
        if sample_pos < roll.post_roll_end_samples {
            return PunchZone::InPostRoll;
        }
        PunchZone::AfterPostRoll
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PunchHighlightSegment {
    pub zone: PunchZone,
    pub start_samples: u64,
    pub end_samples: u64,
    pub x_px: f64,
    pub width_px: f64,
    pub fill_color: HudColorArgb,
    pub border_color: HudColorArgb,
    pub is_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RollDurationUnit {
    Samples,
    Milliseconds,
    Seconds,
    Beats,
    Bars,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollConfig {
    pub pre_roll_value: f64,
    pub pre_roll_unit: RollDurationUnit,
    pub post_roll_value: f64,
    pub post_roll_unit: RollDurationUnit,
    pub clamp_to_timeline: bool,
}

impl RollConfig {
    pub fn validate(&self) -> Result<(), HudError> {
        if !self.pre_roll_value.is_finite() || self.pre_roll_value < 0.0 {
            return Err(HudError::InvalidRollDuration {
                reason: "预卷时长必须为非负有限数值",
            });
        }
        if !self.post_roll_value.is_finite() || self.post_roll_value < 0.0 {
            return Err(HudError::InvalidRollDuration {
                reason: "尾卷时长必须为非负有限数值",
            });
        }
        Ok(())
    }

    pub fn resolve_window(
        &self,
        punch: &PunchRangeSpec,
        ctx: &TransportTimingContext,
    ) -> Result<ResolvedRollWindow, HudError> {
        self.validate()?;
        punch.validate(ctx)?;

        let raw_pre = if punch.pre_roll_enabled {
            convert_to_samples(self.pre_roll_value, self.pre_roll_unit, ctx)?
        } else {
            0
        };
        let raw_post = if punch.post_roll_enabled {
            convert_to_samples(self.post_roll_value, self.post_roll_unit, ctx)?
        } else {
            0
        };

        let (pre_start, was_pre_clamped) = if self.clamp_to_timeline {
            if raw_pre > punch.start_samples {
                (0, true)
            } else {
                (punch.start_samples - raw_pre, false)
            }
        } else {
            (
                punch.start_samples.saturating_sub(raw_pre),
                raw_pre > punch.start_samples,
            )
        };

        let (post_end, was_post_clamped) = if self.clamp_to_timeline {
            let candidate = punch.end_samples.checked_add(raw_post);
            match candidate {
                Some(end) if end <= ctx.timeline_end_samples => (end, false),
                _ => (ctx.timeline_end_samples, true),
            }
        } else {
            let end = punch
                .end_samples
                .checked_add(raw_post)
                .ok_or(HudError::Overflow {
                    context: "尾卷结束采样点溢出",
                })?;
            (end, false)
        };

        let pre_samples = punch.start_samples.saturating_sub(pre_start);
        let post_samples = post_end.saturating_sub(punch.end_samples);
        let total_span_samples = post_end.saturating_sub(pre_start);

        Ok(ResolvedRollWindow {
            pre_roll_start_samples: pre_start,
            pre_roll_samples: pre_samples,
            punch_start_samples: punch.start_samples,
            punch_end_samples: punch.end_samples,
            post_roll_samples: post_samples,
            post_roll_end_samples: post_end,
            total_span_samples,
            pre_roll_ms: ctx.samples_to_ms(pre_samples)?,
            post_roll_ms: ctx.samples_to_ms(post_samples)?,
            was_pre_clamped,
            was_post_clamped,
        })
    }
}

impl Default for RollConfig {
    fn default() -> Self {
        Self {
            pre_roll_value: 2.0,
            pre_roll_unit: RollDurationUnit::Bars,
            post_roll_value: 1.0,
            post_roll_unit: RollDurationUnit::Bars,
            clamp_to_timeline: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedRollWindow {
    pub pre_roll_start_samples: u64,
    pub pre_roll_samples: u64,
    pub punch_start_samples: u64,
    pub punch_end_samples: u64,
    pub post_roll_samples: u64,
    pub post_roll_end_samples: u64,
    pub total_span_samples: u64,
    pub pre_roll_ms: f64,
    pub post_roll_ms: f64,
    pub was_pre_clamped: bool,
    pub was_post_clamped: bool,
}

pub fn convert_to_samples(
    value: f64,
    unit: RollDurationUnit,
    ctx: &TransportTimingContext,
) -> Result<u64, HudError> {
    ctx.validate()?;
    if !value.is_finite() || value < 0.0 {
        return Err(HudError::InvalidRollDuration {
            reason: "时长数值必须为非负有限数值",
        });
    }
    match unit {
        RollDurationUnit::Samples => {
            if value > u64::MAX as f64 {
                return Err(HudError::Overflow {
                    context: "采样点数超出范围",
                });
            }
            Ok(value.round() as u64)
        }
        RollDurationUnit::Milliseconds => ctx.seconds_to_samples(value / 1_000.0),
        RollDurationUnit::Seconds => ctx.seconds_to_samples(value),
        RollDurationUnit::Beats => ctx.beats_to_samples(value),
        RollDurationUnit::Bars => ctx.bars_to_samples(value),
    }
}

pub fn convert_roll_duration(
    value: f64,
    from_unit: RollDurationUnit,
    to_unit: RollDurationUnit,
    ctx: &TransportTimingContext,
) -> Result<f64, HudError> {
    let samples = convert_to_samples(value, from_unit, ctx)?;
    let out = match to_unit {
        RollDurationUnit::Samples => samples as f64,
        RollDurationUnit::Seconds => ctx.samples_to_seconds(samples)?,
        RollDurationUnit::Milliseconds => ctx.samples_to_ms(samples)?,
        RollDurationUnit::Beats => samples as f64 / ctx.samples_per_beat()?,
        RollDurationUnit::Bars => samples as f64 / ctx.samples_per_bar()?,
    };
    if !out.is_finite() {
        return Err(HudError::Overflow {
            context: "时长单位换算结果无效",
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HudThemePreset {
    pub id: &'static str,
    pub display_name_zh: &'static str,
    pub pre_roll_fill: HudColorArgb,
    pub pre_roll_border: HudColorArgb,
    pub punch_active_fill: HudColorArgb,
    pub punch_active_border: HudColorArgb,
    pub post_roll_fill: HudColorArgb,
    pub post_roll_border: HudColorArgb,
    pub downbeat_color: HudColorArgb,
    pub secondary_accent_color: HudColorArgb,
    pub weak_beat_color: HudColorArgb,
    pub subdivision_color: HudColorArgb,
    pub hud_background: HudColorArgb,
}

#[derive(Debug, Clone)]
pub struct HudPresetRegistry {
    presets: BTreeMap<String, HudThemePreset>,
}

impl HudPresetRegistry {
    pub fn with_builtins() -> Self {
        let mut presets = BTreeMap::new();
        let studio_dark = HudThemePreset {
            id: "studio_dark",
            display_name_zh: "录音室深色",
            pre_roll_fill: HudColorArgb::from_rgb_bytes(245, 166, 35, 96),
            pre_roll_border: HudColorArgb::from_rgb_bytes(245, 166, 35, 220),
            punch_active_fill: HudColorArgb::from_rgb_bytes(235, 64, 52, 128),
            punch_active_border: HudColorArgb::from_rgb_bytes(255, 92, 80, 240),
            post_roll_fill: HudColorArgb::from_rgb_bytes(74, 144, 226, 96),
            post_roll_border: HudColorArgb::from_rgb_bytes(74, 144, 226, 220),
            downbeat_color: HudColorArgb::from_rgb_bytes(255, 92, 64, 255),
            secondary_accent_color: HudColorArgb::from_rgb_bytes(255, 196, 61, 240),
            weak_beat_color: HudColorArgb::from_rgb_bytes(110, 190, 255, 210),
            subdivision_color: HudColorArgb::from_rgb_bytes(160, 170, 185, 140),
            hud_background: HudColorArgb::from_rgb_bytes(24, 26, 32, 230),
        };
        let stage_high_contrast = HudThemePreset {
            id: "stage_high_contrast",
            display_name_zh: "舞台高对比",
            pre_roll_fill: HudColorArgb::from_rgb_bytes(255, 214, 0, 140),
            pre_roll_border: HudColorArgb::from_rgb_bytes(255, 235, 59, 255),
            punch_active_fill: HudColorArgb::from_rgb_bytes(255, 23, 68, 180),
            punch_active_border: HudColorArgb::from_rgb_bytes(255, 128, 150, 255),
            post_roll_fill: HudColorArgb::from_rgb_bytes(0, 229, 255, 130),
            post_roll_border: HudColorArgb::from_rgb_bytes(132, 255, 255, 255),
            downbeat_color: HudColorArgb::from_rgb_bytes(255, 255, 255, 255),
            secondary_accent_color: HudColorArgb::from_rgb_bytes(255, 234, 0, 255),
            weak_beat_color: HudColorArgb::from_rgb_bytes(0, 229, 255, 240),
            subdivision_color: HudColorArgb::from_rgb_bytes(180, 190, 200, 180),
            hud_background: HudColorArgb::from_rgb_bytes(0, 0, 0, 245),
        };
        let compact_minimal = HudThemePreset {
            id: "compact_minimal",
            display_name_zh: "紧凑极简",
            pre_roll_fill: HudColorArgb::from_rgb_bytes(230, 162, 60, 72),
            pre_roll_border: HudColorArgb::from_rgb_bytes(230, 162, 60, 190),
            punch_active_fill: HudColorArgb::from_rgb_bytes(217, 75, 75, 108),
            punch_active_border: HudColorArgb::from_rgb_bytes(217, 75, 75, 210),
            post_roll_fill: HudColorArgb::from_rgb_bytes(96, 156, 214, 72),
            post_roll_border: HudColorArgb::from_rgb_bytes(96, 156, 214, 190),
            downbeat_color: HudColorArgb::from_rgb_bytes(245, 108, 108, 255),
            secondary_accent_color: HudColorArgb::from_rgb_bytes(230, 184, 72, 230),
            weak_beat_color: HudColorArgb::from_rgb_bytes(128, 178, 228, 200),
            subdivision_color: HudColorArgb::from_rgb_bytes(150, 156, 166, 128),
            hud_background: HudColorArgb::from_rgb_bytes(30, 32, 36, 215),
        };
        presets.insert(studio_dark.id.to_owned(), studio_dark);
        presets.insert(stage_high_contrast.id.to_owned(), stage_high_contrast);
        presets.insert(compact_minimal.id.to_owned(), compact_minimal);
        Self { presets }
    }

    pub fn get(&self, id: &str) -> Result<HudThemePreset, HudError> {
        self.presets
            .get(id)
            .copied()
            .ok_or_else(|| HudError::UnknownPreset {
                name: id.to_owned(),
            })
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn register(&mut self, preset: HudThemePreset) {
        self.presets.insert(preset.id.to_owned(), preset);
    }
}

pub fn compute_highlight_segments(
    punch: &PunchRangeSpec,
    roll: &ResolvedRollWindow,
    viewport_start_samples: u64,
    viewport_end_samples: u64,
    viewport_width_px: f64,
    playhead_samples: u64,
    theme: &HudThemePreset,
) -> Result<Vec<PunchHighlightSegment>, HudError> {
    if viewport_start_samples >= viewport_end_samples {
        return Err(HudError::InvalidViewportSize {
            reason: "视图起始采样点必须小于结束采样点",
        });
    }
    if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
        return Err(HudError::InvalidViewportSize {
            reason: "视图宽度必须为有限正数",
        });
    }
    if punch.mode == PunchMode::Disabled {
        return Ok(Vec::new());
    }

    let view_span = (viewport_end_samples - viewport_start_samples) as f64;
    let active_zone = punch.classify_position(playhead_samples, roll);
    let raw_ranges = [
        (
            PunchZone::InPreRoll,
            roll.pre_roll_start_samples,
            punch.start_samples,
            theme.pre_roll_fill,
            theme.pre_roll_border,
        ),
        (
            PunchZone::ActivePunch,
            punch.start_samples,
            punch.end_samples,
            theme.punch_active_fill,
            theme.punch_active_border,
        ),
        (
            PunchZone::InPostRoll,
            punch.end_samples,
            roll.post_roll_end_samples,
            theme.post_roll_fill,
            theme.post_roll_border,
        ),
    ];

    let mut segments = Vec::new();
    for (zone, seg_start, seg_end, fill_color, border_color) in raw_ranges {
        if seg_start >= seg_end {
            continue;
        }
        let clipped_start = seg_start.max(viewport_start_samples);
        let clipped_end = seg_end.min(viewport_end_samples);
        if clipped_start >= clipped_end {
            continue;
        }
        let offset_ratio =
            ((clipped_start - viewport_start_samples) as f64 / view_span).clamp(0.0, 1.0);
        let width_ratio = ((clipped_end - clipped_start) as f64 / view_span).clamp(0.0, 1.0);
        let x_px = (offset_ratio * viewport_width_px).clamp(0.0, viewport_width_px);
        let max_remaining = (viewport_width_px - x_px).max(0.0);
        let width_px = (width_ratio * viewport_width_px).clamp(0.0, max_remaining);

        segments.push(PunchHighlightSegment {
            zone,
            start_samples: clipped_start,
            end_samples: clipped_end,
            x_px,
            width_px,
            fill_color,
            border_color,
            is_active: zone == active_zone,
        });
    }

    Ok(segments)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BeatStrength {
    Downbeat,
    SecondaryAccent,
    WeakBeat,
    Subdivision,
}

impl BeatStrength {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Downbeat => "强拍",
            Self::SecondaryAccent => "次强拍",
            Self::WeakBeat => "弱拍",
            Self::Subdivision => "细分拍",
        }
    }

    pub fn base_scale_multiplier(self) -> f64 {
        match self {
            Self::Downbeat => 1.35,
            Self::SecondaryAccent => 1.18,
            Self::WeakBeat => 1.0,
            Self::Subdivision => 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlashDecayCurve {
    Linear,
    Exponential,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatFlashPolicy {
    pub downbeat_flash_ratio: f64,
    pub accent_flash_ratio: f64,
    pub weak_flash_ratio: f64,
    pub decay_curve: FlashDecayCurve,
    pub min_idle_intensity: f64,
}

impl BeatFlashPolicy {
    pub fn validate(&self) -> Result<(), HudError> {
        for (name, val) in [
            ("强拍闪烁占比", self.downbeat_flash_ratio),
            ("次强拍闪烁占比", self.accent_flash_ratio),
            ("弱拍闪烁占比", self.weak_flash_ratio),
        ] {
            if !val.is_finite() || !(0.05..=0.98).contains(&val) {
                return Err(HudError::InvalidFlashConfig {
                    reason: match name {
                        "强拍闪烁占比" => "强拍闪烁占比必须在 0.05 至 0.98 之间",
                        "次强拍闪烁占比" => "次强拍闪烁占比必须在 0.05 至 0.98 之间",
                        _ => "弱拍闪烁占比必须在 0.05 至 0.98 之间",
                    },
                });
            }
        }
        if !self.min_idle_intensity.is_finite() || !(0.0..=0.5).contains(&self.min_idle_intensity) {
            return Err(HudError::InvalidFlashConfig {
                reason: "静态底亮强度必须在 0.0 至 0.5 之间",
            });
        }
        Ok(())
    }
}

impl Default for BeatFlashPolicy {
    fn default() -> Self {
        Self {
            downbeat_flash_ratio: 0.45,
            accent_flash_ratio: 0.35,
            weak_flash_ratio: 0.25,
            decay_curve: FlashDecayCurve::Exponential,
            min_idle_intensity: 0.12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatFlashState {
    pub strength: BeatStrength,
    pub label_zh: &'static str,
    pub intensity: f64,
    pub is_lit: bool,
    pub border_thickness_px: f64,
    pub color: HudColorArgb,
    pub scale_factor: f64,
}

pub fn classify_beat_strength(
    beat_index_in_bar: u16,
    time_sig: TimeSignature,
    custom_accents: &BTreeMap<u16, BeatStrength>,
) -> Result<BeatStrength, HudError> {
    time_sig.validate()?;
    if beat_index_in_bar >= time_sig.beats_per_bar() {
        return Err(HudError::InvalidBeatPosition {
            reason: "拍索引超出当前拍号每小节拍数",
        });
    }
    if let Some(strength) = custom_accents.get(&beat_index_in_bar) {
        return Ok(*strength);
    }
    if beat_index_in_bar == 0 {
        return Ok(BeatStrength::Downbeat);
    }
    if time_sig.numerator >= 4 && time_sig.numerator.is_multiple_of(2) {
        if beat_index_in_bar == time_sig.numerator / 2 {
            return Ok(BeatStrength::SecondaryAccent);
        }
    } else if time_sig.numerator == 6 && beat_index_in_bar == 3 {
        return Ok(BeatStrength::SecondaryAccent);
    } else if time_sig.numerator == 9 && (beat_index_in_bar == 3 || beat_index_in_bar == 6) {
        return Ok(BeatStrength::SecondaryAccent);
    }
    Ok(BeatStrength::WeakBeat)
}

pub fn evaluate_beat_flash(
    beat_index_in_bar: u16,
    beat_phase: f64,
    time_sig: TimeSignature,
    policy: &BeatFlashPolicy,
    theme: &HudThemePreset,
    custom_accents: &BTreeMap<u16, BeatStrength>,
) -> Result<BeatFlashState, HudError> {
    policy.validate()?;
    if !beat_phase.is_finite() || !(0.0..=1.0).contains(&beat_phase) {
        return Err(HudError::InvalidBeatPosition {
            reason: "拍内相位必须在 0.0 至 1.0 之间",
        });
    }
    let strength = classify_beat_strength(beat_index_in_bar, time_sig, custom_accents)?;
    let (window_ratio, base_color, base_border) = match strength {
        BeatStrength::Downbeat => (policy.downbeat_flash_ratio, theme.downbeat_color, 4.0),
        BeatStrength::SecondaryAccent => (
            policy.accent_flash_ratio,
            theme.secondary_accent_color,
            2.75,
        ),
        BeatStrength::WeakBeat => (policy.weak_flash_ratio, theme.weak_beat_color, 1.75),
        BeatStrength::Subdivision => (policy.weak_flash_ratio * 0.75, theme.subdivision_color, 1.0),
    };

    let (is_lit, dynamic_ratio) = if beat_phase <= window_ratio {
        let local_t = (beat_phase / window_ratio).clamp(0.0, 1.0);
        let decay = match policy.decay_curve {
            FlashDecayCurve::Linear => 1.0 - local_t,
            FlashDecayCurve::Exponential => (1.0 - local_t).powi(2),
            FlashDecayCurve::Step => 1.0,
        };
        (true, decay)
    } else {
        (false, 0.0)
    };

    let intensity = (policy.min_idle_intensity + (1.0 - policy.min_idle_intensity) * dynamic_ratio)
        .clamp(0.0, 1.0);
    let color = base_color.with_alpha_ratio(intensity);
    let scale_factor = 1.0 + (strength.base_scale_multiplier() - 1.0) * dynamic_ratio;

    Ok(BeatFlashState {
        strength,
        label_zh: strength.label_zh(),
        intensity,
        is_lit,
        border_thickness_px: base_border * (0.65 + 0.35 * intensity),
        color,
        scale_factor,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountInPhase {
    Idle,
    Armed,
    CountingIn,
    PreRoll,
    Recording,
    PostRoll,
    Completed,
    Cancelled,
}

impl CountInPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "待机",
            Self::Armed => "预备就绪",
            Self::CountingIn => "预备拍倒计时",
            Self::PreRoll => "预卷中",
            Self::Recording => "正在插录",
            Self::PostRoll => "尾卷收尾",
            Self::Completed => "已完成",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLayoutMetrics {
    pub viewport_width_px: f64,
    pub viewport_height_px: f64,
    pub panel_x_px: f64,
    pub panel_y_px: f64,
    pub panel_width_px: f64,
    pub panel_height_px: f64,
    pub countdown_font_px: f64,
    pub badge_font_px: f64,
    pub beat_dot_radius_px: f64,
    pub beat_dot_gap_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInHudSnapshot {
    pub phase: CountInPhase,
    pub badge_label_zh: &'static str,
    pub display_text: String,
    pub font_scale_ratio: f64,
    pub current_bar: u16,
    pub total_bars: u16,
    pub current_beat_in_bar: u16,
    pub beats_per_bar: u16,
    pub remaining_beats: u32,
    pub progress_ratio: f64,
    pub flash: BeatFlashState,
    pub warning_message_zh: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CountInStateMachine {
    phase: CountInPhase,
    count_in_bars: u16,
    auto_enter_record: bool,
    time_sig: TimeSignature,
    flash_policy: BeatFlashPolicy,
    theme: HudThemePreset,
    accent_map: BTreeMap<u16, BeatStrength>,
    visited_beats: BTreeSet<u32>,
    current_global_beat: u32,
    current_beat_phase: f64,
    warning_message_zh: Option<String>,
}

impl CountInStateMachine {
    pub fn new(
        count_in_bars: u16,
        auto_enter_record: bool,
        time_sig: TimeSignature,
        flash_policy: BeatFlashPolicy,
        theme: HudThemePreset,
    ) -> Result<Self, HudError> {
        if count_in_bars == 0 || count_in_bars > default_max_count_in_bars() {
            return Err(HudError::InvalidCountInBars {
                bars: count_in_bars,
            });
        }
        time_sig.validate()?;
        flash_policy.validate()?;
        Ok(Self {
            phase: CountInPhase::Idle,
            count_in_bars,
            auto_enter_record,
            time_sig,
            flash_policy,
            theme,
            accent_map: BTreeMap::new(),
            visited_beats: BTreeSet::new(),
            current_global_beat: 0,
            current_beat_phase: 0.0,
            warning_message_zh: None,
        })
    }

    pub fn with_accent_pattern(
        mut self,
        pattern: BTreeMap<u16, BeatStrength>,
    ) -> Result<Self, HudError> {
        for beat_idx in pattern.keys() {
            if *beat_idx >= self.time_sig.beats_per_bar() {
                return Err(HudError::InvalidBeatPosition {
                    reason: "自定义重拍索引超出拍号每小节拍数",
                });
            }
        }
        self.accent_map = pattern;
        Ok(self)
    }

    pub fn phase(&self) -> CountInPhase {
        self.phase
    }

    pub fn visited_beat_count(&self) -> usize {
        self.visited_beats.len()
    }

    pub fn total_count_in_beats(&self) -> u32 {
        u32::from(self.count_in_bars) * u32::from(self.time_sig.beats_per_bar())
    }

    pub fn arm(&mut self) -> Result<(), HudError> {
        if !matches!(
            self.phase,
            CountInPhase::Idle | CountInPhase::Completed | CountInPhase::Cancelled
        ) {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::Armed.label_zh(),
            });
        }
        self.phase = CountInPhase::Armed;
        self.current_global_beat = 0;
        self.current_beat_phase = 0.0;
        self.visited_beats.clear();
        self.warning_message_zh = None;
        Ok(())
    }

    pub fn start_count_in(&mut self) -> Result<(), HudError> {
        if !matches!(self.phase, CountInPhase::Armed | CountInPhase::Idle) {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::CountingIn.label_zh(),
            });
        }
        self.phase = CountInPhase::CountingIn;
        self.current_global_beat = 0;
        self.current_beat_phase = 0.0;
        self.visited_beats.clear();
        self.visited_beats.insert(0);
        Ok(())
    }

    pub fn start_pre_roll(&mut self) -> Result<(), HudError> {
        if !matches!(
            self.phase,
            CountInPhase::Armed | CountInPhase::CountingIn | CountInPhase::Idle
        ) {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::PreRoll.label_zh(),
            });
        }
        self.phase = CountInPhase::PreRoll;
        Ok(())
    }

    pub fn enter_recording(&mut self) -> Result<(), HudError> {
        if !matches!(
            self.phase,
            CountInPhase::CountingIn | CountInPhase::PreRoll | CountInPhase::Armed
        ) {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::Recording.label_zh(),
            });
        }
        self.phase = CountInPhase::Recording;
        self.current_beat_phase = 0.0;
        Ok(())
    }

    pub fn enter_post_roll(&mut self) -> Result<(), HudError> {
        if self.phase != CountInPhase::Recording {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::PostRoll.label_zh(),
            });
        }
        self.phase = CountInPhase::PostRoll;
        Ok(())
    }

    pub fn complete(&mut self) -> Result<(), HudError> {
        if !matches!(self.phase, CountInPhase::Recording | CountInPhase::PostRoll) {
            return Err(HudError::StateTransitionError {
                from: self.phase.label_zh(),
                to: CountInPhase::Completed.label_zh(),
            });
        }
        self.phase = CountInPhase::Completed;
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.phase = CountInPhase::Cancelled;
    }

    pub fn reset(&mut self) {
        self.phase = CountInPhase::Idle;
        self.current_global_beat = 0;
        self.current_beat_phase = 0.0;
        self.visited_beats.clear();
        self.warning_message_zh = None;
    }

    pub fn advance_elapsed_samples(
        &mut self,
        elapsed_samples: u64,
        ctx: &TransportTimingContext,
    ) -> Result<CountInHudSnapshot, HudError> {
        let spb = ctx.samples_per_beat()?;
        if !matches!(
            self.phase,
            CountInPhase::CountingIn
                | CountInPhase::PreRoll
                | CountInPhase::Recording
                | CountInPhase::PostRoll
        ) {
            return self.snapshot();
        }

        let total_beats = self.total_count_in_beats();
        let exact_beat = elapsed_samples as f64 / spb;
        if !exact_beat.is_finite() || exact_beat < 0.0 {
            return Err(HudError::Overflow {
                context: "预备拍推进拍位计算溢出",
            });
        }

        if self.phase == CountInPhase::CountingIn {
            let floored = exact_beat.floor();
            if floored >= f64::from(total_beats) {
                self.current_global_beat = total_beats.saturating_sub(1);
                self.current_beat_phase = 1.0;
                if self.auto_enter_record {
                    self.phase = CountInPhase::Recording;
                    self.current_beat_phase = 0.0;
                } else {
                    self.phase = CountInPhase::PreRoll;
                }
            } else {
                let beat_idx = floored as u32;
                self.current_global_beat = beat_idx;
                self.current_beat_phase = (exact_beat - floored).clamp(0.0, 1.0);
                self.visited_beats.insert(beat_idx);
            }
        } else {
            let bpb = u32::from(self.time_sig.beats_per_bar());
            let floored = exact_beat.floor() as u32;
            self.current_global_beat = floored % bpb;
            self.current_beat_phase = (exact_beat - exact_beat.floor()).clamp(0.0, 1.0);
        }

        self.snapshot()
    }

    pub fn set_warning(&mut self, msg: Option<String>) {
        self.warning_message_zh = msg;
    }

    pub fn snapshot(&self) -> Result<CountInHudSnapshot, HudError> {
        let bpb = u32::from(self.time_sig.beats_per_bar());
        let total_beats = self.total_count_in_beats();
        let beat_in_bar = (self.current_global_beat % bpb) as u16;
        let current_bar =
            ((self.current_global_beat / bpb) + 1).min(u32::from(self.count_in_bars)) as u16;

        let flash = evaluate_beat_flash(
            beat_in_bar,
            self.current_beat_phase,
            self.time_sig,
            &self.flash_policy,
            &self.theme,
            &self.accent_map,
        )?;

        let (display_text, remaining_beats, progress_ratio) = match self.phase {
            CountInPhase::CountingIn => {
                let remaining = total_beats.saturating_sub(self.current_global_beat);
                let progress = ((f64::from(self.current_global_beat) + self.current_beat_phase)
                    / f64::from(total_beats))
                .clamp(0.0, 1.0);
                (remaining.to_string(), remaining, progress)
            }
            CountInPhase::PreRoll => ("预".to_owned(), 0, 1.0),
            CountInPhase::Recording => ("录".to_owned(), 0, 1.0),
            CountInPhase::PostRoll => ("尾".to_owned(), 0, 1.0),
            CountInPhase::Armed => ("备".to_owned(), total_beats, 0.0),
            CountInPhase::Completed => ("完".to_owned(), 0, 1.0),
            CountInPhase::Cancelled => ("停".to_owned(), 0, 0.0),
            CountInPhase::Idle => (String::new(), total_beats, 0.0),
        };

        Ok(CountInHudSnapshot {
            phase: self.phase,
            badge_label_zh: self.phase.label_zh(),
            display_text,
            font_scale_ratio: flash.scale_factor,
            current_bar,
            total_bars: self.count_in_bars,
            current_beat_in_bar: beat_in_bar,
            beats_per_bar: self.time_sig.beats_per_bar(),
            remaining_beats,
            progress_ratio,
            flash,
            warning_message_zh: self.warning_message_zh.clone(),
        })
    }

    pub fn layout_metrics(
        &self,
        viewport_width_px: f64,
        viewport_height_px: f64,
    ) -> Result<HudLayoutMetrics, HudError> {
        if !viewport_width_px.is_finite()
            || !viewport_height_px.is_finite()
            || viewport_width_px < 120.0
            || viewport_height_px < 80.0
        {
            return Err(HudError::InvalidViewportSize {
                reason: "抬头视图尺寸须为有限数值且至少 120x80 像素",
            });
        }
        let panel_width = (viewport_width_px * 0.42)
            .clamp(112.0, 520.0)
            .min(viewport_width_px);
        let panel_height = (viewport_height_px * 0.34)
            .clamp(72.0, 320.0)
            .min(viewport_height_px);
        let panel_x = ((viewport_width_px - panel_width) * 0.5).max(0.0);
        let panel_y = ((viewport_height_px - panel_height) * 0.5).max(0.0);
        let countdown_font = (panel_height * 0.56).clamp(32.0, 180.0);
        let badge_font = (panel_height * 0.14).clamp(12.0, 28.0);
        let bpb = f64::from(self.time_sig.beats_per_bar());
        let max_dot_strip = panel_width * 0.72;
        let beat_dot_gap = 8.0_f64.min(max_dot_strip / (bpb * 3.0).max(1.0));
        let beat_dot_radius =
            ((max_dot_strip - beat_dot_gap * (bpb - 1.0)) / (bpb * 2.0)).clamp(3.0, 14.0);

        Ok(HudLayoutMetrics {
            viewport_width_px,
            viewport_height_px,
            panel_x_px: panel_x,
            panel_y_px: panel_y,
            panel_width_px: panel_width,
            panel_height_px: panel_height,
            countdown_font_px: countdown_font,
            badge_font_px: badge_font,
            beat_dot_radius_px: beat_dot_radius,
            beat_dot_gap_px: beat_dot_gap,
        })
    }
}

#[cfg(test)]
mod tests;
