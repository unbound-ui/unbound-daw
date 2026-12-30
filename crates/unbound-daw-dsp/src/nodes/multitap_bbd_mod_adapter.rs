use unbound_daw_core::multitap_delay_mod_model::{
    AnalogColorMode as CoreAnalogColorMode, DelayInterpolationMode as CoreDelayInterpolationMode,
    FeedbackTopology as CoreFeedbackTopology, LfoWaveform as CoreLfoWaveform,
    ModEffectKind as CoreModEffectKind, ModFxStudioPatch as CoreModFxStudioPatch,
    ModInsertionPoint as CoreModInsertionPoint,
};
use unbound_daw_core::multitap_rhythm_mod_planner::CompiledModFxPlan as CoreCompiledModFxPlan;

use crate::multitap_bbd_mod_dsp::{
    AnalogColorMode, AnalogColorSnapshot, DelayInterpolationMode, DuckingSnapshot,
    FeedbackMatrixSnapshot, FeedbackTopology, LfoWaveform, MODFX_DSP_MAX_TAPS,
    MODFX_DSP_MOD_STAGES, ModEffectKind, ModFxCompiledRuntimePlan, ModFxDspError,
    ModFxDspPatchSnapshot, ModFxTelemetrySnapshot, ModInsertionPoint, ModStageSnapshot,
    MultiTapBbdModDspEngine, PlannedModLfoPhase, PlannedTapRuntime,
};
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::{BLOCK_FRAMES, RenderSeed};

const fn fnv1a_64_const(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        idx += 1;
    }
    hash
}

const HASH_COLOR_MODE: u64 = fnv1a_64_const(b"color_mode");
const HASH_DRIVE_DB: u64 = fnv1a_64_const(b"drive_db");
const HASH_BBD_STAGES: u64 = fnv1a_64_const(b"bbd_stages");
const HASH_TAPE_WOW: u64 = fnv1a_64_const(b"tape_wow_depth");
const HASH_TAPE_FLUTTER: u64 = fnv1a_64_const(b"tape_flutter_depth");
const HASH_TAPE_AGE: u64 = fnv1a_64_const(b"tape_age_damping");
const HASH_FEEDBACK_TOPOLOGY: u64 = fnv1a_64_const(b"feedback_topology");
const HASH_FEEDBACK_AMOUNT: u64 = fnv1a_64_const(b"feedback_amount");
const HASH_FEEDBACK_LOW_CUT: u64 = fnv1a_64_const(b"feedback_low_cut_hz");
const HASH_FEEDBACK_HIGH_CUT: u64 = fnv1a_64_const(b"feedback_high_cut_hz");
const HASH_FEEDBACK_RESONANCE: u64 = fnv1a_64_const(b"feedback_resonance_q");
const HASH_DIFFUSION_AMOUNT: u64 = fnv1a_64_const(b"diffusion_amount");
const HASH_DIFFUSION_SIZE: u64 = fnv1a_64_const(b"diffusion_size_ms");
const HASH_MOD1_ENABLED: u64 = fnv1a_64_const(b"mod1_enabled");
const HASH_MOD1_KIND: u64 = fnv1a_64_const(b"mod1_kind");
const HASH_MOD1_INSERTION: u64 = fnv1a_64_const(b"mod1_insertion");
const HASH_MOD1_DEPTH: u64 = fnv1a_64_const(b"mod1_depth");
const HASH_MOD1_FEEDBACK: u64 = fnv1a_64_const(b"mod1_feedback");
const HASH_MOD2_ENABLED: u64 = fnv1a_64_const(b"mod2_enabled");
const HASH_MOD2_KIND: u64 = fnv1a_64_const(b"mod2_kind");
const HASH_MOD2_INSERTION: u64 = fnv1a_64_const(b"mod2_insertion");
const HASH_MOD2_DEPTH: u64 = fnv1a_64_const(b"mod2_depth");
const HASH_MOD2_FEEDBACK: u64 = fnv1a_64_const(b"mod2_feedback");
const HASH_DUCKING_ENABLED: u64 = fnv1a_64_const(b"ducking_enabled");
const HASH_DUCKING_EXT_SC: u64 = fnv1a_64_const(b"ducking_external_sidechain");
const HASH_DUCKING_THRESHOLD: u64 = fnv1a_64_const(b"ducking_threshold_db");
const HASH_DUCKING_RATIO: u64 = fnv1a_64_const(b"ducking_ratio");
const HASH_DUCKING_MAX_DEPTH: u64 = fnv1a_64_const(b"ducking_max_depth_db");
const HASH_STEREO_WIDTH: u64 = fnv1a_64_const(b"stereo_width");
const HASH_DRY_WET_MIX: u64 = fnv1a_64_const(b"dry_wet_mix");
const HASH_MIX: u64 = fnv1a_64_const(b"mix");
const HASH_OUTPUT_TRIM_DB: u64 = fnv1a_64_const(b"output_trim_db");
const HASH_AUX_SEND_MODE: u64 = fnv1a_64_const(b"aux_send_mode");
const HASH_BYPASS: u64 = fnv1a_64_const(b"bypass");

#[must_use]
pub const fn map_core_interp(mode: CoreDelayInterpolationMode) -> DelayInterpolationMode {
    match mode {
        CoreDelayInterpolationMode::LagrangeCubic => DelayInterpolationMode::LagrangeCubic,
        CoreDelayInterpolationMode::ThiranAllpass => DelayInterpolationMode::ThiranAllpass,
    }
}

#[must_use]
pub const fn map_core_color_mode(mode: CoreAnalogColorMode) -> AnalogColorMode {
    match mode {
        CoreAnalogColorMode::CleanDigital => AnalogColorMode::CleanDigital,
        CoreAnalogColorMode::VintageBbd => AnalogColorMode::VintageBbd,
        CoreAnalogColorMode::AnalogTape => AnalogColorMode::AnalogTape,
        CoreAnalogColorMode::TubeDrive => AnalogColorMode::TubeDrive,
    }
}

#[must_use]
pub const fn map_core_topology(topology: CoreFeedbackTopology) -> FeedbackTopology {
    match topology {
        CoreFeedbackTopology::StereoDual => FeedbackTopology::StereoDual,
        CoreFeedbackTopology::PingPong => FeedbackTopology::PingPong,
        CoreFeedbackTopology::CrossMatrix => FeedbackTopology::CrossMatrix,
    }
}

#[must_use]
pub const fn map_core_insertion(insertion: CoreModInsertionPoint) -> ModInsertionPoint {
    match insertion {
        CoreModInsertionPoint::PreDelay => ModInsertionPoint::PreDelay,
        CoreModInsertionPoint::InFeedback => ModInsertionPoint::InFeedback,
        CoreModInsertionPoint::PostDelay => ModInsertionPoint::PostDelay,
    }
}

#[must_use]
pub const fn map_core_mod_kind(kind: CoreModEffectKind) -> ModEffectKind {
    match kind {
        CoreModEffectKind::Bypass => ModEffectKind::Bypass,
        CoreModEffectKind::PhaserAllpass => ModEffectKind::PhaserAllpass,
        CoreModEffectKind::BbdChorusDimension => ModEffectKind::BbdChorusDimension,
        CoreModEffectKind::StereoFlanger => ModEffectKind::StereoFlanger,
    }
}

#[must_use]
pub const fn map_core_lfo_waveform(waveform: CoreLfoWaveform) -> LfoWaveform {
    match waveform {
        CoreLfoWaveform::Sine => LfoWaveform::Sine,
        CoreLfoWaveform::Triangle => LfoWaveform::Triangle,
        CoreLfoWaveform::SineExp => LfoWaveform::SineExp,
        CoreLfoWaveform::RandomDrift => LfoWaveform::RandomDrift,
    }
}

#[must_use]
pub fn core_patch_to_dsp_snapshot(patch: &CoreModFxStudioPatch) -> ModFxDspPatchSnapshot {
    let mod_stages = core::array::from_fn(|idx| {
        let s = &patch.mod_stages[idx];
        ModStageSnapshot {
            enabled: s.enabled,
            kind: map_core_mod_kind(s.kind),
            insertion: map_core_insertion(s.insertion),
            lfo_waveform: map_core_lfo_waveform(s.lfo_waveform),
            rate_hz: s.rate_hz,
            depth: s.depth,
            feedback: s.feedback,
            stereo_phase_deg: s.stereo_phase_deg,
            phaser_stages: s.phaser_stages,
            chorus_voices: s.chorus_voices,
            dimension_cross_mix: s.dimension_cross_mix,
            thru_zero_flange: s.thru_zero_flange,
            mix: s.mix,
        }
    });
    ModFxDspPatchSnapshot {
        interp_mode: map_core_interp(patch.interp_mode),
        feedback: FeedbackMatrixSnapshot {
            topology: map_core_topology(patch.feedback.topology),
            matrix_ll: patch.feedback.matrix_ll,
            matrix_lr: patch.feedback.matrix_lr,
            matrix_rl: patch.feedback.matrix_rl,
            matrix_rr: patch.feedback.matrix_rr,
            feedback_high_cut_hz: patch.feedback.feedback_high_cut_hz,
            feedback_low_cut_hz: patch.feedback.feedback_low_cut_hz,
            feedback_resonance_q: patch.feedback.feedback_resonance_q,
            diffusion_amount: patch.feedback.diffusion_amount,
            diffusion_size_ms: patch.feedback.diffusion_size_ms,
        },
        color: AnalogColorSnapshot {
            mode: map_core_color_mode(patch.color.mode),
            drive_db: patch.color.drive_db,
            bbd_stages: patch.color.bbd_stages,
            tape_wow_depth: patch.color.tape_wow_depth,
            tape_flutter_depth: patch.color.tape_flutter_depth,
            tape_age_damping: patch.color.tape_age_damping,
            noise_floor_db: patch.color.noise_floor_db,
        },
        mod_stages,
        ducking: DuckingSnapshot {
            enabled: patch.ducking.enabled,
            use_external_sidechain: patch.ducking.use_external_sidechain,
            threshold_db: patch.ducking.threshold_db,
            ratio: patch.ducking.ratio,
            max_depth_db: patch.ducking.max_depth_db.abs(),
            attack_ms: patch.ducking.attack_ms,
            release_ms: patch.ducking.release_ms,
            sidechain_hpf_hz: patch.ducking.sidechain_hpf_hz,
        },
        stereo_width: patch.stereo_width,
        dry_wet_mix: patch.dry_wet_mix,
        output_trim_db: patch.output_trim_db,
    }
}

#[must_use]
pub fn core_plan_to_dsp_plan(plan: &CoreCompiledModFxPlan) -> ModFxCompiledRuntimePlan {
    let taps = core::array::from_fn(|idx| {
        let t = &plan.taps[idx];
        PlannedTapRuntime {
            enabled: t.enabled,
            delay_samples: t.delay_samples,
            gain_linear: t.gain_linear,
            pan_l: t.pan_l,
            pan_r: t.pan_r,
            polarity_sign: t.polarity_sign,
            feedback_send: t.feedback_send,
            high_cut_hz: t.high_cut_hz,
            low_cut_hz: t.low_cut_hz,
        }
    });
    let lfo_plans = core::array::from_fn(|idx| {
        let l = &plan.lfo_plans[idx];
        PlannedModLfoPhase {
            rate_hz: l.rate_hz,
            phase_inc_per_sample: l.phase_inc_per_sample,
            initial_phase_l_norm: l.initial_phase_l_norm,
            initial_phase_r_norm: l.initial_phase_r_norm,
        }
    });
    ModFxCompiledRuntimePlan {
        sample_rate: plan.sample_rate,
        bpm: plan.bpm,
        taps,
        lfo_plans,
        bbd_cutoff_hz: plan.bbd_cutoff_hz,
        plan_hash_fnv1a64: plan.plan_hash_fnv1a64,
    }
}

pub struct MultiTapBbdModNode {
    sample_rate: u32,
    seed: RenderSeed,
    engine: Option<MultiTapBbdModDspEngine>,
    patch: ModFxDspPatchSnapshot,
    plan: ModFxCompiledRuntimePlan,
    bpm: f64,
    transport_beat_pos: f64,
    aux_send_mode: bool,
    bypass: bool,
    last_telemetry: ModFxTelemetrySnapshot,
}

impl std::fmt::Debug for MultiTapBbdModNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MultiTapBbdModNode")
            .field("sample_rate", &self.sample_rate)
            .field("bpm", &self.bpm)
            .field("aux_send_mode", &self.aux_send_mode)
            .field("bypass", &self.bypass)
            .finish()
    }
}

impl Clone for MultiTapBbdModNode {
    fn clone(&self) -> Self {
        let mut engine = MultiTapBbdModDspEngine::new(self.sample_rate, self.seed).ok();
        let mut effective = self.patch;
        if self.aux_send_mode {
            effective.dry_wet_mix = 1.0;
        }
        if let Some(eng) = engine.as_mut() {
            eng.apply_plan_and_params(&effective, &self.plan);
        }
        Self {
            sample_rate: self.sample_rate,
            seed: self.seed,
            engine,
            patch: self.patch,
            plan: self.plan,
            bpm: self.bpm,
            transport_beat_pos: self.transport_beat_pos,
            aux_send_mode: self.aux_send_mode,
            bypass: self.bypass,
            last_telemetry: self.last_telemetry,
        }
    }
}

impl MultiTapBbdModNode {
    pub fn new(sample_rate: u32, seed: RenderSeed) -> Result<Self, ModFxDspError> {
        let mut engine = MultiTapBbdModDspEngine::new(sample_rate, seed)?;
        let patch = ModFxDspPatchSnapshot::default();
        let plan = ModFxCompiledRuntimePlan {
            sample_rate,
            bpm: 120.0,
            ..Default::default()
        };
        engine.apply_plan_and_params(&patch, &plan);
        let last_telemetry = engine.telemetry_snapshot();
        Ok(Self {
            sample_rate,
            seed,
            engine: Some(engine),
            patch,
            plan,
            bpm: 120.0,
            transport_beat_pos: 0.0,
            aux_send_mode: false,
            bypass: false,
            last_telemetry,
        })
    }

    pub fn from_core_patch_and_plan(
        sample_rate: u32,
        seed: RenderSeed,
        patch: &CoreModFxStudioPatch,
        plan: &CoreCompiledModFxPlan,
    ) -> Result<Self, ModFxDspError> {
        let mut node = Self::new(sample_rate, seed)?;
        let dsp_patch = core_patch_to_dsp_snapshot(patch);
        let dsp_plan = core_plan_to_dsp_plan(plan);
        node.apply_snapshot_and_plan(&dsp_patch, &dsp_plan);
        Ok(node)
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        self.seed = seed;
        if let Some(eng) = self.engine.as_mut() {
            eng.reset(seed);
        }
        self.commit_to_engine();
        if let Some(eng) = self.engine.as_ref() {
            self.last_telemetry = eng.telemetry_snapshot();
        }
    }

    pub fn apply_snapshot_and_plan(
        &mut self,
        patch: &ModFxDspPatchSnapshot,
        plan: &ModFxCompiledRuntimePlan,
    ) {
        self.patch = *patch;
        self.plan = *plan;
        if plan.bpm.is_finite() && plan.bpm > 0.0 {
            self.bpm = plan.bpm.clamp(20.0, 300.0);
        }
        self.commit_to_engine();
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        if !bpm.is_finite() || bpm <= 0.0 {
            return;
        }
        let next_bpm = bpm.clamp(20.0, 300.0);
        if (next_bpm - self.bpm).abs() < 1e-6 {
            return;
        }
        let ratio = self.bpm / next_bpm;
        let max_samples = f64::from(self.plan.sample_rate) * 4.0;
        for tap in &mut self.plan.taps {
            if tap.enabled {
                tap.delay_samples = (tap.delay_samples * ratio).clamp(1.0, max_samples);
            }
        }
        for lfo in &mut self.plan.lfo_plans {
            let scaled_rate = (lfo.rate_hz / ratio).clamp(0.01, 20.0);
            lfo.rate_hz = scaled_rate;
            lfo.phase_inc_per_sample = scaled_rate / f64::from(self.plan.sample_rate.max(8_000));
        }
        self.bpm = next_bpm;
        self.plan.bpm = next_bpm;
        self.commit_to_engine();
    }

    pub fn set_transport_beat_pos(&mut self, beat_pos: f64) {
        if beat_pos.is_finite() {
            self.transport_beat_pos = beat_pos;
        }
    }

    #[must_use]
    pub const fn tempo_bpm(&self) -> f64 {
        self.bpm
    }

    #[must_use]
    pub const fn transport_beat_pos(&self) -> f64 {
        self.transport_beat_pos
    }

    pub fn set_aux_send_mode(&mut self, enabled: bool) {
        self.aux_send_mode = enabled;
        self.commit_to_engine();
    }

    #[must_use]
    pub const fn is_aux_send_mode(&self) -> bool {
        self.aux_send_mode
    }

    #[must_use]
    pub const fn telemetry(&self) -> ModFxTelemetrySnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub const fn active_tap_count(&self) -> usize {
        let mut count = 0usize;
        let mut i = 0usize;
        while i < MODFX_DSP_MAX_TAPS {
            if self.plan.taps[i].enabled {
                count += 1;
            }
            i += 1;
        }
        count
    }

    fn commit_to_engine(&mut self) {
        let mut effective = self.patch;
        if self.aux_send_mode {
            effective.dry_wet_mix = 1.0;
        }
        if let Some(eng) = self.engine.as_mut() {
            eng.apply_plan_and_params(&effective, &self.plan);
        }
    }

    pub fn process_chunk_with_sidechain(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        sidechain_l: Option<&[f32]>,
        sidechain_r: Option<&[f32]>,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<ModFxTelemetrySnapshot, ModFxDspError> {
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        if self.bypass {
            for i in 0..len {
                out_l[i] = sanitize_and_flush_f32(in_l[i]);
                out_r[i] = sanitize_and_flush_f32(in_r[i]);
            }
            return Ok(self.last_telemetry);
        }
        let Some(eng) = self.engine.as_mut() else {
            return Ok(self.last_telemetry);
        };
        let snap = eng.process_block(
            &in_l[..len],
            &in_r[..len],
            sidechain_l.map(|s| &s[..len.min(s.len())]),
            sidechain_r.map(|s| &s[..len.min(s.len())]),
            &mut out_l[..len],
            &mut out_r[..len],
        )?;
        self.last_telemetry = snap;
        Ok(snap)
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_start = start.min(BLOCK_FRAMES);
        let clamped_end = end.min(BLOCK_FRAMES);
        if clamped_start >= clamped_end {
            return;
        }
        let len = clamped_end - clamped_start;
        let mut src_l = [0.0_f32; BLOCK_FRAMES];
        let mut src_r = [0.0_f32; BLOCK_FRAMES];
        let mut dst_l = [0.0_f32; BLOCK_FRAMES];
        let mut dst_r = [0.0_f32; BLOCK_FRAMES];
        for i in 0..len {
            src_l[i] = in_l[clamped_start + i] as f32;
            src_r[i] = in_r[clamped_start + i] as f32;
        }
        let _ = self.process_chunk_with_sidechain(
            &src_l[..len],
            &src_r[..len],
            None,
            None,
            &mut dst_l[..len],
            &mut dst_r[..len],
        );
        for i in 0..len {
            out_l[clamped_start + i] = f64::from(sanitize_and_flush_f32(dst_l[i]));
            out_r[clamped_start + i] = f64::from(sanitize_and_flush_f32(dst_r[i]));
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let v = value as f32;
        match param_hash {
            HASH_COLOR_MODE => {
                self.patch.color.mode = color_mode_from_index(value.round().clamp(0.0, 3.0) as u16);
                self.commit_to_engine();
                true
            }
            HASH_DRIVE_DB => {
                self.patch.color.drive_db = v.clamp(0.0, 24.0);
                self.commit_to_engine();
                true
            }
            HASH_BBD_STAGES => {
                self.patch.color.bbd_stages =
                    bbd_stages_from_index(value.round().clamp(0.0, 3.0) as u16);
                self.commit_to_engine();
                true
            }
            HASH_TAPE_WOW => {
                self.patch.color.tape_wow_depth = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_TAPE_FLUTTER => {
                self.patch.color.tape_flutter_depth = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_TAPE_AGE => {
                self.patch.color.tape_age_damping = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_FEEDBACK_TOPOLOGY => {
                self.patch.feedback.topology =
                    topology_from_index(value.round().clamp(0.0, 2.0) as u16);
                self.commit_to_engine();
                true
            }
            HASH_FEEDBACK_AMOUNT => {
                let fb = v.clamp(0.0, 1.1);
                match self.patch.feedback.topology {
                    FeedbackTopology::StereoDual => {
                        self.patch.feedback.matrix_ll = fb;
                        self.patch.feedback.matrix_lr = 0.0;
                        self.patch.feedback.matrix_rl = 0.0;
                        self.patch.feedback.matrix_rr = fb;
                    }
                    FeedbackTopology::PingPong => {
                        self.patch.feedback.matrix_ll = 0.0;
                        self.patch.feedback.matrix_lr = fb;
                        self.patch.feedback.matrix_rl = fb;
                        self.patch.feedback.matrix_rr = 0.0;
                    }
                    FeedbackTopology::CrossMatrix => {
                        let diag = fb * 0.65;
                        let cross = fb * 0.55;
                        self.patch.feedback.matrix_ll = diag;
                        self.patch.feedback.matrix_lr = cross;
                        self.patch.feedback.matrix_rl = -cross;
                        self.patch.feedback.matrix_rr = diag;
                    }
                }
                self.commit_to_engine();
                true
            }
            HASH_FEEDBACK_LOW_CUT => {
                let hi = self.patch.feedback.feedback_high_cut_hz.max(200.0);
                self.patch.feedback.feedback_low_cut_hz = v.clamp(20.0, (hi - 10.0).max(20.0));
                self.commit_to_engine();
                true
            }
            HASH_FEEDBACK_HIGH_CUT => {
                let lo = self.patch.feedback.feedback_low_cut_hz.max(20.0);
                self.patch.feedback.feedback_high_cut_hz =
                    v.clamp((lo + 10.0).min(20_000.0), 20_000.0);
                self.commit_to_engine();
                true
            }
            HASH_FEEDBACK_RESONANCE => {
                self.patch.feedback.feedback_resonance_q = v.clamp(0.5, 12.0);
                self.commit_to_engine();
                true
            }
            HASH_DIFFUSION_AMOUNT => {
                self.patch.feedback.diffusion_amount = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_DIFFUSION_SIZE => {
                self.patch.feedback.diffusion_size_ms = v.clamp(3.0, 19.0);
                self.commit_to_engine();
                true
            }
            HASH_MOD1_ENABLED => {
                self.patch.mod_stages[0].enabled = value >= 0.5;
                self.commit_to_engine();
                true
            }
            HASH_MOD1_KIND => {
                self.patch.mod_stages[0].kind =
                    mod_kind_from_index(value.round().clamp(0.0, 3.0) as u16);
                self.commit_to_engine();
                true
            }
            HASH_MOD1_INSERTION => {
                self.patch.mod_stages[0].insertion =
                    insertion_from_index(value.round().clamp(0.0, 2.0) as u16);
                self.commit_to_engine();
                true
            }
            HASH_MOD1_DEPTH => {
                self.patch.mod_stages[0].depth = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_MOD1_FEEDBACK => {
                self.patch.mod_stages[0].feedback = v.clamp(-0.92, 0.92);
                self.commit_to_engine();
                true
            }
            HASH_MOD2_ENABLED => {
                if MODFX_DSP_MOD_STAGES > 1 {
                    self.patch.mod_stages[1].enabled = value >= 0.5;
                    self.commit_to_engine();
                }
                true
            }
            HASH_MOD2_KIND => {
                if MODFX_DSP_MOD_STAGES > 1 {
                    self.patch.mod_stages[1].kind =
                        mod_kind_from_index(value.round().clamp(0.0, 3.0) as u16);
                    self.commit_to_engine();
                }
                true
            }
            HASH_MOD2_INSERTION => {
                if MODFX_DSP_MOD_STAGES > 1 {
                    self.patch.mod_stages[1].insertion =
                        insertion_from_index(value.round().clamp(0.0, 2.0) as u16);
                    self.commit_to_engine();
                }
                true
            }
            HASH_MOD2_DEPTH => {
                if MODFX_DSP_MOD_STAGES > 1 {
                    self.patch.mod_stages[1].depth = v.clamp(0.0, 1.0);
                    self.commit_to_engine();
                }
                true
            }
            HASH_MOD2_FEEDBACK => {
                if MODFX_DSP_MOD_STAGES > 1 {
                    self.patch.mod_stages[1].feedback = v.clamp(-0.92, 0.92);
                    self.commit_to_engine();
                }
                true
            }
            HASH_DUCKING_ENABLED => {
                self.patch.ducking.enabled = value >= 0.5;
                self.commit_to_engine();
                true
            }
            HASH_DUCKING_EXT_SC => {
                self.patch.ducking.use_external_sidechain = value >= 0.5;
                self.commit_to_engine();
                true
            }
            HASH_DUCKING_THRESHOLD => {
                self.patch.ducking.threshold_db = v.clamp(-60.0, 0.0);
                self.commit_to_engine();
                true
            }
            HASH_DUCKING_RATIO => {
                self.patch.ducking.ratio = v.clamp(1.0, 20.0);
                self.commit_to_engine();
                true
            }
            HASH_DUCKING_MAX_DEPTH => {
                self.patch.ducking.max_depth_db = v.abs().clamp(0.0, 36.0);
                self.commit_to_engine();
                true
            }
            HASH_STEREO_WIDTH => {
                self.patch.stereo_width = v.clamp(0.0, 2.0);
                self.commit_to_engine();
                true
            }
            HASH_DRY_WET_MIX | HASH_MIX => {
                self.patch.dry_wet_mix = v.clamp(0.0, 1.0);
                self.commit_to_engine();
                true
            }
            HASH_OUTPUT_TRIM_DB => {
                self.patch.output_trim_db = v.clamp(-24.0, 12.0);
                self.commit_to_engine();
                true
            }
            HASH_AUX_SEND_MODE => {
                self.aux_send_mode = value >= 0.5;
                self.commit_to_engine();
                true
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        self.set_float_param_by_hash(param_hash, f64::from(index))
    }
}

const fn color_mode_from_index(index: u16) -> AnalogColorMode {
    match index {
        0 => AnalogColorMode::CleanDigital,
        1 => AnalogColorMode::VintageBbd,
        2 => AnalogColorMode::AnalogTape,
        _ => AnalogColorMode::TubeDrive,
    }
}

const fn bbd_stages_from_index(index: u16) -> u16 {
    match index {
        0 => 512,
        1 => 1024,
        2 => 2048,
        _ => 4096,
    }
}

const fn topology_from_index(index: u16) -> FeedbackTopology {
    match index {
        0 => FeedbackTopology::StereoDual,
        1 => FeedbackTopology::PingPong,
        _ => FeedbackTopology::CrossMatrix,
    }
}

const fn mod_kind_from_index(index: u16) -> ModEffectKind {
    match index {
        0 => ModEffectKind::Bypass,
        1 => ModEffectKind::PhaserAllpass,
        2 => ModEffectKind::BbdChorusDimension,
        _ => ModEffectKind::StereoFlanger,
    }
}

const fn insertion_from_index(index: u16) -> ModInsertionPoint {
    match index {
        0 => ModInsertionPoint::PreDelay,
        1 => ModInsertionPoint::InFeedback,
        _ => ModInsertionPoint::PostDelay,
    }
}
