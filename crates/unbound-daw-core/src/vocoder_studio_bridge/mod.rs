use crate::channel_vocoder_model::{
    AbSlot, BandCountPreset, BandScaleDistribution, CarrierSourceKind, UnvoicedSibilanceMode,
    VOCODER_EXTRA_FIELD_KEY, VOCODER_MAX_BANDS, VocoderBandStripConfig, VocoderEngineMode,
    VocoderEngineState, VocoderModelError, VocoderStudioState,
};
use crate::model::Project;
use crate::vocoder_filterbank_planner::{
    COMMERCIAL_VOCODER_PRESETS, CommercialVocoderPreset, FilterBankPlan, LpcStabilityReport,
    PlannerBandScale, PlannerCarrierKind, PlannerEngineMode, compute_band_layout,
    find_vocoder_preset_by_id, predict_formant_band_mapping, solve_levinson_durbin_lpc,
};

pub const DEFAULT_VOCODER_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_VOCODER_HISTORY_CAPACITY: usize = 64;

#[must_use]
pub const fn model_scale_to_planner(scale: BandScaleDistribution) -> PlannerBandScale {
    match scale {
        BandScaleDistribution::AnalogLog => PlannerBandScale::AnalogLog,
        BandScaleDistribution::BarkPerceptual => PlannerBandScale::BarkPerceptual,
        BandScaleDistribution::ErbModern => PlannerBandScale::ErbModern,
    }
}

#[must_use]
pub const fn planner_scale_to_model(scale: PlannerBandScale) -> BandScaleDistribution {
    match scale {
        PlannerBandScale::AnalogLog => BandScaleDistribution::AnalogLog,
        PlannerBandScale::BarkPerceptual => BandScaleDistribution::BarkPerceptual,
        PlannerBandScale::ErbModern => BandScaleDistribution::ErbModern,
    }
}

#[must_use]
pub const fn model_mode_to_planner(mode: VocoderEngineMode) -> PlannerEngineMode {
    match mode {
        VocoderEngineMode::AnalogFilterBank => PlannerEngineMode::AnalogFilterBank,
        VocoderEngineMode::ModernErbBank => PlannerEngineMode::ModernErbBank,
        VocoderEngineMode::LpcTalkbox => PlannerEngineMode::LpcTalkbox,
        VocoderEngineMode::SpectralCrossSynth => PlannerEngineMode::SpectralCrossSynth,
    }
}

#[must_use]
pub const fn planner_mode_to_model(mode: PlannerEngineMode) -> VocoderEngineMode {
    match mode {
        PlannerEngineMode::AnalogFilterBank => VocoderEngineMode::AnalogFilterBank,
        PlannerEngineMode::ModernErbBank => VocoderEngineMode::ModernErbBank,
        PlannerEngineMode::LpcTalkbox => VocoderEngineMode::LpcTalkbox,
        PlannerEngineMode::SpectralCrossSynth => VocoderEngineMode::SpectralCrossSynth,
    }
}

#[must_use]
pub const fn model_carrier_to_planner(carrier: CarrierSourceKind) -> PlannerCarrierKind {
    match carrier {
        CarrierSourceKind::PolySaw => PlannerCarrierKind::PolySaw,
        CarrierSourceKind::PolyPulsePwm => PlannerCarrierKind::PolyPulsePwm,
        CarrierSourceKind::SuperSaw => PlannerCarrierKind::SuperSaw,
        CarrierSourceKind::ChoirNoise => PlannerCarrierKind::ChoirNoise,
        CarrierSourceKind::ExternalSidechain => PlannerCarrierKind::ExternalSidechain,
    }
}

#[must_use]
pub const fn planner_carrier_to_model(carrier: PlannerCarrierKind) -> CarrierSourceKind {
    match carrier {
        PlannerCarrierKind::PolySaw => CarrierSourceKind::PolySaw,
        PlannerCarrierKind::PolyPulsePwm => CarrierSourceKind::PolyPulsePwm,
        PlannerCarrierKind::SuperSaw => CarrierSourceKind::SuperSaw,
        PlannerCarrierKind::ChoirNoise => CarrierSourceKind::ChoirNoise,
        PlannerCarrierKind::ExternalSidechain => CarrierSourceKind::ExternalSidechain,
    }
}

#[must_use]
pub const fn band_count_from_u8(count: u8) -> BandCountPreset {
    match count {
        0..=11 => BandCountPreset::Bands8,
        12..=19 => BandCountPreset::Bands16,
        20..=27 => BandCountPreset::Bands24,
        _ => BandCountPreset::Bands32,
    }
}

#[must_use]
pub const fn sibilance_mode_from_index(index: u8) -> UnvoicedSibilanceMode {
    match index {
        0 => UnvoicedSibilanceMode::Off,
        1 => UnvoicedSibilanceMode::NoiseInjection,
        _ => UnvoicedSibilanceMode::HighPassDryBypass,
    }
}

#[must_use]
pub fn commercial_preset_name_zh(preset_id: u16) -> &'static str {
    find_vocoder_preset_by_id(preset_id)
        .or_else(|| COMMERCIAL_VOCODER_PRESETS.first())
        .map_or("经典声码器", |p| p.name_zh)
}

pub fn apply_commercial_preset_to_engine(
    engine: &mut VocoderEngineState,
    preset_id: u16,
) -> Option<&'static CommercialVocoderPreset> {
    let preset = find_vocoder_preset_by_id(preset_id)?;
    engine.mode = planner_mode_to_model(preset.mode);
    engine.band_count = band_count_from_u8(preset.band_count);
    engine.scale_distribution = planner_scale_to_model(preset.scale);
    engine.carrier.source = planner_carrier_to_model(preset.carrier);
    engine.min_hz = preset.min_hz;
    engine.max_hz = preset.max_hz;
    engine.env_attack_ms = preset.env_attack_ms;
    engine.env_release_ms = preset.env_release_ms;
    engine.formant_shift_semitones = preset.formant_shift_semitones;
    engine.bandwidth_scale = preset.bandwidth_scale;
    engine.lpc_order = preset.lpc_order;
    engine.sibilance_mode = sibilance_mode_from_index(preset.sibilance_mode_index);
    engine.sibilance_sensitivity = preset.sibilance_sensitivity;
    engine.dry_wet_mix = preset.dry_wet_mix;
    engine.active_preset_id = preset.id;
    Some(preset)
}

pub fn apply_commercial_preset_to_studio(
    studio: &mut VocoderStudioState,
    preset_id: u16,
) -> Option<&'static CommercialVocoderPreset> {
    let preset = apply_commercial_preset_to_engine(studio.active_engine_mut(), preset_id)?;
    studio.sanitize();
    Some(preset)
}

#[must_use]
pub fn plan_studio_filterbank(studio: &VocoderStudioState, sample_rate_hz: f64) -> FilterBankPlan {
    let eng = studio.active_engine();
    let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz
    } else {
        DEFAULT_VOCODER_SAMPLE_RATE_HZ
    };
    compute_band_layout(
        eng.band_count.as_usize(),
        model_scale_to_planner(eng.scale_distribution),
        f64::from(eng.min_hz),
        f64::from(eng.max_hz),
        sr,
        f64::from(eng.bandwidth_scale),
    )
}

#[must_use]
pub fn predict_studio_formant_curve(
    studio: &VocoderStudioState,
    sample_rate_hz: f64,
) -> [f32; VOCODER_MAX_BANDS] {
    let plan = plan_studio_filterbank(studio, sample_rate_hz);
    predict_formant_band_mapping(
        &plan,
        f64::from(studio.active_engine().formant_shift_semitones),
    )
}

#[must_use]
pub fn verify_studio_lpc_autocorr(
    studio: &VocoderStudioState,
    autocorr: &[f64],
    sample_rate_hz: f64,
) -> LpcStabilityReport {
    let order = usize::from(studio.active_engine().lpc_order);
    let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz
    } else {
        DEFAULT_VOCODER_SAMPLE_RATE_HZ
    };
    solve_levinson_durbin_lpc(autocorr, order, sr)
}

pub fn canonical_vocoder_fingerprint(
    studio: &VocoderStudioState,
) -> Result<u64, VocoderModelError> {
    Ok(studio.to_envelope()?.fnv1a_checksum)
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocoderStudioEdit {
    SetMode(VocoderEngineMode),
    SetBandCount(BandCountPreset),
    SetScaleDistribution(BandScaleDistribution),
    SetCarrierSource(CarrierSourceKind),
    SetCarrierOctave(i8),
    SetChordHold(bool),
    SetSibilanceMode(UnvoicedSibilanceMode),
    SetSibilanceSensitivity(f32),
    SetEnvAttackMs(f32),
    SetEnvReleaseMs(f32),
    SetFormantShiftSemitones(f32),
    SetBandwidthScale(f32),
    SetFreeze(bool),
    SetDryWetMix(f32),
    SetOutputTrimDb(f32),
    SelectBand(u8),
    SetBandGainDb { band_index: u8, gain_db: f32 },
    ToggleBandMute(u8),
    ToggleBandSolo(u8),
    ResetBandMatrix,
    SwitchAbSlot(AbSlot),
    CopyActiveToInactive,
    SwapSlots,
    ApplyPreset(u16),
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocoderStudioHistory {
    undo_stack: Vec<VocoderStudioState>,
    redo_stack: Vec<VocoderStudioState>,
    max_depth: usize,
}

impl Default for VocoderStudioHistory {
    fn default() -> Self {
        Self::new(DEFAULT_VOCODER_HISTORY_CAPACITY)
    }
}

impl VocoderStudioHistory {
    #[must_use]
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply_edit(
        &mut self,
        studio: &mut VocoderStudioState,
        edit: VocoderStudioEdit,
    ) -> Result<bool, VocoderModelError> {
        let mut before = studio.clone();
        before.sanitize();
        let before_fp = canonical_vocoder_fingerprint(&before)?;
        let mut next = before.clone();

        match edit {
            VocoderStudioEdit::SetMode(mode) => {
                next.active_engine_mut().mode = mode;
            }
            VocoderStudioEdit::SetBandCount(count) => {
                next.active_engine_mut().band_count = count;
            }
            VocoderStudioEdit::SetScaleDistribution(scale) => {
                next.active_engine_mut().scale_distribution = scale;
            }
            VocoderStudioEdit::SetCarrierSource(source) => {
                next.active_engine_mut().carrier.source = source;
            }
            VocoderStudioEdit::SetCarrierOctave(octave) => {
                next.active_engine_mut().carrier.octave_shift = octave;
            }
            VocoderStudioEdit::SetChordHold(enabled) => {
                next.active_engine_mut().carrier.chord_hold = enabled;
            }
            VocoderStudioEdit::SetSibilanceMode(mode) => {
                next.active_engine_mut().sibilance_mode = mode;
            }
            VocoderStudioEdit::SetSibilanceSensitivity(value) => {
                next.active_engine_mut().sibilance_sensitivity = value;
            }
            VocoderStudioEdit::SetEnvAttackMs(value) => {
                next.active_engine_mut().env_attack_ms = value;
            }
            VocoderStudioEdit::SetEnvReleaseMs(value) => {
                next.active_engine_mut().env_release_ms = value;
            }
            VocoderStudioEdit::SetFormantShiftSemitones(value) => {
                next.active_engine_mut().formant_shift_semitones = value;
            }
            VocoderStudioEdit::SetBandwidthScale(value) => {
                next.active_engine_mut().bandwidth_scale = value;
            }
            VocoderStudioEdit::SetFreeze(enabled) => {
                next.active_engine_mut().freeze_enabled = enabled;
            }
            VocoderStudioEdit::SetDryWetMix(value) => {
                next.active_engine_mut().dry_wet_mix = value;
            }
            VocoderStudioEdit::SetOutputTrimDb(value) => {
                next.active_engine_mut().output_trim_db = value;
            }
            VocoderStudioEdit::SelectBand(idx) => {
                next.selected_band = idx;
            }
            VocoderStudioEdit::SetBandGainDb {
                band_index,
                gain_db,
            } => {
                let idx = usize::from(band_index).min(VOCODER_MAX_BANDS - 1);
                next.selected_band = idx as u8;
                next.active_engine_mut().bands[idx].gain_db = gain_db;
            }
            VocoderStudioEdit::ToggleBandMute(band_index) => {
                let idx = usize::from(band_index).min(VOCODER_MAX_BANDS - 1);
                let strip = &mut next.active_engine_mut().bands[idx];
                strip.mute = !strip.mute;
                if strip.mute {
                    strip.solo = false;
                }
            }
            VocoderStudioEdit::ToggleBandSolo(band_index) => {
                let idx = usize::from(band_index).min(VOCODER_MAX_BANDS - 1);
                let strip = &mut next.active_engine_mut().bands[idx];
                strip.solo = !strip.solo;
                if strip.solo {
                    strip.mute = false;
                }
            }
            VocoderStudioEdit::ResetBandMatrix => {
                let eng = next.active_engine_mut();
                eng.bands = [VocoderBandStripConfig::default(); VOCODER_MAX_BANDS];
                eng.freeze_enabled = false;
                eng.formant_shift_semitones = 0.0;
                eng.bandwidth_scale = 1.0;
            }
            VocoderStudioEdit::SwitchAbSlot(slot) => {
                next.switch_slot(slot);
            }
            VocoderStudioEdit::CopyActiveToInactive => {
                next.copy_active_to_inactive();
            }
            VocoderStudioEdit::SwapSlots => {
                next.swap_slots();
            }
            VocoderStudioEdit::ApplyPreset(preset_id) => {
                let _ = apply_commercial_preset_to_studio(&mut next, preset_id);
            }
        }

        next.sanitize();
        next.validate()?;
        let after_fp = canonical_vocoder_fingerprint(&next)?;
        if after_fp == before_fp {
            return Ok(false);
        }

        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(before);
        self.redo_stack.clear();
        *studio = next;
        Ok(true)
    }

    pub fn undo(&mut self, studio: &mut VocoderStudioState) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(studio, previous);
        if self.redo_stack.len() >= self.max_depth {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(current);
        true
    }

    pub fn redo(&mut self, studio: &mut VocoderStudioState) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(studio, next);
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current);
        true
    }
}

pub fn save_and_verify_vocoder_studio_project(
    project: &mut Project,
    studio: &VocoderStudioState,
) -> Result<u64, VocoderModelError> {
    studio.validate()?;
    let expected = canonical_vocoder_fingerprint(studio)?;
    studio.save_to_project(project)?;
    let reloaded = VocoderStudioState::load_from_project(project)?.ok_or_else(|| {
        VocoderModelError::InvalidJson("saved channel_vocoder_talkbox_v1 missing".to_owned())
    })?;
    let actual = canonical_vocoder_fingerprint(&reloaded)?;
    if expected != actual {
        return Err(VocoderModelError::ChecksumMismatch { expected, actual });
    }
    Ok(actual)
}

pub fn load_or_default_vocoder_studio_project(
    project: &Project,
) -> Result<VocoderStudioState, VocoderModelError> {
    Ok(VocoderStudioState::load_from_project(project)?.unwrap_or_default())
}

#[must_use]
pub fn load_vocoder_studio_with_corruption_fallback(
    project: &Project,
) -> (VocoderStudioState, bool) {
    match VocoderStudioState::load_from_project(project) {
        Ok(Some(state)) => (state, false),
        Ok(None) => (VocoderStudioState::default(), false),
        Err(_) => (VocoderStudioState::default(), true),
    }
}

#[must_use]
pub fn project_has_vocoder_studio_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(VOCODER_EXTRA_FIELD_KEY)
}
