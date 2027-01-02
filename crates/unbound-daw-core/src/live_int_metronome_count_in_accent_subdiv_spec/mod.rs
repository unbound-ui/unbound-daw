use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const MAX_COUNT_IN_BARS: u8 = 16;
const MAX_PRE_ROLL_MS: f64 = 10000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CountInMode {
    Disabled,
    BeforePlayOnly,
    BeforeRecordOnly,
    Always,
    SongIntroOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubdivisionKind {
    Quarter,
    Eighth,
    TripletEighth,
    Sixteenth,
    DottedEighth,
    Quintuplet,
}

impl SubdivisionKind {
    pub fn pulses_per_beat(self) -> u8 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::TripletEighth => 3,
            Self::Sixteenth => 4,
            Self::DottedEighth => 2,
            Self::Quintuplet => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::TripletEighth => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::DottedEighth => "附点八分音符",
            Self::Quintuplet => "五连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentLevel {
    Silent,
    Ghost,
    Normal,
    Secondary,
    Primary,
}

impl AccentLevel {
    pub fn default_velocity(self) -> u8 {
        match self {
            Self::Silent => 0,
            Self::Ghost => 38,
            Self::Normal => 82,
            Self::Secondary => 104,
            Self::Primary => 124,
        }
    }

    pub fn default_gain_db(self) -> f64 {
        match self {
            Self::Silent => MIN_GAIN_DB,
            Self::Ghost => -12.0,
            Self::Normal => -3.5,
            Self::Secondary => -1.0,
            Self::Primary => 0.0,
        }
    }

    pub fn is_audible(self) -> bool {
        !matches!(self, Self::Silent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClickSoundRole {
    DownbeatWood,
    SubBeatClick,
    SubdivisionTick,
    FinalCueBell,
    VoiceCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueRouteTarget {
    MainOut,
    DrummerIem,
    VocalistIem,
    BandCueBus,
    HeadphoneA,
    HeadphoneB,
    BackupBus,
}

impl CueRouteTarget {
    pub fn is_isolated_cue(self) -> bool {
        !matches!(self, Self::MainOut)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainOut => "主输出母线",
            Self::DrummerIem => "鼓手独立耳返",
            Self::VocalistIem => "主唱独立耳返",
            Self::BandCueBus => "乐队提示母线",
            Self::HeadphoneA => "耳机监听 A",
            Self::HeadphoneB => "耳机监听 B",
            Self::BackupBus => "热备监听母线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MeterSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, CountInError> {
        let meter = Self {
            numerator,
            denominator,
        };
        meter.validate()?;
        Ok(meter)
    }

    pub fn validate(&self) -> Result<(), CountInError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(CountInError::InvalidMeter {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(CountInError::InvalidMeter {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beat_duration_ms(&self, bpm: f64) -> Result<f64, CountInError> {
        validate_bpm(bpm)?;
        self.validate()?;
        let quarter_ms = 60_000.0 / bpm;
        let ratio = 4.0 / f64::from(self.denominator);
        Ok(quarter_ms * ratio)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CountInError {
    InvalidMeter { numerator: u8, denominator: u8 },
    InvalidBpm { bpm_x100: i64 },
    InvalidCountInBars { bars: u8 },
    InvalidAccentVelocity { step: u16, velocity: u8 },
    InvalidGainDb { gain_db_x100: i64 },
    InvalidPan { pan_x100: i64 },
    EmptyAccentPattern,
    PatternLengthMismatch { expected: usize, actual: usize },
    InvalidChannelPair { left: u16, right: u16 },
    EmptySoundRoles { target: CueRouteTarget },
    MainOutLeakDetected { target: CueRouteTarget },
    MissingRequiredIemRoute,
    EmptySongId,
    EmptySoundSetId,
    SongNotFound { song_id: String },
    InvalidPreRollOffset { pre_roll_ms_x10: i64 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidDuckDb { duck_db_x100: i64 },
}

impl fmt::Display for CountInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeter {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号非法：{numerator}/{denominator}，分子须在 1..=32 且分母须为 1/2/4/8/16/32"
            ),
            Self::InvalidBpm { bpm_x100 } => {
                let bpm = (*bpm_x100 as f64) / 100.0;
                write!(f, "速度非法：{bpm:.2} BPM，允许范围为 20.00..=400.00")
            }
            Self::InvalidCountInBars { bars } => {
                write!(f, "预备拍小节数非法：{bars}，允许范围为 0..=16")
            }
            Self::InvalidAccentVelocity { step, velocity } => {
                write!(
                    f,
                    "步进 {step} 的重音力度非法：{velocity}，允许范围为 0..=127"
                )
            }
            Self::InvalidGainDb { gain_db_x100 } => {
                let db = (*gain_db_x100 as f64) / 100.0;
                write!(f, "返听增益非法：{db:.2} dB，允许范围为 -60.00..=12.00")
            }
            Self::InvalidPan { pan_x100 } => {
                let pan = (*pan_x100 as f64) / 100.0;
                write!(f, "声像位置非法：{pan:.2}，允许范围为 -1.00..=1.00")
            }
            Self::EmptyAccentPattern => write!(f, "重音细分模板不能为空"),
            Self::PatternLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "重音细分模板长度不匹配：期望 {expected} 步，实际 {actual} 步"
                )
            }
            Self::InvalidChannelPair { left, right } => {
                write!(
                    f,
                    "返听输出通道对非法：({left}, {right})，须为不同的非零通道"
                )
            }
            Self::EmptySoundRoles { target } => {
                write!(f, "返听目标「{}」未绑定任何节拍音色角色", target.label_zh())
            }
            Self::MainOutLeakDetected { target } => {
                write!(
                    f,
                    "检测到节拍器串入主输出风控违规：目标「{}」",
                    target.label_zh()
                )
            }
            Self::MissingRequiredIemRoute => {
                write!(f, "开启防主输出串音时至少需要一条启用的独立返听路由")
            }
            Self::EmptySongId => write!(f, "曲目标识不能为空"),
            Self::EmptySoundSetId => write!(f, "节拍音色组标识不能为空"),
            Self::SongNotFound { song_id } => write!(f, "未找到曲目预备拍配置：{song_id}"),
            Self::InvalidPreRollOffset { pre_roll_ms_x10 } => {
                let ms = (*pre_roll_ms_x10 as f64) / 10.0;
                write!(f, "前置预卷偏移非法：{ms:.1} ms，允许范围为 0.0..=10000.0")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{sample_rate_hz} Hz，允许范围为 8000..=384000"
                )
            }
            Self::InvalidDuckDb { duck_db_x100 } => {
                let db = (*duck_db_x100 as f64) / 100.0;
                write!(
                    f,
                    "预备拍结束闪避衰减非法：{db:.2} dB，允许范围为 -60.00..=0.00"
                )
            }
        }
    }
}

impl std::error::Error for CountInError {}

fn validate_bpm(bpm: f64) -> Result<(), CountInError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        let bpm_x100 = if bpm.is_finite() {
            (bpm * 100.0).round() as i64
        } else {
            -1
        };
        return Err(CountInError::InvalidBpm { bpm_x100 });
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), CountInError> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        let gain_db_x100 = if gain_db.is_finite() {
            (gain_db * 100.0).round() as i64
        } else {
            -9999
        };
        return Err(CountInError::InvalidGainDb { gain_db_x100 });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), CountInError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CountInError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccentPattern {
    pub meter: MeterSignature,
    pub subdivision: SubdivisionKind,
    pub steps: Vec<AccentLevel>,
    pub custom_velocities: BTreeMap<u16, u8>,
}

impl AccentPattern {
    pub fn standard_for_meter(
        meter: MeterSignature,
        subdivision: SubdivisionKind,
    ) -> Result<Self, CountInError> {
        meter.validate()?;
        let pulses = usize::from(subdivision.pulses_per_beat());
        let total = usize::from(meter.numerator) * pulses;
        let mut steps = Vec::with_capacity(total);
        for beat in 0..usize::from(meter.numerator) {
            for sub in 0..pulses {
                let level = if beat == 0 && sub == 0 {
                    AccentLevel::Primary
                } else if sub == 0 {
                    if meter.numerator >= 6 && meter.numerator.is_multiple_of(3) && beat % 3 == 0 {
                        AccentLevel::Secondary
                    } else if meter.numerator == 4 && beat == 2 {
                        AccentLevel::Secondary
                    } else {
                        AccentLevel::Normal
                    }
                } else {
                    AccentLevel::Ghost
                };
                steps.push(level);
            }
        }
        Ok(Self {
            meter,
            subdivision,
            steps,
            custom_velocities: BTreeMap::new(),
        })
    }

    pub fn expected_len(&self) -> usize {
        usize::from(self.meter.numerator) * usize::from(self.subdivision.pulses_per_beat())
    }

    pub fn validate(&self) -> Result<(), CountInError> {
        self.meter.validate()?;
        if self.steps.is_empty() {
            return Err(CountInError::EmptyAccentPattern);
        }
        let expected = self.expected_len();
        if self.steps.len() != expected {
            return Err(CountInError::PatternLengthMismatch {
                expected,
                actual: self.steps.len(),
            });
        }
        for (&step, &velocity) in &self.custom_velocities {
            if usize::from(step) >= self.steps.len() || velocity > 127 {
                return Err(CountInError::InvalidAccentVelocity { step, velocity });
            }
        }
        Ok(())
    }

    pub fn set_step_accent(
        &mut self,
        step: usize,
        accent: AccentLevel,
    ) -> Result<(), CountInError> {
        if step >= self.steps.len() {
            return Err(CountInError::PatternLengthMismatch {
                expected: self.steps.len(),
                actual: step + 1,
            });
        }
        self.steps[step] = accent;
        Ok(())
    }

    pub fn set_custom_velocity(&mut self, step: u16, velocity: u8) -> Result<(), CountInError> {
        if usize::from(step) >= self.steps.len() || velocity > 127 {
            return Err(CountInError::InvalidAccentVelocity { step, velocity });
        }
        self.custom_velocities.insert(step, velocity);
        Ok(())
    }

    pub fn step_velocity(&self, step: usize) -> u8 {
        if let Some(&accent) = self.steps.get(step) {
            if !accent.is_audible() {
                return 0;
            }
            if let Ok(key) = u16::try_from(step)
                && let Some(&vel) = self.custom_velocities.get(&key)
            {
                return vel;
            }
            accent.default_velocity()
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueRouteEntry {
    pub target: CueRouteTarget,
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub mute_on_main_out: bool,
    pub sound_roles: BTreeSet<ClickSoundRole>,
    pub dedicated_channel_pair: (u16, u16),
}

impl CueRouteEntry {
    pub fn new_isolated(
        target: CueRouteTarget,
        left_channel: u16,
        right_channel: u16,
        gain_db: f64,
    ) -> Result<Self, CountInError> {
        let mut sound_roles = BTreeSet::new();
        sound_roles.insert(ClickSoundRole::DownbeatWood);
        sound_roles.insert(ClickSoundRole::SubBeatClick);
        sound_roles.insert(ClickSoundRole::SubdivisionTick);
        sound_roles.insert(ClickSoundRole::FinalCueBell);
        let entry = Self {
            target,
            enabled: true,
            gain_db,
            pan: 0.0,
            mute_on_main_out: true,
            sound_roles,
            dedicated_channel_pair: (left_channel, right_channel),
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), CountInError> {
        validate_gain_db(self.gain_db)?;
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            let pan_x100 = if self.pan.is_finite() {
                (self.pan * 100.0).round() as i64
            } else {
                999
            };
            return Err(CountInError::InvalidPan { pan_x100 });
        }
        let (left, right) = self.dedicated_channel_pair;
        if left == 0 || right == 0 || left == right {
            return Err(CountInError::InvalidChannelPair { left, right });
        }
        if self.enabled && self.sound_roles.is_empty() {
            return Err(CountInError::EmptySoundRoles {
                target: self.target,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IsolationAuditReport {
    pub main_out_leaked: bool,
    pub active_route_count: usize,
    pub isolated_iem_count: usize,
    pub overlapping_channel_pairs: Vec<(u16, u16)>,
    pub warnings: Vec<String>,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInRoutingMatrix {
    pub routes: BTreeMap<CueRouteTarget, CueRouteEntry>,
    pub block_main_out_leak: bool,
    pub fallback_target: Option<CueRouteTarget>,
}

impl CountInRoutingMatrix {
    pub fn new(block_main_out_leak: bool) -> Self {
        Self {
            routes: BTreeMap::new(),
            block_main_out_leak,
            fallback_target: None,
        }
    }

    pub fn default_stage_iem() -> Result<Self, CountInError> {
        let mut matrix = Self::new(true);
        let drummer = CueRouteEntry::new_isolated(CueRouteTarget::DrummerIem, 3, 4, 0.0)?;
        let vocalist = CueRouteEntry::new_isolated(CueRouteTarget::VocalistIem, 5, 6, -3.0)?;
        matrix.upsert_route(drummer)?;
        matrix.upsert_route(vocalist)?;
        matrix.fallback_target = Some(CueRouteTarget::DrummerIem);
        Ok(matrix)
    }

    pub fn upsert_route(&mut self, entry: CueRouteEntry) -> Result<(), CountInError> {
        entry.validate()?;
        if self.block_main_out_leak && entry.enabled && entry.target == CueRouteTarget::MainOut {
            return Err(CountInError::MainOutLeakDetected {
                target: entry.target,
            });
        }
        self.routes.insert(entry.target, entry);
        Ok(())
    }

    pub fn remove_route(&mut self, target: CueRouteTarget) -> Option<CueRouteEntry> {
        let removed = self.routes.remove(&target);
        if self.fallback_target == Some(target) {
            self.fallback_target = None;
        }
        removed
    }

    pub fn active_targets(&self) -> Vec<CueRouteTarget> {
        self.routes
            .iter()
            .filter(|(_, entry)| entry.enabled)
            .map(|(&target, _)| target)
            .collect()
    }

    pub fn targets_for_role(&self, role: ClickSoundRole) -> Vec<CueRouteTarget> {
        self.routes
            .iter()
            .filter(|(_, entry)| entry.enabled && entry.sound_roles.contains(&role))
            .map(|(&target, _)| target)
            .collect()
    }

    pub fn validate(&self) -> Result<(), CountInError> {
        let mut isolated_enabled = 0usize;
        for (&target, entry) in &self.routes {
            entry.validate()?;
            if entry.enabled {
                if self.block_main_out_leak && target == CueRouteTarget::MainOut {
                    return Err(CountInError::MainOutLeakDetected { target });
                }
                if target.is_isolated_cue() && entry.mute_on_main_out {
                    isolated_enabled += 1;
                }
            }
        }
        if self.block_main_out_leak && isolated_enabled == 0 {
            return Err(CountInError::MissingRequiredIemRoute);
        }
        Ok(())
    }

    pub fn audit_isolation(&self) -> IsolationAuditReport {
        let mut main_out_leaked = false;
        let mut active_route_count = 0usize;
        let mut isolated_iem_count = 0usize;
        let mut seen_pairs: BTreeSet<(u16, u16)> = BTreeSet::new();
        let mut overlapping_channel_pairs: Vec<(u16, u16)> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();

        for (&target, entry) in &self.routes {
            if !entry.enabled {
                continue;
            }
            active_route_count += 1;
            if target == CueRouteTarget::MainOut || !entry.mute_on_main_out {
                main_out_leaked = true;
                warnings.push(format!("路由「{}」存在主输出串音风险", target.label_zh()));
            } else {
                isolated_iem_count += 1;
            }
            let pair = entry.dedicated_channel_pair;
            let normalized = if pair.0 <= pair.1 {
                pair
            } else {
                (pair.1, pair.0)
            };
            if !seen_pairs.insert(normalized) {
                overlapping_channel_pairs.push(normalized);
                warnings.push(format!(
                    "通道对 ({}, {}) 存在多路返听复用重叠",
                    normalized.0, normalized.1
                ));
            }
        }

        if self.block_main_out_leak && isolated_iem_count == 0 {
            warnings.push("未配置任何已启用的独立耳返路由".to_string());
        }

        let passed = (!self.block_main_out_leak || (!main_out_leaked && isolated_iem_count > 0))
            && overlapping_channel_pairs.is_empty();

        IsolationAuditReport {
            main_out_leaked,
            active_route_count,
            isolated_iem_count,
            overlapping_channel_pairs,
            warnings,
            passed,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInStepEvent {
    pub step_index: u32,
    pub bar_index: u8,
    pub beat_index: u8,
    pub subdiv_index: u8,
    pub sample_offset: u64,
    pub time_ms: f64,
    pub accent: AccentLevel,
    pub velocity: u8,
    pub sound_role: ClickSoundRole,
    pub targets: Vec<CueRouteTarget>,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountInSchedule {
    pub song_id: String,
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub bars: u8,
    pub total_duration_ms: f64,
    pub total_samples: u64,
    pub events: Vec<CountInStepEvent>,
}

impl CountInSchedule {
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn accented_count(&self) -> usize {
        self.events
            .iter()
            .filter(|ev| matches!(ev.accent, AccentLevel::Primary | AccentLevel::Secondary))
            .count()
    }

    pub fn downbeat_events(&self) -> Vec<&CountInStepEvent> {
        self.events
            .iter()
            .filter(|ev| ev.beat_index == 0 && ev.subdiv_index == 0)
            .collect()
    }

    pub fn events_for_target(&self, target: CueRouteTarget) -> Vec<&CountInStepEvent> {
        self.events
            .iter()
            .filter(|ev| ev.targets.contains(&target))
            .collect()
    }

    pub fn is_monotonic(&self) -> bool {
        self.events
            .windows(2)
            .all(|pair| pair[0].sample_offset <= pair[1].sample_offset)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetronomeCountInProfile {
    pub song_id: String,
    pub bpm: f64,
    pub mode: CountInMode,
    pub bars: u8,
    pub pre_roll_ms: f64,
    pub sound_set_id: String,
    pub pattern: AccentPattern,
    pub routing: CountInRoutingMatrix,
    pub auto_duck_after_count_in: bool,
    pub duck_db: f64,
    pub final_bar_cue_bell: bool,
}

impl MetronomeCountInProfile {
    pub fn new(
        song_id: impl Into<String>,
        bpm: f64,
        meter: MeterSignature,
        subdivision: SubdivisionKind,
        bars: u8,
        routing: CountInRoutingMatrix,
    ) -> Result<Self, CountInError> {
        let pattern = AccentPattern::standard_for_meter(meter, subdivision)?;
        let profile = Self {
            song_id: song_id.into(),
            bpm,
            mode: CountInMode::Always,
            bars,
            pre_roll_ms: 0.0,
            sound_set_id: "stage_wood_precision_v1".to_string(),
            pattern,
            routing,
            auto_duck_after_count_in: true,
            duck_db: -6.0,
            final_bar_cue_bell: true,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), CountInError> {
        if self.song_id.trim().is_empty() {
            return Err(CountInError::EmptySongId);
        }
        if self.sound_set_id.trim().is_empty() {
            return Err(CountInError::EmptySoundSetId);
        }
        validate_bpm(self.bpm)?;
        if self.bars > MAX_COUNT_IN_BARS {
            return Err(CountInError::InvalidCountInBars { bars: self.bars });
        }
        if !self.pre_roll_ms.is_finite() || !(0.0..=MAX_PRE_ROLL_MS).contains(&self.pre_roll_ms) {
            let pre_roll_ms_x10 = if self.pre_roll_ms.is_finite() {
                (self.pre_roll_ms * 10.0).round() as i64
            } else {
                -1
            };
            return Err(CountInError::InvalidPreRollOffset { pre_roll_ms_x10 });
        }
        if !self.duck_db.is_finite() || !(MIN_GAIN_DB..=0.0).contains(&self.duck_db) {
            let duck_db_x100 = if self.duck_db.is_finite() {
                (self.duck_db * 100.0).round() as i64
            } else {
                -9999
            };
            return Err(CountInError::InvalidDuckDb { duck_db_x100 });
        }
        self.pattern.validate()?;
        self.routing.validate()?;
        Ok(())
    }

    pub fn total_duration_ms(&self) -> Result<f64, CountInError> {
        self.validate()?;
        let beat_ms = self.pattern.meter.beat_duration_ms(self.bpm)?;
        let bar_ms = beat_ms * f64::from(self.pattern.meter.numerator);
        Ok(self.pre_roll_ms + bar_ms * f64::from(self.bars))
    }

    pub fn build_schedule(&self, sample_rate_hz: u32) -> Result<CountInSchedule, CountInError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;

        let beat_ms = self.pattern.meter.beat_duration_ms(self.bpm)?;
        let pulses = self.pattern.subdivision.pulses_per_beat();
        let step_ms = beat_ms / f64::from(pulses);
        let beats_per_bar = self.pattern.meter.numerator;
        let steps_per_bar = usize::from(beats_per_bar) * usize::from(pulses);
        let sr = f64::from(sample_rate_hz);

        let total_duration_ms = self.total_duration_ms()?;
        let total_samples = ((total_duration_ms / 1000.0) * sr).round() as u64;

        let mut events = Vec::new();
        if self.mode == CountInMode::Disabled || self.bars == 0 {
            return Ok(CountInSchedule {
                song_id: self.song_id.clone(),
                bpm: self.bpm,
                sample_rate_hz,
                bars: self.bars,
                total_duration_ms,
                total_samples,
                events,
            });
        }

        let mut global_step = 0u32;
        for bar in 0..self.bars {
            let is_final_bar = bar + 1 == self.bars;
            for step_in_bar in 0..steps_per_bar {
                let accent = self.pattern.steps[step_in_bar];
                let velocity = self.pattern.step_velocity(step_in_bar);
                let beat_index = (step_in_bar / usize::from(pulses)) as u8;
                let subdiv_index = (step_in_bar % usize::from(pulses)) as u8;
                let time_ms = self.pre_roll_ms + (f64::from(global_step) * step_ms);
                let sample_offset = ((time_ms / 1000.0) * sr).round() as u64;
                let sound_role = if is_final_bar
                    && beat_index == 0
                    && subdiv_index == 0
                    && self.final_bar_cue_bell
                {
                    ClickSoundRole::FinalCueBell
                } else if beat_index == 0 && subdiv_index == 0 {
                    ClickSoundRole::DownbeatWood
                } else if subdiv_index == 0 {
                    ClickSoundRole::SubBeatClick
                } else {
                    ClickSoundRole::SubdivisionTick
                };
                let targets = self.routing.targets_for_role(sound_role);
                events.push(CountInStepEvent {
                    step_index: global_step,
                    bar_index: bar,
                    beat_index,
                    subdiv_index,
                    sample_offset,
                    time_ms,
                    accent,
                    velocity,
                    sound_role,
                    targets,
                    gain_db: accent.default_gain_db(),
                });
                global_step += 1;
            }
        }

        Ok(CountInSchedule {
            song_id: self.song_id.clone(),
            bpm: self.bpm,
            sample_rate_hz,
            bars: self.bars,
            total_duration_ms,
            total_samples,
            events,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveMetronomeCountInSpecRegistry {
    pub profiles: BTreeMap<String, MetronomeCountInProfile>,
    pub default_sample_rate_hz: u32,
    pub global_block_main_leak: bool,
}

impl LiveMetronomeCountInSpecRegistry {
    pub fn new(
        default_sample_rate_hz: u32,
        global_block_main_leak: bool,
    ) -> Result<Self, CountInError> {
        validate_sample_rate(default_sample_rate_hz)?;
        Ok(Self {
            profiles: BTreeMap::new(),
            default_sample_rate_hz,
            global_block_main_leak,
        })
    }

    pub fn register_profile(
        &mut self,
        mut profile: MetronomeCountInProfile,
    ) -> Result<(), CountInError> {
        if self.global_block_main_leak {
            profile.routing.block_main_out_leak = true;
        }
        profile.validate()?;
        self.profiles.insert(profile.song_id.clone(), profile);
        Ok(())
    }

    pub fn remove_profile(&mut self, song_id: &str) -> Option<MetronomeCountInProfile> {
        self.profiles.remove(song_id)
    }

    pub fn get_profile(&self, song_id: &str) -> Option<&MetronomeCountInProfile> {
        self.profiles.get(song_id)
    }

    pub fn song_ids(&self) -> Vec<&str> {
        self.profiles.keys().map(String::as_str).collect()
    }

    pub fn validate_all(&self) -> Result<(), CountInError> {
        for profile in self.profiles.values() {
            profile.validate()?;
        }
        Ok(())
    }

    pub fn audit_all_routing(&self) -> BTreeMap<String, IsolationAuditReport> {
        self.profiles
            .iter()
            .map(|(song_id, profile)| (song_id.clone(), profile.routing.audit_isolation()))
            .collect()
    }

    pub fn build_song_schedule(&self, song_id: &str) -> Result<CountInSchedule, CountInError> {
        let Some(profile) = self.profiles.get(song_id) else {
            return Err(CountInError::SongNotFound {
                song_id: song_id.to_string(),
            });
        };
        profile.build_schedule(self.default_sample_rate_hz)
    }
}

#[cfg(test)]
mod tests;
