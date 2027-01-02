use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_ATTACK_DECAY_MS: f64 = 60_000.0;
const MAX_RELEASE_MS: f64 = 120_000.0;
const MAX_CURVE_TENSION: f64 = 20.0;
const MIN_STEAL_FADE_MS: f64 = 0.5;
const MAX_STEAL_FADE_MS: f64 = 200.0;
const MIN_DECLICK_MS: f64 = 0.5;
const MAX_DECLICK_MS: f64 = 50.0;
const MIN_TRUNCATION_FLOOR: f64 = 1e-6;
const MAX_TRUNCATION_FLOOR: f64 = 0.1;
const MIN_CLICK_THRESHOLD: f64 = 1e-4;
const MAX_CLICK_THRESHOLD: f64 = 0.5;
const MIN_VELOCITY_GAMMA: f64 = 0.1;
const MAX_VELOCITY_GAMMA: f64 = 10.0;
const MAX_LEGATO_SLEW_MS: f64 = 500.0;
const MIN_TIME_SCALE_FACTOR: f64 = 0.1;
const MAX_TIME_SCALE_FACTOR: f64 = 4.0;
const TENSION_LINEAR_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Linear,
    Exponential { tension: f64 },
    Logarithmic { tension: f64 },
}

impl CurveShape {
    pub fn validate(self) -> Result<(), AdsrSpecError> {
        match self {
            Self::Linear => Ok(()),
            Self::Exponential { tension } | Self::Logarithmic { tension } => {
                if !tension.is_finite() || tension <= 0.0 || tension > MAX_CURVE_TENSION {
                    Err(AdsrSpecError::InvalidCurveTension { tension })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn evaluate(self, progress: f64) -> f64 {
        let clamped = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let shaped = match self {
            Self::Linear => clamped,
            Self::Exponential { tension } => {
                if !tension.is_finite() || tension <= TENSION_LINEAR_EPSILON {
                    clamped
                } else {
                    let denom = tension.exp() - 1.0;
                    if denom.abs() <= TENSION_LINEAR_EPSILON {
                        clamped
                    } else {
                        ((tension * clamped).exp() - 1.0) / denom
                    }
                }
            }
            Self::Logarithmic { tension } => {
                if !tension.is_finite() || tension <= TENSION_LINEAR_EPSILON {
                    clamped
                } else {
                    let denom = (1.0 + tension).ln();
                    if denom.abs() <= TENSION_LINEAR_EPSILON {
                        clamped
                    } else {
                        (1.0 + tension * clamped).ln() / denom
                    }
                }
            }
        };
        shaped.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    FastFadeOut,
}

impl EnvelopeStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Attack => "起音",
            Self::Decay => "衰减",
            Self::Sustain => "延音",
            Self::Release => "释放",
            Self::FastFadeOut => "快速淡出保护",
        }
    }

    pub fn is_active_sounding(self) -> bool {
        matches!(self, Self::Attack | Self::Decay | Self::Sustain)
    }

    pub fn is_releasing(self) -> bool {
        matches!(self, Self::Release | Self::FastFadeOut)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetriggerMode {
    AnalogContinue,
    HardResetWithDeclick,
    HardResetImmediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackTimeScaling {
    FullDuration,
    ProportionalRemaining,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegatoPolicy {
    Disabled,
    SkipAttackHoldGate,
    RetriggerFromCurrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotePriority {
    LastNote,
    LowestNote,
    HighestNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealStrategy {
    OldestReleasingFirst,
    QuietestVoiceFirst,
    OldestActiveFirst,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrStageCurves {
    pub attack: CurveShape,
    pub decay: CurveShape,
    pub release: CurveShape,
}

impl Default for AdsrStageCurves {
    fn default() -> Self {
        Self {
            attack: CurveShape::Logarithmic { tension: 3.0 },
            decay: CurveShape::Exponential { tension: 3.5 },
            release: CurveShape::Exponential { tension: 4.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityModulationSpec {
    pub level_sensitivity: f64,
    pub attack_time_sensitivity: f64,
    pub release_time_sensitivity: f64,
    pub velocity_curve_gamma: f64,
    pub legato_level_slew_ms: f64,
}

impl Default for VelocityModulationSpec {
    fn default() -> Self {
        Self {
            level_sensitivity: 0.75,
            attack_time_sensitivity: -0.35,
            release_time_sensitivity: 0.15,
            velocity_curve_gamma: 1.0,
            legato_level_slew_ms: 8.0,
        }
    }
}

impl VelocityModulationSpec {
    pub fn validate(&self) -> Result<(), AdsrSpecError> {
        if !self.level_sensitivity.is_finite()
            || self.level_sensitivity < 0.0
            || self.level_sensitivity > 1.0
        {
            return Err(AdsrSpecError::InvalidVelocitySensitivity {
                field_zh: "电平力度灵敏度",
                value: self.level_sensitivity,
            });
        }
        if !self.attack_time_sensitivity.is_finite()
            || self.attack_time_sensitivity < -1.0
            || self.attack_time_sensitivity > 1.0
        {
            return Err(AdsrSpecError::InvalidVelocitySensitivity {
                field_zh: "起音时长力度灵敏度",
                value: self.attack_time_sensitivity,
            });
        }
        if !self.release_time_sensitivity.is_finite()
            || self.release_time_sensitivity < -1.0
            || self.release_time_sensitivity > 1.0
        {
            return Err(AdsrSpecError::InvalidVelocitySensitivity {
                field_zh: "释放时长力度灵敏度",
                value: self.release_time_sensitivity,
            });
        }
        if !self.velocity_curve_gamma.is_finite()
            || self.velocity_curve_gamma < MIN_VELOCITY_GAMMA
            || self.velocity_curve_gamma > MAX_VELOCITY_GAMMA
        {
            return Err(AdsrSpecError::InvalidVelocityGamma {
                gamma: self.velocity_curve_gamma,
            });
        }
        if !self.legato_level_slew_ms.is_finite()
            || self.legato_level_slew_ms < 0.0
            || self.legato_level_slew_ms > MAX_LEGATO_SLEW_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "连奏电平平滑过渡",
                duration_ms: self.legato_level_slew_ms,
            });
        }
        Ok(())
    }

    pub fn curved_velocity(&self, raw_velocity: f64) -> f64 {
        let clamped = raw_velocity.clamp(0.0, 1.0);
        clamped.powf(self.velocity_curve_gamma).clamp(0.0, 1.0)
    }

    pub fn modulated_peak(&self, raw_velocity: f64) -> f64 {
        let curved = self.curved_velocity(raw_velocity);
        ((1.0 - self.level_sensitivity) + self.level_sensitivity * curved).clamp(0.0, 1.0)
    }

    pub fn modulated_attack_ms(&self, base_attack_ms: f64, raw_velocity: f64) -> f64 {
        let curved = self.curved_velocity(raw_velocity);
        let factor = (1.0 + self.attack_time_sensitivity * (curved - 0.5) * 1.5)
            .clamp(MIN_TIME_SCALE_FACTOR, MAX_TIME_SCALE_FACTOR);
        (base_attack_ms * factor).clamp(0.0, MAX_ATTACK_DECAY_MS)
    }

    pub fn modulated_release_ms(&self, base_release_ms: f64, raw_velocity: f64) -> f64 {
        let curved = self.curved_velocity(raw_velocity);
        let factor = (1.0 + self.release_time_sensitivity * (curved - 0.5) * 1.5)
            .clamp(MIN_TIME_SCALE_FACTOR, MAX_TIME_SCALE_FACTOR);
        (base_release_ms * factor).clamp(0.0, MAX_RELEASE_MS)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StealProtectionSpec {
    pub strategy: VoiceStealStrategy,
    pub steal_fade_ms: f64,
    pub declick_ms: f64,
    pub release_truncation_floor: f64,
    pub click_step_threshold: f64,
    pub allow_hard_step_click: bool,
}

impl Default for StealProtectionSpec {
    fn default() -> Self {
        Self {
            strategy: VoiceStealStrategy::OldestReleasingFirst,
            steal_fade_ms: 5.0,
            declick_ms: 2.5,
            release_truncation_floor: 1e-4,
            click_step_threshold: 0.05,
            allow_hard_step_click: false,
        }
    }
}

impl StealProtectionSpec {
    pub fn validate(&self) -> Result<(), AdsrSpecError> {
        if !self.steal_fade_ms.is_finite()
            || self.steal_fade_ms < MIN_STEAL_FADE_MS
            || self.steal_fade_ms > MAX_STEAL_FADE_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "声部窃取快速淡出",
                duration_ms: self.steal_fade_ms,
            });
        }
        if !self.declick_ms.is_finite()
            || self.declick_ms < MIN_DECLICK_MS
            || self.declick_ms > MAX_DECLICK_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "硬重触发去咔嗒淡出",
                duration_ms: self.declick_ms,
            });
        }
        if !self.release_truncation_floor.is_finite()
            || self.release_truncation_floor < MIN_TRUNCATION_FLOOR
            || self.release_truncation_floor > MAX_TRUNCATION_FLOOR
        {
            return Err(AdsrSpecError::InvalidTruncationFloor {
                floor: self.release_truncation_floor,
            });
        }
        if !self.click_step_threshold.is_finite()
            || self.click_step_threshold < MIN_CLICK_THRESHOLD
            || self.click_step_threshold > MAX_CLICK_THRESHOLD
        {
            return Err(AdsrSpecError::InvalidClickThreshold {
                threshold: self.click_step_threshold,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdsrSpec {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain_level: f64,
    pub release_ms: f64,
    pub curves: AdsrStageCurves,
    pub retrigger_mode: RetriggerMode,
    pub attack_time_scaling: AttackTimeScaling,
    pub legato_policy: LegatoPolicy,
    pub note_priority: NotePriority,
    pub velocity_mod: VelocityModulationSpec,
    pub steal_protection: StealProtectionSpec,
}

impl Default for AdsrSpec {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            attack_ms: 15.0,
            decay_ms: 120.0,
            sustain_level: 0.7,
            release_ms: 180.0,
            curves: AdsrStageCurves::default(),
            retrigger_mode: RetriggerMode::AnalogContinue,
            attack_time_scaling: AttackTimeScaling::ProportionalRemaining,
            legato_policy: LegatoPolicy::SkipAttackHoldGate,
            note_priority: NotePriority::LastNote,
            velocity_mod: VelocityModulationSpec::default(),
            steal_protection: StealProtectionSpec::default(),
        }
    }
}

impl AdsrSpec {
    pub fn validate(&self) -> Result<(), AdsrSpecError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(AdsrSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < 0.0
            || self.attack_ms > MAX_ATTACK_DECAY_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "起音",
                duration_ms: self.attack_ms,
            });
        }
        if !self.decay_ms.is_finite() || self.decay_ms < 0.0 || self.decay_ms > MAX_ATTACK_DECAY_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "衰减",
                duration_ms: self.decay_ms,
            });
        }
        if !self.sustain_level.is_finite() || self.sustain_level < 0.0 || self.sustain_level > 1.0 {
            return Err(AdsrSpecError::InvalidSustainLevel {
                sustain_level: self.sustain_level,
            });
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 || self.release_ms > MAX_RELEASE_MS
        {
            return Err(AdsrSpecError::InvalidDurationMs {
                stage_zh: "释放",
                duration_ms: self.release_ms,
            });
        }
        self.curves.attack.validate()?;
        self.curves.decay.validate()?;
        self.curves.release.validate()?;
        self.velocity_mod.validate()?;
        self.steal_protection.validate()?;
        if self.retrigger_mode == RetriggerMode::HardResetImmediate
            && !self.steal_protection.allow_hard_step_click
        {
            return Err(AdsrSpecError::HardResetClickDisallowed);
        }
        Ok(())
    }

    pub fn ms_to_samples(&self, duration_ms: f64) -> usize {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return 0;
        }
        let raw = (duration_ms * 0.001 * self.sample_rate_hz).round();
        if raw <= 0.0 { 0 } else { raw as usize }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdsrSpecError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidDurationMs {
        stage_zh: &'static str,
        duration_ms: f64,
    },
    InvalidSustainLevel {
        sustain_level: f64,
    },
    InvalidCurveTension {
        tension: f64,
    },
    InvalidVelocitySensitivity {
        field_zh: &'static str,
        value: f64,
    },
    InvalidVelocityGamma {
        gamma: f64,
    },
    InvalidTruncationFloor {
        floor: f64,
    },
    InvalidClickThreshold {
        threshold: f64,
    },
    InvalidVelocityValue {
        velocity: f64,
    },
    InvalidVoiceCapacity {
        max_voices: usize,
    },
    HardResetClickDisallowed,
    UnknownVoiceId {
        voice_id: u32,
    },
}

impl fmt::Display for AdsrSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
            ),
            Self::InvalidDurationMs {
                stage_zh,
                duration_ms,
            } => write!(f, "{stage_zh}时长无效：{duration_ms} 毫秒，超出允许范围"),
            Self::InvalidSustainLevel { sustain_level } => {
                write!(f, "延音电平无效：{sustain_level}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidCurveTension { tension } => write!(
                f,
                "包络曲率张力无效：{tension}，必须为有限正数且不超过 {MAX_CURVE_TENSION}"
            ),
            Self::InvalidVelocitySensitivity { field_zh, value } => {
                write!(f, "{field_zh}无效：{value}，超出允许区间")
            }
            Self::InvalidVelocityGamma { gamma } => write!(
                f,
                "力度曲线伽马值无效：{gamma}，必须在 {MIN_VELOCITY_GAMMA} 至 {MAX_VELOCITY_GAMMA} 之间"
            ),
            Self::InvalidTruncationFloor { floor } => write!(
                f,
                "释放截断底噪阈值无效：{floor}，必须在 {MIN_TRUNCATION_FLOOR} 至 {MAX_TRUNCATION_FLOOR} 之间"
            ),
            Self::InvalidClickThreshold { threshold } => write!(
                f,
                "咔嗒声步进跳变阈值无效：{threshold}，必须在 {MIN_CLICK_THRESHOLD} 至 {MAX_CLICK_THRESHOLD} 之间"
            ),
            Self::InvalidVelocityValue { velocity } => {
                write!(f, "音符力度无效：{velocity}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidVoiceCapacity { max_voices } => {
                write!(f, "复音声部上限无效：{max_voices}，至少需要 1 个声部")
            }
            Self::HardResetClickDisallowed => write!(
                f,
                "已禁止无淡出硬重触发跳变：请启用去咔嗒淡出模式或显式开启允许硬跳变标志"
            ),
            Self::UnknownVoiceId { voice_id } => {
                write!(f, "未找到指定声部编号：{voice_id}")
            }
        }
    }
}

impl Error for AdsrSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerOutcome {
    FreshAttack,
    AnalogRetriggerFromCurrent,
    DeclickFadeThenAttack,
    HardResetImmediateAttack,
    LegatoAttackSkipped,
    LegatoRetriggerFromCurrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseOutcome {
    EnteredRelease,
    LegatoFallbackToHeldNote { pitch: u8 },
    IgnoredPitchNotHeld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealFadeOutcome {
    StartedFastFadeOut,
    ImmediateAttackFromNearZero,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContinuityAuditReport {
    pub rendered_samples: u64,
    pub max_step_delta: f64,
    pub click_violations: u64,
    pub retrigger_count: u64,
    pub legato_skips: u64,
    pub steal_fades: u64,
    pub truncation_snaps: u64,
    pub diagnostics: Vec<String>,
}

impl Default for ContinuityAuditReport {
    fn default() -> Self {
        Self {
            rendered_samples: 0,
            max_step_delta: 0.0,
            click_violations: 0,
            retrigger_count: 0,
            legato_skips: 0,
            steal_fades: 0,
            truncation_snaps: 0,
            diagnostics: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct HeldNote {
    pitch: u8,
    velocity: f64,
    order: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingNote {
    pitch: u8,
    velocity: f64,
}

#[derive(Debug, Clone)]
pub struct AdsrEnvelopeVoice {
    spec: AdsrSpec,
    stage: EnvelopeStage,
    current_level: f64,
    previous_sample_level: f64,
    stage_start_level: f64,
    stage_elapsed_samples: usize,
    stage_total_samples: usize,
    target_peak_level: f64,
    target_sustain_level: f64,
    active_velocity: f64,
    sustain_slew_start_level: f64,
    sustain_slew_elapsed: usize,
    sustain_slew_total: usize,
    held_notes: BTreeMap<u8, HeldNote>,
    active_pitch: Option<u8>,
    last_sounding_pitch: Option<u8>,
    note_sequence: u64,
    pending_note: Option<PendingNote>,
    audit: ContinuityAuditReport,
}

impl AdsrEnvelopeVoice {
    pub fn new(spec: AdsrSpec) -> Result<Self, AdsrSpecError> {
        spec.validate()?;
        Ok(Self {
            spec,
            stage: EnvelopeStage::Idle,
            current_level: 0.0,
            previous_sample_level: 0.0,
            stage_start_level: 0.0,
            stage_elapsed_samples: 0,
            stage_total_samples: 0,
            target_peak_level: 1.0,
            target_sustain_level: spec.sustain_level,
            active_velocity: 1.0,
            sustain_slew_start_level: 0.0,
            sustain_slew_elapsed: 0,
            sustain_slew_total: 0,
            held_notes: BTreeMap::new(),
            active_pitch: None,
            last_sounding_pitch: None,
            note_sequence: 0,
            pending_note: None,
            audit: ContinuityAuditReport::default(),
        })
    }

    pub fn spec(&self) -> AdsrSpec {
        self.spec
    }

    pub fn stage(&self) -> EnvelopeStage {
        self.stage
    }

    pub fn current_level(&self) -> f64 {
        self.current_level
    }

    pub fn active_pitch(&self) -> Option<u8> {
        self.active_pitch
    }

    pub fn sounding_pitch(&self) -> Option<u8> {
        self.active_pitch.or(self.last_sounding_pitch)
    }

    pub fn held_pitches(&self) -> BTreeSet<u8> {
        self.held_notes.keys().copied().collect()
    }

    pub fn is_gate_open(&self) -> bool {
        !self.held_notes.is_empty()
    }

    pub fn is_idle(&self) -> bool {
        self.stage == EnvelopeStage::Idle && self.pending_note.is_none()
    }

    pub fn audit_report(&self) -> &ContinuityAuditReport {
        &self.audit
    }

    pub fn note_on(&mut self, pitch: u8, velocity: f64) -> Result<TriggerOutcome, AdsrSpecError> {
        if !velocity.is_finite() || velocity < 0.0 || velocity > 1.0 {
            return Err(AdsrSpecError::InvalidVelocityValue { velocity });
        }
        let had_held_gate = !self.held_notes.is_empty();
        self.note_sequence = self.note_sequence.saturating_add(1);
        self.held_notes.insert(
            pitch,
            HeldNote {
                pitch,
                velocity,
                order: self.note_sequence,
            },
        );
        self.active_pitch = self.select_priority_pitch();
        self.last_sounding_pitch = self.active_pitch;
        self.pending_note = None;

        if had_held_gate && self.stage.is_active_sounding() {
            match self.spec.legato_policy {
                LegatoPolicy::SkipAttackHoldGate => {
                    self.apply_legato_velocity_slew(velocity);
                    self.audit.legato_skips = self.audit.legato_skips.saturating_add(1);
                    return Ok(TriggerOutcome::LegatoAttackSkipped);
                }
                LegatoPolicy::RetriggerFromCurrent => {
                    self.begin_attack_from(self.current_level, velocity);
                    self.audit.retrigger_count = self.audit.retrigger_count.saturating_add(1);
                    return Ok(TriggerOutcome::LegatoRetriggerFromCurrent);
                }
                LegatoPolicy::Disabled => {}
            }
        }

        if self.stage == EnvelopeStage::Idle
            && self.current_level <= self.spec.steal_protection.release_truncation_floor
        {
            self.begin_attack_from(0.0, velocity);
            return Ok(TriggerOutcome::FreshAttack);
        }

        self.audit.retrigger_count = self.audit.retrigger_count.saturating_add(1);
        match self.spec.retrigger_mode {
            RetriggerMode::AnalogContinue => {
                self.begin_attack_from(self.current_level, velocity);
                Ok(TriggerOutcome::AnalogRetriggerFromCurrent)
            }
            RetriggerMode::HardResetWithDeclick => {
                if self.current_level <= self.spec.steal_protection.click_step_threshold {
                    self.begin_attack_from(0.0, velocity);
                    Ok(TriggerOutcome::FreshAttack)
                } else {
                    self.pending_note = Some(PendingNote { pitch, velocity });
                    self.begin_fast_fade_out(self.spec.steal_protection.declick_ms);
                    Ok(TriggerOutcome::DeclickFadeThenAttack)
                }
            }
            RetriggerMode::HardResetImmediate => {
                let jump = self.current_level.abs();
                if jump > self.spec.steal_protection.click_step_threshold {
                    self.audit.click_violations = self.audit.click_violations.saturating_add(1);
                    self.audit.diagnostics.push(format!(
                        "硬重触发产生瞬间电平跳变：{jump:.4} 超过阈值 {:.4}",
                        self.spec.steal_protection.click_step_threshold
                    ));
                }
                self.current_level = 0.0;
                self.begin_attack_from(0.0, velocity);
                Ok(TriggerOutcome::HardResetImmediateAttack)
            }
        }
    }

    pub fn note_off(&mut self, pitch: u8) -> ReleaseOutcome {
        if self.held_notes.remove(&pitch).is_none() {
            return ReleaseOutcome::IgnoredPitchNotHeld;
        }
        if let Some(next_pitch) = self.select_priority_pitch() {
            self.active_pitch = Some(next_pitch);
            if let Some(next_note) = self.held_notes.get(&next_pitch).copied() {
                if self.spec.legato_policy == LegatoPolicy::SkipAttackHoldGate
                    && self.stage.is_active_sounding()
                {
                    self.apply_legato_velocity_slew(next_note.velocity);
                }
            }
            return ReleaseOutcome::LegatoFallbackToHeldNote { pitch: next_pitch };
        }
        self.active_pitch = None;
        self.pending_note = None;
        if self.stage != EnvelopeStage::Idle && self.stage != EnvelopeStage::FastFadeOut {
            self.begin_release();
        }
        ReleaseOutcome::EnteredRelease
    }

    pub fn force_steal_for_note(
        &mut self,
        pitch: u8,
        velocity: f64,
    ) -> Result<StealFadeOutcome, AdsrSpecError> {
        if !velocity.is_finite() || velocity < 0.0 || velocity > 1.0 {
            return Err(AdsrSpecError::InvalidVelocityValue { velocity });
        }
        self.held_notes.clear();
        self.note_sequence = self.note_sequence.saturating_add(1);
        self.held_notes.insert(
            pitch,
            HeldNote {
                pitch,
                velocity,
                order: self.note_sequence,
            },
        );
        self.active_pitch = Some(pitch);
        self.last_sounding_pitch = Some(pitch);
        self.audit.steal_fades = self.audit.steal_fades.saturating_add(1);

        if self.current_level <= self.spec.steal_protection.release_truncation_floor {
            self.pending_note = None;
            self.current_level = 0.0;
            self.begin_attack_from(0.0, velocity);
            Ok(StealFadeOutcome::ImmediateAttackFromNearZero)
        } else {
            self.pending_note = Some(PendingNote { pitch, velocity });
            self.begin_fast_fade_out(self.spec.steal_protection.steal_fade_ms);
            Ok(StealFadeOutcome::StartedFastFadeOut)
        }
    }

    pub fn force_fast_fade_out(&mut self) -> bool {
        self.held_notes.clear();
        self.active_pitch = None;
        self.pending_note = None;
        if self.stage == EnvelopeStage::Idle
            && self.current_level <= self.spec.steal_protection.release_truncation_floor
        {
            self.current_level = 0.0;
            return false;
        }
        self.audit.steal_fades = self.audit.steal_fades.saturating_add(1);
        self.begin_fast_fade_out(self.spec.steal_protection.steal_fade_ms);
        true
    }

    pub fn next_sample(&mut self) -> f64 {
        let level = match self.stage {
            EnvelopeStage::Idle => 0.0,
            EnvelopeStage::Attack => self.step_attack(),
            EnvelopeStage::Decay => self.step_decay(),
            EnvelopeStage::Sustain => self.step_sustain(),
            EnvelopeStage::Release => self.step_release(),
            EnvelopeStage::FastFadeOut => self.step_fast_fade_out(),
        };
        self.current_level = level.clamp(0.0, 1.0);
        self.record_sample_continuity(self.current_level);
        self.current_level
    }

    pub fn render_block(&mut self, frame_count: usize) -> Vec<f64> {
        let mut output = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            output.push(self.next_sample());
        }
        output
    }

    fn select_priority_pitch(&self) -> Option<u8> {
        match self.spec.note_priority {
            NotePriority::LowestNote => self.held_notes.keys().next().copied(),
            NotePriority::HighestNote => self.held_notes.keys().next_back().copied(),
            NotePriority::LastNote => {
                let mut best: Option<HeldNote> = None;
                for note in self.held_notes.values() {
                    let replace = match best {
                        None => true,
                        Some(current) => note.order >= current.order,
                    };
                    if replace {
                        best = Some(*note);
                    }
                }
                best.map(|note| note.pitch)
            }
        }
    }

    fn apply_legato_velocity_slew(&mut self, velocity: f64) {
        self.active_velocity = velocity;
        self.target_peak_level = self.spec.velocity_mod.modulated_peak(velocity);
        self.target_sustain_level =
            (self.target_peak_level * self.spec.sustain_level).clamp(0.0, 1.0);
        if self.stage == EnvelopeStage::Sustain {
            let slew_samples = self
                .spec
                .ms_to_samples(self.spec.velocity_mod.legato_level_slew_ms);
            self.sustain_slew_start_level = self.current_level;
            self.sustain_slew_elapsed = 0;
            self.sustain_slew_total = slew_samples;
        }
    }

    fn begin_attack_from(&mut self, start_level: f64, velocity: f64) {
        let clamped_start = start_level.clamp(0.0, 1.0);
        self.active_velocity = velocity;
        self.target_peak_level = self.spec.velocity_mod.modulated_peak(velocity);
        self.target_sustain_level =
            (self.target_peak_level * self.spec.sustain_level).clamp(0.0, 1.0);
        self.sustain_slew_total = 0;
        self.sustain_slew_elapsed = 0;

        let modulated_ms = self
            .spec
            .velocity_mod
            .modulated_attack_ms(self.spec.attack_ms, velocity);
        let scaled_ms = match self.spec.attack_time_scaling {
            AttackTimeScaling::FullDuration => modulated_ms,
            AttackTimeScaling::ProportionalRemaining => {
                if self.target_peak_level <= TENSION_LINEAR_EPSILON {
                    0.0
                } else {
                    let remaining_ratio = ((self.target_peak_level - clamped_start).abs()
                        / self.target_peak_level)
                        .clamp(0.0, 1.0);
                    modulated_ms * remaining_ratio
                }
            }
        };

        let attack_samples = self.spec.ms_to_samples(scaled_ms);
        self.stage_start_level = clamped_start;
        self.stage_elapsed_samples = 0;
        self.stage_total_samples = attack_samples;
        if attack_samples == 0 {
            self.current_level = self.target_peak_level;
            self.begin_decay();
        } else {
            self.stage = EnvelopeStage::Attack;
        }
    }

    fn begin_decay(&mut self) {
        let decay_samples = self.spec.ms_to_samples(self.spec.decay_ms);
        self.stage_start_level = self.current_level;
        self.stage_elapsed_samples = 0;
        self.stage_total_samples = decay_samples;
        if decay_samples == 0 {
            self.current_level = self.target_sustain_level;
            self.stage = EnvelopeStage::Sustain;
        } else {
            self.stage = EnvelopeStage::Decay;
        }
    }

    fn begin_release(&mut self) {
        let modulated_release_ms = self
            .spec
            .velocity_mod
            .modulated_release_ms(self.spec.release_ms, self.active_velocity);
        let release_samples = self.spec.ms_to_samples(modulated_release_ms);
        self.stage_start_level = self.current_level;
        self.stage_elapsed_samples = 0;
        self.stage_total_samples = release_samples;
        if release_samples == 0
            || self.current_level <= self.spec.steal_protection.release_truncation_floor
        {
            self.current_level = 0.0;
            self.stage = EnvelopeStage::Idle;
            self.audit.truncation_snaps = self.audit.truncation_snaps.saturating_add(1);
        } else {
            self.stage = EnvelopeStage::Release;
        }
    }

    fn begin_fast_fade_out(&mut self, duration_ms: f64) {
        let fade_samples = self.spec.ms_to_samples(duration_ms).max(1);
        self.stage_start_level = self.current_level;
        self.stage_elapsed_samples = 0;
        self.stage_total_samples = fade_samples;
        self.stage = EnvelopeStage::FastFadeOut;
    }

    fn step_attack(&mut self) -> f64 {
        self.stage_elapsed_samples = self.stage_elapsed_samples.saturating_add(1);
        let total = self.stage_total_samples.max(1);
        let progress = (self.stage_elapsed_samples as f64 / total as f64).clamp(0.0, 1.0);
        let shaped = self.spec.curves.attack.evaluate(progress);
        let level =
            self.stage_start_level + (self.target_peak_level - self.stage_start_level) * shaped;
        if self.stage_elapsed_samples >= total {
            self.current_level = self.target_peak_level;
            self.begin_decay();
            return self.target_peak_level;
        }
        level
    }

    fn step_decay(&mut self) -> f64 {
        self.stage_elapsed_samples = self.stage_elapsed_samples.saturating_add(1);
        let total = self.stage_total_samples.max(1);
        let progress = (self.stage_elapsed_samples as f64 / total as f64).clamp(0.0, 1.0);
        let shaped = self.spec.curves.decay.evaluate(progress);
        let level =
            self.stage_start_level + (self.target_sustain_level - self.stage_start_level) * shaped;
        if self.stage_elapsed_samples >= total {
            self.stage = EnvelopeStage::Sustain;
            return self.target_sustain_level;
        }
        level
    }

    fn step_sustain(&mut self) -> f64 {
        if self.sustain_slew_total == 0 || self.sustain_slew_elapsed >= self.sustain_slew_total {
            return self.target_sustain_level;
        }
        self.sustain_slew_elapsed = self.sustain_slew_elapsed.saturating_add(1);
        let progress =
            (self.sustain_slew_elapsed as f64 / self.sustain_slew_total as f64).clamp(0.0, 1.0);
        self.sustain_slew_start_level
            + (self.target_sustain_level - self.sustain_slew_start_level) * progress
    }

    fn step_release(&mut self) -> f64 {
        self.stage_elapsed_samples = self.stage_elapsed_samples.saturating_add(1);
        let total = self.stage_total_samples.max(1);
        let progress = (self.stage_elapsed_samples as f64 / total as f64).clamp(0.0, 1.0);
        let shaped = self.spec.curves.release.evaluate(progress);
        let level = self.stage_start_level * (1.0 - shaped);
        if self.stage_elapsed_samples >= total
            || level <= self.spec.steal_protection.release_truncation_floor
        {
            self.stage = EnvelopeStage::Idle;
            self.last_sounding_pitch = None;
            self.audit.truncation_snaps = self.audit.truncation_snaps.saturating_add(1);
            return 0.0;
        }
        level
    }

    fn step_fast_fade_out(&mut self) -> f64 {
        self.stage_elapsed_samples = self.stage_elapsed_samples.saturating_add(1);
        let total = self.stage_total_samples.max(1);
        let progress = (self.stage_elapsed_samples as f64 / total as f64).clamp(0.0, 1.0);
        let level = self.stage_start_level * (1.0 - progress);
        if self.stage_elapsed_samples >= total
            || level <= self.spec.steal_protection.release_truncation_floor
        {
            self.audit.truncation_snaps = self.audit.truncation_snaps.saturating_add(1);
            if let Some(pending) = self.pending_note.take() {
                self.current_level = 0.0;
                self.begin_attack_from(0.0, pending.velocity);
            } else {
                self.stage = EnvelopeStage::Idle;
                self.last_sounding_pitch = None;
            }
            return 0.0;
        }
        level
    }

    fn record_sample_continuity(&mut self, level: f64) {
        self.audit.rendered_samples = self.audit.rendered_samples.saturating_add(1);
        let delta = (level - self.previous_sample_level).abs();
        if delta > self.audit.max_step_delta {
            self.audit.max_step_delta = delta;
        }
        let allow_instant_attack =
            self.spec.attack_ms == 0.0 && self.stage != EnvelopeStage::Release;
        if delta > self.spec.steal_protection.click_step_threshold && !allow_instant_attack {
            self.audit.click_violations = self.audit.click_violations.saturating_add(1);
            self.audit.diagnostics.push(format!(
                "第 {} 采样点在{}阶段出现超出阈值的步进跳变：{delta:.5}",
                self.audit.rendered_samples,
                self.stage.label_zh()
            ));
        }
        self.previous_sample_level = level;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolyAllocationKind {
    FreshIdleVoice,
    SamePitchRetrigger,
    StolenVoiceWithFadeOut,
    StolenVoiceNearZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyTriggerReport {
    pub voice_id: u32,
    pub allocation_kind: PolyAllocationKind,
    pub replaced_pitch: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyAuditSummary {
    pub max_voices: usize,
    pub active_voices: usize,
    pub releasing_voices: usize,
    pub idle_voices: usize,
    pub total_steals: u64,
    pub total_click_violations: u64,
    pub max_voice_step_delta: f64,
    pub per_voice: BTreeMap<u32, ContinuityAuditReport>,
}

#[derive(Debug, Clone)]
pub struct PolyphonicAdsrPool {
    spec: AdsrSpec,
    max_voices: usize,
    voices: BTreeMap<u32, AdsrEnvelopeVoice>,
    allocation_order: BTreeMap<u32, u64>,
    sequence: u64,
    total_steals: u64,
}

impl PolyphonicAdsrPool {
    pub fn new(spec: AdsrSpec, max_voices: usize) -> Result<Self, AdsrSpecError> {
        spec.validate()?;
        if max_voices == 0 {
            return Err(AdsrSpecError::InvalidVoiceCapacity { max_voices });
        }
        let mut voices = BTreeMap::new();
        let mut allocation_order = BTreeMap::new();
        for idx in 0..max_voices {
            let voice_id = idx as u32;
            voices.insert(voice_id, AdsrEnvelopeVoice::new(spec)?);
            allocation_order.insert(voice_id, 0);
        }
        Ok(Self {
            spec,
            max_voices,
            voices,
            allocation_order,
            sequence: 0,
            total_steals: 0,
        })
    }

    pub fn spec(&self) -> AdsrSpec {
        self.spec
    }

    pub fn max_voices(&self) -> usize {
        self.max_voices
    }

    pub fn voice(&self, voice_id: u32) -> Result<&AdsrEnvelopeVoice, AdsrSpecError> {
        self.voices
            .get(&voice_id)
            .ok_or(AdsrSpecError::UnknownVoiceId { voice_id })
    }

    pub fn note_on(
        &mut self,
        pitch: u8,
        velocity: f64,
    ) -> Result<PolyTriggerReport, AdsrSpecError> {
        if !velocity.is_finite() || velocity < 0.0 || velocity > 1.0 {
            return Err(AdsrSpecError::InvalidVelocityValue { velocity });
        }

        if let Some(existing_id) = self.find_voice_by_pitch(pitch) {
            self.sequence = self.sequence.saturating_add(1);
            self.allocation_order.insert(existing_id, self.sequence);
            if let Some(voice) = self.voices.get_mut(&existing_id) {
                voice.note_on(pitch, velocity)?;
            }
            return Ok(PolyTriggerReport {
                voice_id: existing_id,
                allocation_kind: PolyAllocationKind::SamePitchRetrigger,
                replaced_pitch: Some(pitch),
            });
        }

        if let Some(idle_id) = self.find_idle_voice() {
            self.sequence = self.sequence.saturating_add(1);
            self.allocation_order.insert(idle_id, self.sequence);
            if let Some(voice) = self.voices.get_mut(&idle_id) {
                voice.note_on(pitch, velocity)?;
            }
            return Ok(PolyTriggerReport {
                voice_id: idle_id,
                allocation_kind: PolyAllocationKind::FreshIdleVoice,
                replaced_pitch: None,
            });
        }

        let victim_id = self.select_steal_victim();
        let replaced_pitch = self
            .voices
            .get(&victim_id)
            .and_then(AdsrEnvelopeVoice::sounding_pitch);
        self.sequence = self.sequence.saturating_add(1);
        self.allocation_order.insert(victim_id, self.sequence);
        self.total_steals = self.total_steals.saturating_add(1);

        let steal_outcome = match self.voices.get_mut(&victim_id) {
            Some(voice) => voice.force_steal_for_note(pitch, velocity)?,
            None => {
                return Err(AdsrSpecError::UnknownVoiceId {
                    voice_id: victim_id,
                });
            }
        };
        let allocation_kind = match steal_outcome {
            StealFadeOutcome::StartedFastFadeOut => PolyAllocationKind::StolenVoiceWithFadeOut,
            StealFadeOutcome::ImmediateAttackFromNearZero => {
                PolyAllocationKind::StolenVoiceNearZero
            }
        };
        Ok(PolyTriggerReport {
            voice_id: victim_id,
            allocation_kind,
            replaced_pitch,
        })
    }

    pub fn note_off(&mut self, pitch: u8) -> Vec<u32> {
        let mut affected = Vec::new();
        for (voice_id, voice) in &mut self.voices {
            if voice.note_off(pitch) != ReleaseOutcome::IgnoredPitchNotHeld {
                affected.push(*voice_id);
            }
        }
        affected
    }

    pub fn render_per_voice_block(&mut self, frame_count: usize) -> BTreeMap<u32, Vec<f64>> {
        let mut result = BTreeMap::new();
        for (voice_id, voice) in &mut self.voices {
            result.insert(*voice_id, voice.render_block(frame_count));
        }
        result
    }

    pub fn render_mix_block(&mut self, frame_count: usize) -> Vec<f64> {
        let mut mix = vec![0.0; frame_count];
        for voice in self.voices.values_mut() {
            for slot in &mut mix {
                *slot += voice.next_sample();
            }
        }
        mix
    }

    pub fn audit_summary(&self) -> PolyAuditSummary {
        let mut active_voices = 0;
        let mut releasing_voices = 0;
        let mut idle_voices = 0;
        let mut total_click_violations = 0u64;
        let mut max_voice_step_delta = 0.0f64;
        let mut per_voice = BTreeMap::new();

        for (voice_id, voice) in &self.voices {
            let stage = voice.stage();
            if stage.is_active_sounding() {
                active_voices += 1;
            } else if stage.is_releasing() {
                releasing_voices += 1;
            } else {
                idle_voices += 1;
            }
            let report = voice.audit_report().clone();
            total_click_violations = total_click_violations.saturating_add(report.click_violations);
            if report.max_step_delta > max_voice_step_delta {
                max_voice_step_delta = report.max_step_delta;
            }
            per_voice.insert(*voice_id, report);
        }

        PolyAuditSummary {
            max_voices: self.max_voices,
            active_voices,
            releasing_voices,
            idle_voices,
            total_steals: self.total_steals,
            total_click_violations,
            max_voice_step_delta,
            per_voice,
        }
    }

    fn find_voice_by_pitch(&self, pitch: u8) -> Option<u32> {
        for (voice_id, voice) in &self.voices {
            if voice.active_pitch() == Some(pitch) && !voice.is_idle() {
                return Some(*voice_id);
            }
        }
        None
    }

    fn find_idle_voice(&self) -> Option<u32> {
        for (voice_id, voice) in &self.voices {
            if voice.is_idle() {
                return Some(*voice_id);
            }
        }
        None
    }

    fn select_steal_victim(&self) -> u32 {
        match self.spec.steal_protection.strategy {
            VoiceStealStrategy::OldestReleasingFirst => {
                let mut best_releasing: Option<(u64, u32)> = None;
                let mut best_any: Option<(u64, u32)> = None;
                for (voice_id, voice) in &self.voices {
                    let order = match self.allocation_order.get(voice_id) {
                        Some(v) => *v,
                        None => 0,
                    };
                    let candidate = (order, *voice_id);
                    if voice.stage().is_releasing() {
                        if best_releasing.is_none_or(|cur| candidate < cur) {
                            best_releasing = Some(candidate);
                        }
                    }
                    if best_any.is_none_or(|cur| candidate < cur) {
                        best_any = Some(candidate);
                    }
                }
                match best_releasing.or(best_any) {
                    Some((_, id)) => id,
                    None => 0,
                }
            }
            VoiceStealStrategy::QuietestVoiceFirst => {
                let mut best: Option<(f64, u64, u32)> = None;
                for (voice_id, voice) in &self.voices {
                    let order = match self.allocation_order.get(voice_id) {
                        Some(v) => *v,
                        None => 0,
                    };
                    let level = voice.current_level();
                    let replace = match best {
                        None => true,
                        Some((best_level, best_order, best_id)) => {
                            level < best_level
                                || ((level - best_level).abs() <= 1e-12
                                    && (order, *voice_id) < (best_order, best_id))
                        }
                    };
                    if replace {
                        best = Some((level, order, *voice_id));
                    }
                }
                match best {
                    Some((_, _, id)) => id,
                    None => 0,
                }
            }
            VoiceStealStrategy::OldestActiveFirst => {
                let mut best: Option<(u64, u32)> = None;
                for voice_id in self.voices.keys() {
                    let order = match self.allocation_order.get(voice_id) {
                        Some(v) => *v,
                        None => 0,
                    };
                    let candidate = (order, *voice_id);
                    if best.is_none_or(|cur| candidate < cur) {
                        best = Some(candidate);
                    }
                }
                match best {
                    Some((_, id)) => id,
                    None => 0,
                }
            }
        }
    }
}
