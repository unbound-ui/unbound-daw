use super::error::ModFxModelError;
use super::sanitize_finite_clamp;
use super::tap::SyncNoteDivision;

pub const MOD_RATE_HZ_MIN: f32 = 0.02;
pub const MOD_RATE_HZ_MAX: f32 = 20.0;
pub const MOD_FEEDBACK_MIN: f32 = -0.92;
pub const MOD_FEEDBACK_MAX: f32 = 0.92;
pub const MOD_STEREO_PHASE_DEG_MIN: f32 = 0.0;
pub const MOD_STEREO_PHASE_DEG_MAX: f32 = 180.0;
pub const MOD_UNIT_MIN: f32 = 0.0;
pub const MOD_UNIT_MAX: f32 = 1.0;
pub const MOD_CHORUS_VOICES_MIN: u8 = 1;
pub const MOD_CHORUS_VOICES_MAX: u8 = 4;
pub const ALLOWED_PHASER_STAGES: [u8; 5] = [4, 6, 8, 10, 12];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModInsertionPoint {
    PreDelay,
    InFeedback,
    PostDelay,
}

impl ModInsertionPoint {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::PreDelay => 0,
            Self::InFeedback => 1,
            Self::PostDelay => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ModEffectKind {
    Bypass,
    PhaserAllpass,
    BbdChorusDimension,
    StereoFlanger,
}

impl ModEffectKind {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::PhaserAllpass => 1,
            Self::BbdChorusDimension => 2,
            Self::StereoFlanger => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SineExp,
    RandomDrift,
}

impl LfoWaveform {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Sine => 0,
            Self::Triangle => 1,
            Self::SineExp => 2,
            Self::RandomDrift => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModStageSpec {
    pub enabled: bool,
    pub kind: ModEffectKind,
    pub insertion: ModInsertionPoint,
    pub lfo_waveform: LfoWaveform,
    pub tempo_sync: bool,
    pub rate_hz: f32,
    pub sync_division: SyncNoteDivision,
    pub depth: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub phaser_stages: u8,
    pub chorus_voices: u8,
    pub dimension_cross_mix: f32,
    pub thru_zero_flange: bool,
    pub mix: f32,
}

impl Default for ModStageSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            kind: ModEffectKind::Bypass,
            insertion: ModInsertionPoint::PostDelay,
            lfo_waveform: LfoWaveform::Sine,
            tempo_sync: false,
            rate_hz: 0.5,
            sync_division: SyncNoteDivision::Quarter,
            depth: 0.5,
            feedback: 0.0,
            stereo_phase_deg: 90.0,
            phaser_stages: 4,
            chorus_voices: 4,
            dimension_cross_mix: 0.35,
            thru_zero_flange: false,
            mix: 0.5,
        }
    }
}

impl ModStageSpec {
    pub fn snap_phaser_stages(stages: u8) -> u8 {
        let mut best = ALLOWED_PHASER_STAGES[0];
        let mut best_dist = stages.abs_diff(best);
        for &candidate in &ALLOWED_PHASER_STAGES[1..] {
            let dist = stages.abs_diff(candidate);
            if dist < best_dist {
                best = candidate;
                best_dist = dist;
            }
        }
        best
    }

    pub fn is_valid_phaser_stages(stages: u8) -> bool {
        ALLOWED_PHASER_STAGES.contains(&stages)
    }

    pub fn sanitize(&mut self) {
        self.rate_hz = sanitize_finite_clamp(self.rate_hz, MOD_RATE_HZ_MIN, MOD_RATE_HZ_MAX, 0.5);
        self.depth = sanitize_finite_clamp(self.depth, MOD_UNIT_MIN, MOD_UNIT_MAX, 0.5);
        self.feedback =
            sanitize_finite_clamp(self.feedback, MOD_FEEDBACK_MIN, MOD_FEEDBACK_MAX, 0.0);
        self.stereo_phase_deg = sanitize_finite_clamp(
            self.stereo_phase_deg,
            MOD_STEREO_PHASE_DEG_MIN,
            MOD_STEREO_PHASE_DEG_MAX,
            90.0,
        );
        self.phaser_stages = Self::snap_phaser_stages(self.phaser_stages);
        self.chorus_voices = self
            .chorus_voices
            .clamp(MOD_CHORUS_VOICES_MIN, MOD_CHORUS_VOICES_MAX);
        self.dimension_cross_mix =
            sanitize_finite_clamp(self.dimension_cross_mix, MOD_UNIT_MIN, MOD_UNIT_MAX, 0.35);
        self.mix = sanitize_finite_clamp(self.mix, MOD_UNIT_MIN, MOD_UNIT_MAX, 0.5);
    }

    pub fn validate(&self, stage: usize) -> Result<(), ModFxModelError> {
        if !Self::is_valid_phaser_stages(self.phaser_stages) {
            return Err(ModFxModelError::InvalidPhaserStages {
                stage,
                found: self.phaser_stages,
            });
        }
        if self.chorus_voices < MOD_CHORUS_VOICES_MIN || self.chorus_voices > MOD_CHORUS_VOICES_MAX
        {
            return Err(ModFxModelError::InvalidModStageParam {
                stage,
                field: "chorus_voices",
            });
        }
        check_mod_range(
            stage,
            "rate_hz",
            self.rate_hz,
            MOD_RATE_HZ_MIN,
            MOD_RATE_HZ_MAX,
        )?;
        check_mod_range(stage, "depth", self.depth, MOD_UNIT_MIN, MOD_UNIT_MAX)?;
        check_mod_range(
            stage,
            "feedback",
            self.feedback,
            MOD_FEEDBACK_MIN,
            MOD_FEEDBACK_MAX,
        )?;
        check_mod_range(
            stage,
            "stereo_phase_deg",
            self.stereo_phase_deg,
            MOD_STEREO_PHASE_DEG_MIN,
            MOD_STEREO_PHASE_DEG_MAX,
        )?;
        check_mod_range(
            stage,
            "dimension_cross_mix",
            self.dimension_cross_mix,
            MOD_UNIT_MIN,
            MOD_UNIT_MAX,
        )?;
        check_mod_range(stage, "mix", self.mix, MOD_UNIT_MIN, MOD_UNIT_MAX)?;
        Ok(())
    }
}

fn check_mod_range(
    stage: usize,
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidModStageParam { stage, field });
    }
    Ok(())
}
