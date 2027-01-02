use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrumKitPiece {
    Kick,
    Snare,
    SnareRimshot,
    SnareGhost,
    ClosedHiHat,
    OpenHiHat,
    PedalHiHat,
    Ride,
    CrashLeft,
    CrashRight,
    HighTom,
    FloorTom,
}

const PIECE_META: [(DrumKitPiece, u8, &str, u8); 12] = [
    (DrumKitPiece::Kick, 36, "底鼓", 100),
    (DrumKitPiece::Snare, 38, "军鼓", 95),
    (DrumKitPiece::SnareRimshot, 37, "军鼓边击", 90),
    (DrumKitPiece::SnareGhost, 40, "军鼓鬼音", 40),
    (DrumKitPiece::ClosedHiHat, 42, "闭踩镲", 75),
    (DrumKitPiece::OpenHiHat, 46, "开踩镲", 75),
    (DrumKitPiece::PedalHiHat, 44, "踏板踩镲", 70),
    (DrumKitPiece::Ride, 51, "叮叮镲", 75),
    (DrumKitPiece::CrashLeft, 49, "左吊镲", 82),
    (DrumKitPiece::CrashRight, 57, "右吊镲", 82),
    (DrumKitPiece::HighTom, 50, "高音嗵鼓", 65),
    (DrumKitPiece::FloorTom, 43, "落地嗵鼓", 65),
];

impl DrumKitPiece {
    fn meta(self) -> (u8, &'static str, u8) {
        for &(p, n, s, prio) in &PIECE_META {
            if p == self {
                return (n, s, prio);
            }
        }
        (38, "打击乐器", 50)
    }
    pub fn default_midi_note(self) -> u8 {
        self.meta().0
    }
    pub fn chinese_name(self) -> &'static str {
        self.meta().1
    }
    pub fn base_priority(self) -> u8 {
        self.meta().2
    }
    pub fn from_midi_note(note: u8) -> Option<Self> {
        let norm = match note {
            35 => 36,
            41 => 43,
            48 => 50,
            59 => 51,
            other => other,
        };
        PIECE_META
            .iter()
            .find(|&&(_, n, _, _)| n == norm)
            .map(|&(p, _, _, _)| p)
    }
    pub fn default_limb_requirement(self, allow_double_kick: bool) -> LimbRequirement {
        match self {
            Self::Kick if allow_double_kick => LimbRequirement::EitherFoot,
            Self::Kick => LimbRequirement::RightFootOnly,
            Self::PedalHiHat => LimbRequirement::LeftFootOnly,
            Self::Snare | Self::SnareRimshot | Self::SnareGhost | Self::CrashLeft => {
                LimbRequirement::EitherHand(HandPreference::PreferLeft)
            }
            Self::HighTom => LimbRequirement::EitherHand(HandPreference::Neutral),
            _ => LimbRequirement::EitherHand(HandPreference::PreferRight),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimbSlot {
    LeftHand,
    RightHand,
    LeftFoot,
    RightFoot,
}

impl LimbSlot {
    pub fn is_hand(self) -> bool {
        matches!(self, Self::LeftHand | Self::RightHand)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandPreference {
    PreferLeft,
    PreferRight,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimbRequirement {
    RightFootOnly,
    LeftFootOnly,
    EitherFoot,
    EitherHand(HandPreference),
    BothHands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicrotimingFeel {
    Pocket,
    LaidBack,
    Rush,
    Custom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentMicrotimingRule {
    pub feel: MicrotimingFeel,
    pub base_offset_ms: f64,
    pub jitter_sigma_ms: f64,
    pub max_abs_jitter_ms: f64,
    pub allow_negative_rush_at_bar_start: bool,
}

impl InstrumentMicrotimingRule {
    fn build(feel: MicrotimingFeel, base_offset_ms: f64, sigma: f64, max_abs: f64) -> Self {
        Self {
            feel,
            base_offset_ms,
            jitter_sigma_ms: sigma,
            max_abs_jitter_ms: max_abs,
            allow_negative_rush_at_bar_start: false,
        }
    }
    pub fn pocket(sigma: f64, max_abs: f64) -> Self {
        Self::build(MicrotimingFeel::Pocket, 0.0, sigma, max_abs)
    }
    pub fn laid_back(offset_ms: f64, sigma: f64, max_abs: f64) -> Self {
        Self::build(MicrotimingFeel::LaidBack, offset_ms.abs(), sigma, max_abs)
    }
    pub fn rush(offset_ms: f64, sigma: f64, max_abs: f64) -> Self {
        Self::build(MicrotimingFeel::Rush, -(offset_ms.abs()), sigma, max_abs)
    }
    pub fn validate(&self) -> Result<(), HumanizeError> {
        check_param("基础偏移毫秒数", self.base_offset_ms, -250.0, 250.0)?;
        check_param("微时序抖动标准差", self.jitter_sigma_ms, 0.0, 80.0)?;
        check_param("微时序抖动截断上限", self.max_abs_jitter_ms, 0.0, 250.0)?;
        if self.feel == MicrotimingFeel::LaidBack && self.base_offset_ms < 0.0 {
            return Err(HumanizeError::InvalidParameter {
                field: "拖拍偏移须非负",
                value: self.base_offset_ms,
            });
        }
        if self.feel == MicrotimingFeel::Rush && self.base_offset_ms > 0.0 {
            return Err(HumanizeError::InvalidParameter {
                field: "抢拍偏移须非正",
                value: self.base_offset_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatAccentTier {
    Downbeat,
    SecondaryStrong,
    WeakBeat,
    SubdivisionEighth,
    SubdivisionSixteenth,
    OffGridTriplet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetricGravityCurve {
    pub time_signature_numerator: u8,
    pub time_signature_denominator: u8,
    pub downbeat_gain: f64,
    pub secondary_strong_gain: f64,
    pub weak_beat_gain: f64,
    pub eighth_offbeat_gain: f64,
    pub sixteenth_sub_gain: f64,
    pub off_grid_gain: f64,
    pub velocity_jitter_sigma: f64,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl MetricGravityCurve {
    pub fn standard_four_four() -> Self {
        Self {
            time_signature_numerator: 4,
            time_signature_denominator: 4,
            downbeat_gain: 1.08,
            secondary_strong_gain: 1.02,
            weak_beat_gain: 0.96,
            eighth_offbeat_gain: 0.88,
            sixteenth_sub_gain: 0.78,
            off_grid_gain: 0.82,
            velocity_jitter_sigma: 3.5,
            min_velocity: 12,
            max_velocity: 127,
        }
    }
    pub fn validate(&self) -> Result<(), HumanizeError> {
        let ok_d = matches!(self.time_signature_denominator, 2 | 4 | 8 | 16);
        if self.time_signature_numerator == 0 || self.time_signature_numerator > 32 || !ok_d {
            return Err(HumanizeError::InvalidTimeSignature {
                numerator: self.time_signature_numerator,
                denominator: self.time_signature_denominator,
            });
        }
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(HumanizeError::InvalidVelocityRange {
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        for (name, val) in [
            ("强拍增益", self.downbeat_gain),
            ("次强拍增益", self.secondary_strong_gain),
            ("弱拍增益", self.weak_beat_gain),
            ("八分反拍增益", self.eighth_offbeat_gain),
            ("十六分细拍增益", self.sixteenth_sub_gain),
            ("非整格细拍增益", self.off_grid_gain),
        ] {
            check_param(name, val, 0.05, 2.5)?;
        }
        check_param("力度抖动标准差", self.velocity_jitter_sigma, 0.0, 40.0)
    }
    pub fn classify_tick(&self, tick: u64, ppq: u32) -> BeatAccentTier {
        let beat_t = u64::from(ppq).saturating_mul(4) / u64::from(self.time_signature_denominator);
        if beat_t == 0 {
            return BeatAccentTier::OffGridTriplet;
        }
        let bar_t = beat_t.saturating_mul(u64::from(self.time_signature_numerator));
        let pos_bar = if bar_t > 0 { tick % bar_t } else { 0 };
        let tol = (u64::from(ppq) / 48).max(2);
        if dist_grid(pos_bar, bar_t) <= tol {
            return BeatAccentTier::Downbeat;
        }
        let beat_idx = (pos_bar + tol) / beat_t;
        let pos_beat = pos_bar % beat_t;
        if dist_grid(pos_beat, beat_t) <= tol {
            let num = u64::from(self.time_signature_numerator);
            let sec = (num == 4 && beat_idx == 2)
                || (num == 6 && beat_idx == 3)
                || (num >= 5 && num != 6 && beat_idx == num / 2);
            return if sec {
                BeatAccentTier::SecondaryStrong
            } else {
                BeatAccentTier::WeakBeat
            };
        }
        if dist_grid(pos_beat, (beat_t / 2).max(1)) <= tol {
            return BeatAccentTier::SubdivisionEighth;
        }
        if dist_grid(pos_beat, (beat_t / 4).max(1)) <= tol {
            return BeatAccentTier::SubdivisionSixteenth;
        }
        BeatAccentTier::OffGridTriplet
    }
    pub fn gain_for_tier(&self, tier: BeatAccentTier) -> f64 {
        match tier {
            BeatAccentTier::Downbeat => self.downbeat_gain,
            BeatAccentTier::SecondaryStrong => self.secondary_strong_gain,
            BeatAccentTier::WeakBeat => self.weak_beat_gain,
            BeatAccentTier::SubdivisionEighth => self.eighth_offbeat_gain,
            BeatAccentTier::SubdivisionSixteenth => self.sixteenth_sub_gain,
            BeatAccentTier::OffGridTriplet => self.off_grid_gain,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FastRollFatigueModel {
    pub enabled: bool,
    pub fast_interval_threshold_ms: f64,
    pub recovery_tau_ms: f64,
    pub fatigue_per_hit: f64,
    pub max_fatigue_attenuation: f64,
    pub alternate_hand_relief: f64,
    pub min_effective_velocity: u8,
}

impl FastRollFatigueModel {
    pub fn standard() -> Self {
        Self {
            enabled: true,
            fast_interval_threshold_ms: 115.0,
            recovery_tau_ms: 260.0,
            fatigue_per_hit: 0.16,
            max_fatigue_attenuation: 0.42,
            alternate_hand_relief: 0.55,
            min_effective_velocity: 18,
        }
    }
    pub fn validate(&self) -> Result<(), HumanizeError> {
        for (name, val, lo, hi) in [
            (
                "高速连击间隔阈值",
                self.fast_interval_threshold_ms,
                1.0,
                500.0,
            ),
            ("疲劳恢复时间常数", self.recovery_tau_ms, 1.0, 5000.0),
            ("单次连击疲劳增量", self.fatigue_per_hit, 0.0, 1.0),
            ("最大力度衰减上限", self.max_fatigue_attenuation, 0.0, 0.9),
            ("交替手减免系数", self.alternate_hand_relief, 0.0, 1.0),
        ] {
            check_param(name, val, lo, hi)?;
        }
        if self.min_effective_velocity == 0 || self.min_effective_velocity > 127 {
            return Err(HumanizeError::InvalidVelocityRange {
                min: self.min_effective_velocity,
                max: 127,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionPolicy {
    DropLowerPriority,
    DeferWithinWindow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimbConflictConfig {
    pub enabled: bool,
    pub simultaneous_window_ms: f64,
    pub same_limb_min_retrigger_ms: f64,
    pub allow_double_kick: bool,
    pub resolution_policy: ConflictResolutionPolicy,
}

impl LimbConflictConfig {
    pub fn standard() -> Self {
        Self {
            enabled: true,
            simultaneous_window_ms: 18.0,
            same_limb_min_retrigger_ms: 36.0,
            allow_double_kick: false,
            resolution_policy: ConflictResolutionPolicy::DropLowerPriority,
        }
    }
    pub fn validate(&self) -> Result<(), HumanizeError> {
        check_param("并发判定时间窗", self.simultaneous_window_ms, 0.0, 100.0)?;
        check_param(
            "同肢体最小复击间隔",
            self.same_limb_min_retrigger_ms,
            0.0,
            250.0,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeGuardrails {
    pub clamp_negative_tick_to_zero: bool,
    pub preserve_per_instrument_order: bool,
    pub min_same_piece_gap_ticks: u64,
}

impl HumanizeGuardrails {
    pub fn strict() -> Self {
        Self {
            clamp_negative_tick_to_zero: true,
            preserve_per_instrument_order: true,
            min_same_piece_gap_ticks: 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeSpecConfig {
    pub ppq: u32,
    pub bpm: f64,
    pub seed: u64,
    pub instrument_rules: BTreeMap<DrumKitPiece, InstrumentMicrotimingRule>,
    pub default_rule: InstrumentMicrotimingRule,
    pub gravity_curve: MetricGravityCurve,
    pub fatigue_model: FastRollFatigueModel,
    pub limb_config: LimbConflictConfig,
    pub guardrails: HumanizeGuardrails,
}

impl HumanizeSpecConfig {
    pub fn neo_soul_laid_back_preset(ppq: u32, bpm: f64, seed: u64) -> Self {
        let mut rules = BTreeMap::new();
        for (p, r) in [
            (
                DrumKitPiece::Kick,
                InstrumentMicrotimingRule::pocket(1.8, 5.0),
            ),
            (
                DrumKitPiece::Snare,
                InstrumentMicrotimingRule::laid_back(14.5, 3.2, 9.0),
            ),
            (
                DrumKitPiece::SnareGhost,
                InstrumentMicrotimingRule::laid_back(16.0, 4.0, 11.0),
            ),
            (
                DrumKitPiece::ClosedHiHat,
                InstrumentMicrotimingRule::rush(6.5, 2.6, 7.5),
            ),
            (
                DrumKitPiece::Ride,
                InstrumentMicrotimingRule::rush(4.5, 2.4, 7.0),
            ),
        ] {
            rules.insert(p, r);
        }
        Self {
            ppq,
            bpm,
            seed,
            instrument_rules: rules,
            default_rule: InstrumentMicrotimingRule::pocket(2.2, 6.5),
            gravity_curve: MetricGravityCurve::standard_four_four(),
            fatigue_model: FastRollFatigueModel::standard(),
            limb_config: LimbConflictConfig::standard(),
            guardrails: HumanizeGuardrails::strict(),
        }
    }
    pub fn tight_rock_drive_preset(ppq: u32, bpm: f64, seed: u64) -> Self {
        let mut cfg = Self::neo_soul_laid_back_preset(ppq, bpm, seed);
        cfg.instrument_rules.clear();
        for (p, r) in [
            (
                DrumKitPiece::Kick,
                InstrumentMicrotimingRule::pocket(1.2, 3.5),
            ),
            (
                DrumKitPiece::Snare,
                InstrumentMicrotimingRule::laid_back(4.0, 1.8, 5.5),
            ),
            (
                DrumKitPiece::ClosedHiHat,
                InstrumentMicrotimingRule::rush(4.5, 1.6, 5.0),
            ),
        ] {
            cfg.instrument_rules.insert(p, r);
        }
        cfg.default_rule = InstrumentMicrotimingRule::pocket(1.5, 4.5);
        cfg.fatigue_model.fast_interval_threshold_ms = 95.0;
        cfg
    }
    pub fn rule_for(&self, piece: DrumKitPiece) -> &InstrumentMicrotimingRule {
        self.instrument_rules
            .get(&piece)
            .map_or(&self.default_rule, |r| r)
    }
    pub fn validate(&self) -> Result<(), HumanizeError> {
        if self.ppq == 0 {
            return Err(HumanizeError::InvalidPpq(self.ppq));
        }
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(HumanizeError::InvalidBpm(self.bpm));
        }
        self.default_rule.validate()?;
        for rule in self.instrument_rules.values() {
            rule.validate()?;
        }
        self.gravity_curve.validate()?;
        self.fatigue_model.validate()?;
        self.limb_config.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumHitInput {
    pub hit_id: u64,
    pub piece: DrumKitPiece,
    pub tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub priority_override: Option<u8>,
    pub require_both_hands: bool,
}

impl DrumHitInput {
    pub fn new(hit_id: u64, piece: DrumKitPiece, tick: u64, velocity: u8) -> Self {
        Self {
            hit_id,
            piece,
            tick,
            duration_ticks: 120,
            velocity,
            priority_override: None,
            require_both_hands: false,
        }
    }
    pub fn effective_priority(&self) -> u8 {
        self.priority_override
            .map_or_else(|| self.piece.base_priority(), |v| v)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizedDrumHit {
    pub hit_id: u64,
    pub piece: DrumKitPiece,
    pub original_tick: u64,
    pub humanized_tick: u64,
    pub duration_ticks: u64,
    pub applied_offset_ms: f64,
    pub applied_offset_ticks: i64,
    pub original_velocity: u8,
    pub humanized_velocity: u8,
    pub beat_tier: BeatAccentTier,
    pub fatigue_factor: f64,
    pub assigned_limbs: Vec<LimbSlot>,
    pub clamped_non_negative: bool,
    pub reordered_guarded: bool,
    pub deferred_for_limb_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimbConflictKind {
    HandsOverload,
    FeetOverload,
    SameLimbRetriggerTooFast,
    BothHandsBlocked,
}

impl LimbConflictKind {
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::HandsOverload => "双臂同时超载冲突",
            Self::FeetOverload => "双脚同时超载冲突",
            Self::SameLimbRetriggerTooFast => "同肢体物理复击过快冲突",
            Self::BothHandsBlocked => "双手齐奏占用受阻冲突",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimbConflictRecord {
    pub dropped_hit_id: u64,
    pub dropped_piece: DrumKitPiece,
    pub tick: u64,
    pub conflict_kind: LimbConflictKind,
    pub competing_hit_ids: Vec<u64>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DistributionStats {
    pub count: usize,
    pub mean: f64,
    pub variance: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
}

impl DistributionStats {
    pub fn from_samples(samples: &[f64]) -> Self {
        if samples.is_empty() {
            return Self {
                count: 0,
                mean: 0.0,
                variance: 0.0,
                std_dev: 0.0,
                min: 0.0,
                max: 0.0,
            };
        }
        let n = samples.len() as f64;
        let mean = samples.iter().sum::<f64>() / n;
        let var = samples
            .iter()
            .map(|&x| (x - mean) * (x - mean))
            .sum::<f64>()
            / n;
        let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
        let max = samples.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Self {
            count: samples.len(),
            mean,
            variance: var,
            std_dev: var.sqrt(),
            min,
            max,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PieceAuditSummary {
    pub piece: DrumKitPiece,
    pub input_count: usize,
    pub kept_count: usize,
    pub dropped_count: usize,
    pub timing_offset_ms_stats: DistributionStats,
    pub mean_fatigue_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeAuditReport {
    pub seed: u64,
    pub total_input_hits: usize,
    pub total_kept_hits: usize,
    pub total_dropped_hits: usize,
    pub negative_tick_clamp_count: usize,
    pub order_guard_adjust_count: usize,
    pub limb_defer_count: usize,
    pub global_timing_offset_ms_stats: DistributionStats,
    pub global_velocity_stats: DistributionStats,
    pub per_piece_summaries: BTreeMap<DrumKitPiece, PieceAuditSummary>,
    pub conflict_counts_by_kind: BTreeMap<LimbConflictKind, usize>,
    pub conflict_records: Vec<LimbConflictRecord>,
    pub diagnostic_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HumanizeResult {
    pub hits: Vec<HumanizedDrumHit>,
    pub audit: HumanizeAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HumanizeError {
    InvalidPpq(u32),
    InvalidBpm(f64),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidVelocityRange { min: u8, max: u8 },
    InvalidParameter { field: &'static str, value: f64 },
    InvalidHitVelocity { hit_id: u64, velocity: u8 },
    DuplicateHitId(u64),
}

impl fmt::Display for HumanizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(v) => write!(f, "每四分音符分辨率（PPQ）必须大于 0，当前值：{}", v),
            Self::InvalidBpm(v) => write!(f, "速度（BPM）须位于 20.0 至 400.0 之间，当前值：{}", v),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号非法：{}/{}，分子须为 1..=32 且分母须为 2/4/8/16",
                    numerator, denominator
                )
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(
                    f,
                    "力度边界非法：最小值 {} 与最大值 {} 须满足 1..=127",
                    min, max
                )
            }
            Self::InvalidParameter { field, value } => {
                write!(f, "参数「{}」数值非法：{}", field, value)
            }
            Self::InvalidHitVelocity { hit_id, velocity } => {
                write!(
                    f,
                    "事件 #{} 力度值 {} 超出合法 MIDI 范围（1..=127）",
                    hit_id, velocity
                )
            }
            Self::DuplicateHitId(id) => write!(f, "检测到重复的打击乐事件编号：#{}", id),
        }
    }
}

impl Error for HumanizeError {}

fn check_param(field: &'static str, val: f64, lo: f64, hi: f64) -> Result<(), HumanizeError> {
    if !val.is_finite() || val < lo || val > hi {
        return Err(HumanizeError::InvalidParameter { field, value: val });
    }
    Ok(())
}

struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let mixed = z ^ (z >> 31);
        Self {
            state: if mixed == 0 {
                0xA076_1D64_78BD_642F
            } else {
                mixed
            },
        }
    }
    fn next_unit(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64) / ((1_u64 << 53) as f64)
    }
    fn sample_gaussian(&mut self, sigma: f64, max_abs: f64) -> f64 {
        if sigma <= 0.0 || max_abs <= 0.0 {
            return 0.0;
        }
        let mut acc = 0.0;
        for _ in 0..12 {
            acc += self.next_unit();
        }
        ((acc - 6.0) * sigma).clamp(-max_abs, max_abs)
    }
}

fn dist_grid(pos: u64, grid: u64) -> u64 {
    if grid == 0 {
        return pos;
    }
    let rem = pos % grid;
    rem.min(grid.saturating_sub(rem))
}

pub fn ms_to_ticks_f64(ms: f64, ppq: u32, bpm: f64) -> f64 {
    ms * (f64::from(ppq) * bpm) / 60_000.0
}

pub fn ticks_to_ms_f64(ticks: f64, ppq: u32, bpm: f64) -> f64 {
    ticks * 60_000.0 / (f64::from(ppq) * bpm)
}

#[derive(Debug, Clone)]
struct TimedCandidate {
    input: DrumHitInput,
    humanized_tick: u64,
    beat_tier: BeatAccentTier,
    velocity_jitter: f64,
    clamped_non_negative: bool,
    reordered_guarded: bool,
}

#[derive(Debug, Clone, Copy)]
struct LimbState {
    last_ms: Option<f64>,
    last_id: Option<u64>,
    fatigue: f64,
}

pub struct DrumHumanizeEngine {
    config: HumanizeSpecConfig,
}

impl DrumHumanizeEngine {
    pub fn new(config: HumanizeSpecConfig) -> Result<Self, HumanizeError> {
        config.validate()?;
        Ok(Self { config })
    }
    pub fn process(&self, inputs: &[DrumHitInput]) -> Result<HumanizeResult, HumanizeError> {
        let mut seen = BTreeSet::new();
        for h in inputs {
            if h.velocity == 0 || h.velocity > 127 {
                return Err(HumanizeError::InvalidHitVelocity {
                    hit_id: h.hit_id,
                    velocity: h.velocity,
                });
            }
            if !seen.insert(h.hit_id) {
                return Err(HumanizeError::DuplicateHitId(h.hit_id));
            }
        }
        let mut sorted = inputs.to_vec();
        sorted.sort_by_key(|h| (h.tick, h.piece, h.hit_id));
        let mut prng = DeterministicPrng::new(self.config.seed);
        let mut cands = self.stage_microtiming(&sorted, &mut prng);
        let order_cnt = self.stage_order_guard(&mut cands);
        let clamp_cnt = cands.iter().filter(|c| c.clamped_non_negative).count();
        let (hits, conflicts, defer_cnt) = self.stage_limb_and_velocity(&cands);
        let audit = self.build_audit(&sorted, &hits, conflicts, clamp_cnt, order_cnt, defer_cnt);
        Ok(HumanizeResult { hits, audit })
    }
    fn stage_microtiming(
        &self,
        inputs: &[DrumHitInput],
        prng: &mut DeterministicPrng,
    ) -> Vec<TimedCandidate> {
        let sigma = self.config.gravity_curve.velocity_jitter_sigma;
        let mut out = Vec::with_capacity(inputs.len());
        for inp in inputs {
            let rule = self.config.rule_for(inp.piece);
            let jitter = prng.sample_gaussian(rule.jitter_sigma_ms, rule.max_abs_jitter_ms);
            let raw_t = ms_to_ticks_f64(
                rule.base_offset_ms + jitter,
                self.config.ppq,
                self.config.bpm,
            )
            .round() as i64;
            let target = i128::from(inp.tick) + i128::from(raw_t);
            let clamped = target < 0
                || (!rule.allow_negative_rush_at_bar_start && inp.tick == 0 && raw_t < 0);
            out.push(TimedCandidate {
                input: inp.clone(),
                humanized_tick: if clamped { 0 } else { target as u64 },
                beat_tier: self
                    .config
                    .gravity_curve
                    .classify_tick(inp.tick, self.config.ppq),
                velocity_jitter: prng.sample_gaussian(sigma, sigma * 3.0),
                clamped_non_negative: clamped,
                reordered_guarded: false,
            });
        }
        out
    }
    fn stage_order_guard(&self, cands: &mut [TimedCandidate]) -> usize {
        if !self.config.guardrails.preserve_per_instrument_order {
            return 0;
        }
        let mut last: BTreeMap<DrumKitPiece, (u64, u64)> = BTreeMap::new();
        let mut adjusted = 0;
        let gap = self.config.guardrails.min_same_piece_gap_ticks;
        for c in cands.iter_mut() {
            if let Some(&(po, ph)) = last.get(&c.input.piece) {
                let floor = if c.input.tick > po {
                    ph.saturating_add(gap)
                } else {
                    ph
                };
                if c.humanized_tick < floor {
                    c.humanized_tick = floor;
                    c.reordered_guarded = true;
                    adjusted += 1;
                }
            }
            last.insert(c.input.piece, (c.input.tick, c.humanized_tick));
        }
        adjusted
    }
    fn stage_limb_and_velocity(
        &self,
        cands: &[TimedCandidate],
    ) -> (Vec<HumanizedDrumHit>, Vec<LimbConflictRecord>, usize) {
        let (ppq, bpm) = (self.config.ppq, self.config.bpm);
        let mut order: Vec<usize> = (0..cands.len()).collect();
        order.sort_by_key(|&i| {
            let c = &cands[i];
            (
                c.humanized_tick,
                u8::MAX - c.input.effective_priority(),
                c.input.piece,
                c.input.hit_id,
            )
        });
        let idle = LimbState {
            last_ms: None,
            last_id: None,
            fatigue: 0.0,
        };
        let mut states = BTreeMap::from([
            (LimbSlot::LeftHand, idle),
            (LimbSlot::RightHand, idle),
            (LimbSlot::LeftFoot, idle),
            (LimbSlot::RightFoot, idle),
        ]);
        let mut last_hand: BTreeMap<DrumKitPiece, LimbSlot> = BTreeMap::new();
        let mut kept = Vec::with_capacity(cands.len());
        let mut conflicts = Vec::new();
        let mut defer_cnt = 0;
        for mut batch in self.group_batches(&order, cands) {
            batch.sort_by_key(|&i| {
                let c = &cands[i];
                (
                    u8::MAX - c.input.effective_priority(),
                    c.humanized_tick,
                    c.input.piece,
                    c.input.hit_id,
                )
            });
            let mut occ: BTreeMap<LimbSlot, u64> = BTreeMap::new();
            for idx in batch {
                let c = &cands[idx];
                let hit_ms = ticks_to_ms_f64(c.humanized_tick as f64, ppq, bpm);
                let req = if c.input.require_both_hands {
                    LimbRequirement::BothHands
                } else {
                    c.input
                        .piece
                        .default_limb_requirement(self.config.limb_config.allow_double_kick)
                };
                let prev_h = last_hand.get(&c.input.piece).copied();
                let res = if !self.config.limb_config.enabled {
                    Ok((default_limbs(req), 0.0))
                } else {
                    self.allocate_hit(c, req, hit_ms, prev_h, &states, &occ)
                };
                match res {
                    Ok((limbs, defer_ms)) => {
                        let extra = if defer_ms > 0.0 {
                            defer_cnt += 1;
                            ms_to_ticks_f64(defer_ms, ppq, bpm).ceil() as u64
                        } else {
                            0
                        };
                        let ft = c.humanized_tick.saturating_add(extra);
                        let fms = ticks_to_ms_f64(ft as f64, ppq, bpm);
                        let off_t = (i128::from(ft) - i128::from(c.input.tick)) as i64;
                        let alt = matches!((prev_h, limbs.first().copied()), (Some(p), Some(cur)) if p.is_hand() && cur.is_hand() && p != cur);
                        let fatigue =
                            self.apply_fatigue(&limbs, fms, c.input.hit_id, alt, &mut states);
                        for &slot in &limbs {
                            if defer_ms == 0.0 {
                                occ.insert(slot, c.input.hit_id);
                            }
                            if slot.is_hand() {
                                last_hand.insert(c.input.piece, slot);
                            }
                        }
                        kept.push(HumanizedDrumHit {
                            hit_id: c.input.hit_id,
                            piece: c.input.piece,
                            original_tick: c.input.tick,
                            humanized_tick: ft,
                            duration_ticks: c.input.duration_ticks,
                            applied_offset_ms: ticks_to_ms_f64(off_t as f64, ppq, bpm),
                            applied_offset_ticks: off_t,
                            original_velocity: c.input.velocity,
                            humanized_velocity: self.compute_velocity(c, fatigue),
                            beat_tier: c.beat_tier,
                            fatigue_factor: fatigue,
                            assigned_limbs: limbs,
                            clamped_non_negative: c.clamped_non_negative,
                            reordered_guarded: c.reordered_guarded,
                            deferred_for_limb_ms: defer_ms,
                        });
                    }
                    Err(record) => conflicts.push(record),
                }
            }
        }
        kept.sort_by_key(|h| (h.humanized_tick, h.piece, h.hit_id));
        conflicts.sort_by_key(|c| (c.tick, c.dropped_hit_id));
        (kept, conflicts, defer_cnt)
    }
    fn group_batches(&self, order: &[usize], cands: &[TimedCandidate]) -> Vec<Vec<usize>> {
        let win = self.config.limb_config.simultaneous_window_ms;
        let mut out = Vec::new();
        let mut cur = Vec::new();
        let mut anchor = 0.0_f64;
        for &i in order {
            let ms = ticks_to_ms_f64(
                cands[i].humanized_tick as f64,
                self.config.ppq,
                self.config.bpm,
            );
            if cur.is_empty() {
                anchor = ms;
                cur.push(i);
            } else if (ms - anchor) <= win {
                cur.push(i);
            } else {
                out.push(cur);
                cur = vec![i];
                anchor = ms;
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }
    fn slot_wait(
        &self,
        slot: LimbSlot,
        ms: f64,
        states: &BTreeMap<LimbSlot, LimbState>,
        occ: &BTreeMap<LimbSlot, u64>,
    ) -> (bool, f64, Option<u64>) {
        let cfg = &self.config.limb_config;
        if let Some(&id) = occ.get(&slot) {
            return (
                true,
                cfg.simultaneous_window_ms
                    .max(cfg.same_limb_min_retrigger_ms),
                Some(id),
            );
        }
        if let Some(st) = states.get(&slot) {
            if let Some(prev) = st.last_ms {
                let dt = ms - prev;
                if dt < cfg.same_limb_min_retrigger_ms {
                    return (
                        false,
                        (cfg.same_limb_min_retrigger_ms - dt).max(0.0),
                        st.last_id,
                    );
                }
            }
        }
        (false, 0.0, None)
    }
    fn allocate_hit(
        &self,
        cand: &TimedCandidate,
        req: LimbRequirement,
        ms: f64,
        prev_h: Option<LimbSlot>,
        states: &BTreeMap<LimbSlot, LimbState>,
        occ: &BTreeMap<LimbSlot, u64>,
    ) -> Result<(Vec<LimbSlot>, f64), LimbConflictRecord> {
        let inp = &cand.input;
        let cfg = &self.config.limb_config;
        if req == LimbRequirement::BothHands {
            let (lo, lw, li) = self.slot_wait(LimbSlot::LeftHand, ms, states, occ);
            let (ro, rw, ri) = self.slot_wait(LimbSlot::RightHand, ms, states, occ);
            let mw = lw.max(rw);
            if !lo && !ro && mw == 0.0 {
                return Ok((vec![LimbSlot::LeftHand, LimbSlot::RightHand], 0.0));
            }
            if cfg.resolution_policy == ConflictResolutionPolicy::DeferWithinWindow
                && mw <= cfg.same_limb_min_retrigger_ms
            {
                return Ok((vec![LimbSlot::LeftHand, LimbSlot::RightHand], mw));
            }
            let comp: Vec<u64> = [li, ri].into_iter().flatten().collect();
            return Err(LimbConflictRecord {
                dropped_hit_id: inp.hit_id,
                dropped_piece: inp.piece,
                tick: cand.humanized_tick,
                conflict_kind: LimbConflictKind::BothHandsBlocked,
                competing_hit_ids: comp,
                reason_zh: format!(
                    "事件 #{}（{}）需要双手齐奏，但时间窗内手臂已被占用，已剔除",
                    inp.hit_id,
                    inp.piece.chinese_name()
                ),
            });
        }
        let (slots, overload): (&[LimbSlot], LimbConflictKind) = match req {
            LimbRequirement::RightFootOnly => {
                (&[LimbSlot::RightFoot], LimbConflictKind::FeetOverload)
            }
            LimbRequirement::LeftFootOnly => {
                (&[LimbSlot::LeftFoot], LimbConflictKind::FeetOverload)
            }
            LimbRequirement::EitherFoot => (
                &[LimbSlot::RightFoot, LimbSlot::LeftFoot],
                LimbConflictKind::FeetOverload,
            ),
            LimbRequirement::EitherHand(pref) => {
                let left_first = match prev_h {
                    Some(LimbSlot::RightHand) => true,
                    Some(LimbSlot::LeftHand) => false,
                    _ => match pref {
                        HandPreference::PreferLeft => true,
                        HandPreference::PreferRight => false,
                        HandPreference::Neutral => {
                            states.get(&LimbSlot::LeftHand).map_or(0.0, |s| s.fatigue)
                                < states.get(&LimbSlot::RightHand).map_or(0.0, |s| s.fatigue)
                        }
                    },
                };
                (
                    if left_first {
                        &[LimbSlot::LeftHand, LimbSlot::RightHand]
                    } else {
                        &[LimbSlot::RightHand, LimbSlot::LeftHand]
                    },
                    LimbConflictKind::HandsOverload,
                )
            }
            LimbRequirement::BothHands => (&[], LimbConflictKind::BothHandsBlocked),
        };
        let mut best_defer: Option<(LimbSlot, f64)> = None;
        let mut any_occ = false;
        let mut comp = Vec::new();
        for &slot in slots {
            let (o, w, oid) = self.slot_wait(slot, ms, states, occ);
            if !o && w == 0.0 {
                return Ok((vec![slot], 0.0));
            }
            any_occ |= o;
            if let Some(id) = oid {
                if !comp.contains(&id) {
                    comp.push(id);
                }
            }
            if w > 0.0 && best_defer.map_or(true, |(_, bw)| w < bw) {
                best_defer = Some((slot, w));
            }
        }
        if cfg.resolution_policy == ConflictResolutionPolicy::DeferWithinWindow {
            if let Some((slot, w)) = best_defer {
                if w <= cfg.same_limb_min_retrigger_ms {
                    return Ok((vec![slot], w));
                }
            }
        }
        let kind = if any_occ {
            overload
        } else {
            LimbConflictKind::SameLimbRetriggerTooFast
        };
        let reason_zh = if any_occ {
            format!(
                "事件 #{}（{}）触发{}：并发窗 {:.1} 毫秒内肢体已占满，已剔除",
                inp.hit_id,
                inp.piece.chinese_name(),
                kind.chinese_name(),
                cfg.simultaneous_window_ms
            )
        } else {
            format!(
                "事件 #{}（{}）触发{}：距同肢体上次击打不足 {:.1} 毫秒，已剔除",
                inp.hit_id,
                inp.piece.chinese_name(),
                kind.chinese_name(),
                cfg.same_limb_min_retrigger_ms
            )
        };
        Err(LimbConflictRecord {
            dropped_hit_id: inp.hit_id,
            dropped_piece: inp.piece,
            tick: cand.humanized_tick,
            conflict_kind: kind,
            competing_hit_ids: comp,
            reason_zh,
        })
    }
    fn compute_velocity(&self, c: &TimedCandidate, fatigue: f64) -> u8 {
        let gc = &self.config.gravity_curve;
        let fm = &self.config.fatigue_model;
        let raw = (f64::from(c.input.velocity) * gc.gain_for_tier(c.beat_tier) + c.velocity_jitter)
            * fatigue;
        let lo = if fm.enabled {
            gc.min_velocity.max(fm.min_effective_velocity)
        } else {
            gc.min_velocity
        };
        let hi = gc.max_velocity;
        raw.round()
            .clamp(f64::from(lo.min(hi)), f64::from(hi))
            .clamp(1.0, 127.0) as u8
    }
    fn apply_fatigue(
        &self,
        limbs: &[LimbSlot],
        hit_ms: f64,
        hit_id: u64,
        alt: bool,
        states: &mut BTreeMap<LimbSlot, LimbState>,
    ) -> f64 {
        let m = &self.config.fatigue_model;
        let mut worst = 0.0_f64;
        for &slot in limbs {
            if let Some(st) = states.get_mut(&slot) {
                if m.enabled {
                    if let Some(prev) = st.last_ms {
                        let dt = (hit_ms - prev).max(0.0);
                        st.fatigue *= (-dt / m.recovery_tau_ms).exp();
                        if dt <= m.fast_interval_threshold_ms {
                            let rel = if alt && slot.is_hand() {
                                m.alternate_hand_relief
                            } else {
                                1.0
                            };
                            let spd = 1.0 - (dt / m.fast_interval_threshold_ms).clamp(0.0, 1.0);
                            st.fatigue = (st.fatigue + m.fatigue_per_hit * (0.5 + 0.5 * spd) * rel)
                                .clamp(0.0, 1.0);
                        }
                    }
                    worst = worst.max(st.fatigue);
                }
                st.last_ms = Some(hit_ms);
                st.last_id = Some(hit_id);
            }
        }
        if m.enabled {
            (1.0 - worst * m.max_fatigue_attenuation).clamp(0.1, 1.0)
        } else {
            1.0
        }
    }
    fn build_audit(
        &self,
        inputs: &[DrumHitInput],
        kept: &[HumanizedDrumHit],
        conflicts: Vec<LimbConflictRecord>,
        clamp_cnt: usize,
        order_cnt: usize,
        defer_cnt: usize,
    ) -> HumanizeAuditReport {
        let mut in_map: BTreeMap<DrumKitPiece, usize> = BTreeMap::new();
        for i in inputs {
            *in_map.entry(i.piece).or_insert(0) += 1;
        }
        let mut drop_map: BTreeMap<DrumKitPiece, usize> = BTreeMap::new();
        let mut kind_map: BTreeMap<LimbConflictKind, usize> = BTreeMap::new();
        for r in &conflicts {
            *drop_map.entry(r.dropped_piece).or_insert(0) += 1;
            *kind_map.entry(r.conflict_kind).or_insert(0) += 1;
        }
        let mut g_off = Vec::with_capacity(kept.len());
        let mut g_vel = Vec::with_capacity(kept.len());
        let mut p_off: BTreeMap<DrumKitPiece, Vec<f64>> = BTreeMap::new();
        let mut p_fat: BTreeMap<DrumKitPiece, f64> = BTreeMap::new();
        for h in kept {
            g_off.push(h.applied_offset_ms);
            g_vel.push(f64::from(h.humanized_velocity));
            p_off.entry(h.piece).or_default().push(h.applied_offset_ms);
            *p_fat.entry(h.piece).or_insert(0.0) += h.fatigue_factor;
        }
        let mut per_piece = BTreeMap::new();
        for (&piece, &in_cnt) in &in_map {
            let offs = p_off.get(&piece).map_or(&[][..], Vec::as_slice);
            let kc = offs.len();
            let dc = drop_map.get(&piece).copied().map_or(0, |v| v);
            let mf = if kc > 0 {
                p_fat.get(&piece).copied().map_or(1.0, |s| s / (kc as f64))
            } else {
                1.0
            };
            per_piece.insert(
                piece,
                PieceAuditSummary {
                    piece,
                    input_count: in_cnt,
                    kept_count: kc,
                    dropped_count: dc,
                    timing_offset_ms_stats: DistributionStats::from_samples(offs),
                    mean_fatigue_factor: mf,
                },
            );
        }
        let off_stats = DistributionStats::from_samples(&g_off);
        let summary = format!(
            "打击乐人性化审计完成（种子 {}）：输入 {} 个，保留 {} 个，冲突剔除 {} 个；偏移均值 {:.2} 毫秒（标准差 {:.2} 毫秒），钳位 {} 次，防倒序 {} 次，微推迟 {} 次。",
            self.config.seed,
            inputs.len(),
            kept.len(),
            conflicts.len(),
            off_stats.mean,
            off_stats.std_dev,
            clamp_cnt,
            order_cnt,
            defer_cnt
        );
        HumanizeAuditReport {
            seed: self.config.seed,
            total_input_hits: inputs.len(),
            total_kept_hits: kept.len(),
            total_dropped_hits: conflicts.len(),
            negative_tick_clamp_count: clamp_cnt,
            order_guard_adjust_count: order_cnt,
            limb_defer_count: defer_cnt,
            global_timing_offset_ms_stats: off_stats,
            global_velocity_stats: DistributionStats::from_samples(&g_vel),
            per_piece_summaries: per_piece,
            conflict_counts_by_kind: kind_map,
            conflict_records: conflicts,
            diagnostic_summary_zh: summary,
        }
    }
}

fn default_limbs(req: LimbRequirement) -> Vec<LimbSlot> {
    match req {
        LimbRequirement::RightFootOnly | LimbRequirement::EitherFoot => vec![LimbSlot::RightFoot],
        LimbRequirement::LeftFootOnly => vec![LimbSlot::LeftFoot],
        LimbRequirement::EitherHand(HandPreference::PreferLeft) => vec![LimbSlot::LeftHand],
        LimbRequirement::EitherHand(_) => vec![LimbSlot::RightHand],
        LimbRequirement::BothHands => vec![LimbSlot::LeftHand, LimbSlot::RightHand],
    }
}

#[cfg(test)]
mod tests;
