use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::multitap_delay_mod_model::{
    AnalogColorMode, MODFX_MAX_TAPS, MODFX_MOD_STAGE_COUNT, ModEffectKind, ModFxProjectState,
    ModInsertionPoint, TapTimeMode,
};
use unbound_daw_core::multitap_mod_fx_studio_bridge::{
    DEFAULT_MODFX_BPM, DEFAULT_MODFX_SAMPLE_RATE_HZ, ModFxStudioCommand, active_patch,
    apply_mod_fx_command, compile_model_patch_plan, factory_preset_model_patches_24,
};
use unbound_daw_core::multitap_rhythm_mod_planner::{
    PlannerSyncNoteDivision, RhythmGridRequest, TapRhythmPattern,
};
use unbound_daw_dsp::multitap_bbd_mod_dsp::{
    AnalogColorMode as DspAnalogColorMode, AnalogColorSnapshot,
    DelayInterpolationMode as DspDelayInterpolationMode, DuckingSnapshot, FeedbackMatrixSnapshot,
    FeedbackTopology as DspFeedbackTopology, LfoWaveform as DspLfoWaveform, MODFX_DSP_MAX_TAPS,
    MODFX_DSP_MOD_STAGES, MODFX_FREQ_RESPONSE_BINS, MODFX_LISSAJOUS_POINTS,
    ModEffectKind as DspModEffectKind, ModFxCompiledRuntimePlan, ModFxDspPatchSnapshot,
    ModFxTelemetrySnapshot, ModInsertionPoint as DspModInsertionPoint, ModStageSnapshot,
    MultiTapBbdModDspEngine, PlannedModLfoPhase, PlannedTapRuntime,
};
use unbound_daw_dsp::nodes::multitap_bbd_mod_adapter::{
    core_patch_to_dsp_snapshot, core_plan_to_dsp_plan,
};

use crate::views::mod_fx_routing_console_ui::{
    ConsoleColorMode, ConsoleModInsertion, ConsoleModKind, MODFX_CONSOLE_MOD_STAGES,
    ModConsoleIntent, ModFxRoutingConsoleState, apply_mod_console_intent,
};
use crate::views::multitap_delay_canvas_ui::{
    CanvasRhythmPreset, CanvasTimeDisplayMode, DelayCanvasIntent, MODFX_CANVAS_FREQ_BINS,
    MODFX_CANVAS_LISSAJOUS_POINTS, MODFX_CANVAS_TAP_COUNT, MultiTapDelayCanvasState,
    apply_multitap_delay_canvas_intent,
};

fn dsp_interp_to_u8(m: DspDelayInterpolationMode) -> u8 {
    match m {
        DspDelayInterpolationMode::LagrangeCubic => 0,
        DspDelayInterpolationMode::ThiranAllpass => 1,
    }
}

fn dsp_interp_from_u8(v: u8) -> DspDelayInterpolationMode {
    match v {
        1 => DspDelayInterpolationMode::ThiranAllpass,
        _ => DspDelayInterpolationMode::LagrangeCubic,
    }
}

fn dsp_color_to_u8(m: DspAnalogColorMode) -> u8 {
    match m {
        DspAnalogColorMode::CleanDigital => 0,
        DspAnalogColorMode::VintageBbd => 1,
        DspAnalogColorMode::AnalogTape => 2,
        DspAnalogColorMode::TubeDrive => 3,
    }
}

fn dsp_color_from_u8(v: u8) -> DspAnalogColorMode {
    match v {
        0 => DspAnalogColorMode::CleanDigital,
        1 => DspAnalogColorMode::VintageBbd,
        2 => DspAnalogColorMode::AnalogTape,
        _ => DspAnalogColorMode::TubeDrive,
    }
}

fn dsp_fb_to_u8(t: DspFeedbackTopology) -> u8 {
    match t {
        DspFeedbackTopology::StereoDual => 0,
        DspFeedbackTopology::PingPong => 1,
        DspFeedbackTopology::CrossMatrix => 2,
    }
}

fn dsp_fb_from_u8(v: u8) -> DspFeedbackTopology {
    match v {
        1 => DspFeedbackTopology::PingPong,
        2 => DspFeedbackTopology::CrossMatrix,
        _ => DspFeedbackTopology::StereoDual,
    }
}

fn dsp_mod_kind_to_u8(k: DspModEffectKind) -> u8 {
    match k {
        DspModEffectKind::Bypass => 0,
        DspModEffectKind::PhaserAllpass => 1,
        DspModEffectKind::BbdChorusDimension => 2,
        DspModEffectKind::StereoFlanger => 3,
    }
}

fn dsp_mod_kind_from_u8(v: u8) -> DspModEffectKind {
    match v {
        1 => DspModEffectKind::PhaserAllpass,
        2 => DspModEffectKind::BbdChorusDimension,
        3 => DspModEffectKind::StereoFlanger,
        _ => DspModEffectKind::Bypass,
    }
}

fn dsp_mod_ins_to_u8(p: DspModInsertionPoint) -> u8 {
    match p {
        DspModInsertionPoint::PreDelay => 0,
        DspModInsertionPoint::InFeedback => 1,
        DspModInsertionPoint::PostDelay => 2,
    }
}

fn dsp_mod_ins_from_u8(v: u8) -> DspModInsertionPoint {
    match v {
        0 => DspModInsertionPoint::PreDelay,
        1 => DspModInsertionPoint::InFeedback,
        _ => DspModInsertionPoint::PostDelay,
    }
}

fn dsp_lfo_to_u8(w: DspLfoWaveform) -> u8 {
    match w {
        DspLfoWaveform::Sine => 0,
        DspLfoWaveform::Triangle => 1,
        DspLfoWaveform::SineExp => 2,
        DspLfoWaveform::RandomDrift => 3,
    }
}

fn dsp_lfo_from_u8(v: u8) -> DspLfoWaveform {
    match v {
        1 => DspLfoWaveform::Triangle,
        2 => DspLfoWaveform::SineExp,
        3 => DspLfoWaveform::RandomDrift,
        _ => DspLfoWaveform::Sine,
    }
}

struct AtomicTapRuntimeSlot {
    enabled: AtomicBool,
    delay_samples_bits: AtomicU64,
    gain_linear_bits: AtomicU32,
    pan_l_bits: AtomicU32,
    pan_r_bits: AtomicU32,
    polarity_sign_bits: AtomicU32,
    feedback_send_bits: AtomicU32,
    high_cut_hz_bits: AtomicU32,
    low_cut_hz_bits: AtomicU32,
}

impl AtomicTapRuntimeSlot {
    fn new(t: PlannedTapRuntime) -> Self {
        Self {
            enabled: AtomicBool::new(t.enabled),
            delay_samples_bits: AtomicU64::new(t.delay_samples.to_bits()),
            gain_linear_bits: AtomicU32::new(t.gain_linear.to_bits()),
            pan_l_bits: AtomicU32::new(t.pan_l.to_bits()),
            pan_r_bits: AtomicU32::new(t.pan_r.to_bits()),
            polarity_sign_bits: AtomicU32::new(t.polarity_sign.to_bits()),
            feedback_send_bits: AtomicU32::new(t.feedback_send.to_bits()),
            high_cut_hz_bits: AtomicU32::new(t.high_cut_hz.to_bits()),
            low_cut_hz_bits: AtomicU32::new(t.low_cut_hz.to_bits()),
        }
    }

    fn store(&self, t: &PlannedTapRuntime) {
        self.enabled.store(t.enabled, Ordering::Relaxed);
        self.delay_samples_bits
            .store(t.delay_samples.to_bits(), Ordering::Relaxed);
        self.gain_linear_bits
            .store(t.gain_linear.to_bits(), Ordering::Relaxed);
        self.pan_l_bits.store(t.pan_l.to_bits(), Ordering::Relaxed);
        self.pan_r_bits.store(t.pan_r.to_bits(), Ordering::Relaxed);
        self.polarity_sign_bits
            .store(t.polarity_sign.to_bits(), Ordering::Relaxed);
        self.feedback_send_bits
            .store(t.feedback_send.to_bits(), Ordering::Relaxed);
        self.high_cut_hz_bits
            .store(t.high_cut_hz.to_bits(), Ordering::Relaxed);
        self.low_cut_hz_bits
            .store(t.low_cut_hz.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> PlannedTapRuntime {
        PlannedTapRuntime {
            enabled: self.enabled.load(Ordering::Relaxed),
            delay_samples: f64::from_bits(self.delay_samples_bits.load(Ordering::Relaxed)),
            gain_linear: f32::from_bits(self.gain_linear_bits.load(Ordering::Relaxed)),
            pan_l: f32::from_bits(self.pan_l_bits.load(Ordering::Relaxed)),
            pan_r: f32::from_bits(self.pan_r_bits.load(Ordering::Relaxed)),
            polarity_sign: f32::from_bits(self.polarity_sign_bits.load(Ordering::Relaxed)),
            feedback_send: f32::from_bits(self.feedback_send_bits.load(Ordering::Relaxed)),
            high_cut_hz: f32::from_bits(self.high_cut_hz_bits.load(Ordering::Relaxed)),
            low_cut_hz: f32::from_bits(self.low_cut_hz_bits.load(Ordering::Relaxed)),
        }
    }
}

struct AtomicLfoPlanSlot {
    rate_hz_bits: AtomicU64,
    phase_inc_bits: AtomicU64,
    init_l_bits: AtomicU64,
    init_r_bits: AtomicU64,
}

impl AtomicLfoPlanSlot {
    fn new(p: PlannedModLfoPhase) -> Self {
        Self {
            rate_hz_bits: AtomicU64::new(p.rate_hz.to_bits()),
            phase_inc_bits: AtomicU64::new(p.phase_inc_per_sample.to_bits()),
            init_l_bits: AtomicU64::new(p.initial_phase_l_norm.to_bits()),
            init_r_bits: AtomicU64::new(p.initial_phase_r_norm.to_bits()),
        }
    }

    fn store(&self, p: &PlannedModLfoPhase) {
        self.rate_hz_bits
            .store(p.rate_hz.to_bits(), Ordering::Relaxed);
        self.phase_inc_bits
            .store(p.phase_inc_per_sample.to_bits(), Ordering::Relaxed);
        self.init_l_bits
            .store(p.initial_phase_l_norm.to_bits(), Ordering::Relaxed);
        self.init_r_bits
            .store(p.initial_phase_r_norm.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> PlannedModLfoPhase {
        PlannedModLfoPhase {
            rate_hz: f64::from_bits(self.rate_hz_bits.load(Ordering::Relaxed)),
            phase_inc_per_sample: f64::from_bits(self.phase_inc_bits.load(Ordering::Relaxed)),
            initial_phase_l_norm: f64::from_bits(self.init_l_bits.load(Ordering::Relaxed)),
            initial_phase_r_norm: f64::from_bits(self.init_r_bits.load(Ordering::Relaxed)),
        }
    }
}

struct AtomicModStageSlot {
    enabled: AtomicBool,
    kind: AtomicU8,
    insertion: AtomicU8,
    lfo_waveform: AtomicU8,
    rate_hz_bits: AtomicU32,
    depth_bits: AtomicU32,
    feedback_bits: AtomicU32,
    stereo_phase_bits: AtomicU32,
    phaser_stages: AtomicU8,
    chorus_voices: AtomicU8,
    dim_cross_bits: AtomicU32,
    thru_zero_flange: AtomicBool,
    mix_bits: AtomicU32,
}

impl AtomicModStageSlot {
    fn new(s: ModStageSnapshot) -> Self {
        Self {
            enabled: AtomicBool::new(s.enabled),
            kind: AtomicU8::new(dsp_mod_kind_to_u8(s.kind)),
            insertion: AtomicU8::new(dsp_mod_ins_to_u8(s.insertion)),
            lfo_waveform: AtomicU8::new(dsp_lfo_to_u8(s.lfo_waveform)),
            rate_hz_bits: AtomicU32::new(s.rate_hz.to_bits()),
            depth_bits: AtomicU32::new(s.depth.to_bits()),
            feedback_bits: AtomicU32::new(s.feedback.to_bits()),
            stereo_phase_bits: AtomicU32::new(s.stereo_phase_deg.to_bits()),
            phaser_stages: AtomicU8::new(s.phaser_stages),
            chorus_voices: AtomicU8::new(s.chorus_voices),
            dim_cross_bits: AtomicU32::new(s.dimension_cross_mix.to_bits()),
            thru_zero_flange: AtomicBool::new(s.thru_zero_flange),
            mix_bits: AtomicU32::new(s.mix.to_bits()),
        }
    }

    fn store(&self, s: &ModStageSnapshot) {
        self.enabled.store(s.enabled, Ordering::Relaxed);
        self.kind
            .store(dsp_mod_kind_to_u8(s.kind), Ordering::Relaxed);
        self.insertion
            .store(dsp_mod_ins_to_u8(s.insertion), Ordering::Relaxed);
        self.lfo_waveform
            .store(dsp_lfo_to_u8(s.lfo_waveform), Ordering::Relaxed);
        self.rate_hz_bits
            .store(s.rate_hz.to_bits(), Ordering::Relaxed);
        self.depth_bits.store(s.depth.to_bits(), Ordering::Relaxed);
        self.feedback_bits
            .store(s.feedback.to_bits(), Ordering::Relaxed);
        self.stereo_phase_bits
            .store(s.stereo_phase_deg.to_bits(), Ordering::Relaxed);
        self.phaser_stages.store(s.phaser_stages, Ordering::Relaxed);
        self.chorus_voices.store(s.chorus_voices, Ordering::Relaxed);
        self.dim_cross_bits
            .store(s.dimension_cross_mix.to_bits(), Ordering::Relaxed);
        self.thru_zero_flange
            .store(s.thru_zero_flange, Ordering::Relaxed);
        self.mix_bits.store(s.mix.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> ModStageSnapshot {
        ModStageSnapshot {
            enabled: self.enabled.load(Ordering::Relaxed),
            kind: dsp_mod_kind_from_u8(self.kind.load(Ordering::Relaxed)),
            insertion: dsp_mod_ins_from_u8(self.insertion.load(Ordering::Relaxed)),
            lfo_waveform: dsp_lfo_from_u8(self.lfo_waveform.load(Ordering::Relaxed)),
            rate_hz: f32::from_bits(self.rate_hz_bits.load(Ordering::Relaxed)),
            depth: f32::from_bits(self.depth_bits.load(Ordering::Relaxed)),
            feedback: f32::from_bits(self.feedback_bits.load(Ordering::Relaxed)),
            stereo_phase_deg: f32::from_bits(self.stereo_phase_bits.load(Ordering::Relaxed)),
            phaser_stages: self.phaser_stages.load(Ordering::Relaxed),
            chorus_voices: self.chorus_voices.load(Ordering::Relaxed),
            dimension_cross_mix: f32::from_bits(self.dim_cross_bits.load(Ordering::Relaxed)),
            thru_zero_flange: self.thru_zero_flange.load(Ordering::Relaxed),
            mix: f32::from_bits(self.mix_bits.load(Ordering::Relaxed)),
        }
    }
}

struct AtomicRuntimeBundleSlot {
    interp_mode: AtomicU8,
    fb_topology: AtomicU8,
    fb_ll_bits: AtomicU32,
    fb_lr_bits: AtomicU32,
    fb_rl_bits: AtomicU32,
    fb_rr_bits: AtomicU32,
    fb_high_cut_bits: AtomicU32,
    fb_low_cut_bits: AtomicU32,
    fb_res_q_bits: AtomicU32,
    fb_diff_amt_bits: AtomicU32,
    fb_diff_size_bits: AtomicU32,
    color_mode: AtomicU8,
    color_drive_bits: AtomicU32,
    color_bbd_stages: AtomicU16,
    color_wow_bits: AtomicU32,
    color_flutter_bits: AtomicU32,
    color_age_bits: AtomicU32,
    color_noise_bits: AtomicU32,
    mod_stages: [AtomicModStageSlot; MODFX_DSP_MOD_STAGES],
    duck_enabled: AtomicBool,
    duck_ext_sc: AtomicBool,
    duck_thresh_bits: AtomicU32,
    duck_ratio_bits: AtomicU32,
    duck_max_depth_bits: AtomicU32,
    duck_attack_bits: AtomicU32,
    duck_release_bits: AtomicU32,
    duck_hpf_bits: AtomicU32,
    stereo_width_bits: AtomicU32,
    dry_wet_mix_bits: AtomicU32,
    output_trim_bits: AtomicU32,
    plan_sample_rate: AtomicU32,
    plan_bpm_bits: AtomicU64,
    plan_taps: [AtomicTapRuntimeSlot; MODFX_DSP_MAX_TAPS],
    plan_lfos: [AtomicLfoPlanSlot; MODFX_DSP_MOD_STAGES],
    plan_bbd_cutoff_bits: AtomicU32,
    plan_hash: AtomicU64,
}

impl AtomicRuntimeBundleSlot {
    fn new() -> Self {
        let p = ModFxDspPatchSnapshot::default();
        let r = ModFxCompiledRuntimePlan::default();
        Self {
            interp_mode: AtomicU8::new(dsp_interp_to_u8(p.interp_mode)),
            fb_topology: AtomicU8::new(dsp_fb_to_u8(p.feedback.topology)),
            fb_ll_bits: AtomicU32::new(p.feedback.matrix_ll.to_bits()),
            fb_lr_bits: AtomicU32::new(p.feedback.matrix_lr.to_bits()),
            fb_rl_bits: AtomicU32::new(p.feedback.matrix_rl.to_bits()),
            fb_rr_bits: AtomicU32::new(p.feedback.matrix_rr.to_bits()),
            fb_high_cut_bits: AtomicU32::new(p.feedback.feedback_high_cut_hz.to_bits()),
            fb_low_cut_bits: AtomicU32::new(p.feedback.feedback_low_cut_hz.to_bits()),
            fb_res_q_bits: AtomicU32::new(p.feedback.feedback_resonance_q.to_bits()),
            fb_diff_amt_bits: AtomicU32::new(p.feedback.diffusion_amount.to_bits()),
            fb_diff_size_bits: AtomicU32::new(p.feedback.diffusion_size_ms.to_bits()),
            color_mode: AtomicU8::new(dsp_color_to_u8(p.color.mode)),
            color_drive_bits: AtomicU32::new(p.color.drive_db.to_bits()),
            color_bbd_stages: AtomicU16::new(p.color.bbd_stages),
            color_wow_bits: AtomicU32::new(p.color.tape_wow_depth.to_bits()),
            color_flutter_bits: AtomicU32::new(p.color.tape_flutter_depth.to_bits()),
            color_age_bits: AtomicU32::new(p.color.tape_age_damping.to_bits()),
            color_noise_bits: AtomicU32::new(p.color.noise_floor_db.to_bits()),
            mod_stages: core::array::from_fn(|i| AtomicModStageSlot::new(p.mod_stages[i])),
            duck_enabled: AtomicBool::new(p.ducking.enabled),
            duck_ext_sc: AtomicBool::new(p.ducking.use_external_sidechain),
            duck_thresh_bits: AtomicU32::new(p.ducking.threshold_db.to_bits()),
            duck_ratio_bits: AtomicU32::new(p.ducking.ratio.to_bits()),
            duck_max_depth_bits: AtomicU32::new(p.ducking.max_depth_db.to_bits()),
            duck_attack_bits: AtomicU32::new(p.ducking.attack_ms.to_bits()),
            duck_release_bits: AtomicU32::new(p.ducking.release_ms.to_bits()),
            duck_hpf_bits: AtomicU32::new(p.ducking.sidechain_hpf_hz.to_bits()),
            stereo_width_bits: AtomicU32::new(p.stereo_width.to_bits()),
            dry_wet_mix_bits: AtomicU32::new(p.dry_wet_mix.to_bits()),
            output_trim_bits: AtomicU32::new(p.output_trim_db.to_bits()),
            plan_sample_rate: AtomicU32::new(r.sample_rate),
            plan_bpm_bits: AtomicU64::new(r.bpm.to_bits()),
            plan_taps: core::array::from_fn(|i| AtomicTapRuntimeSlot::new(r.taps[i])),
            plan_lfos: core::array::from_fn(|i| AtomicLfoPlanSlot::new(r.lfo_plans[i])),
            plan_bbd_cutoff_bits: AtomicU32::new(r.bbd_cutoff_hz.to_bits()),
            plan_hash: AtomicU64::new(r.plan_hash_fnv1a64),
        }
    }

    fn store(&self, p: &ModFxDspPatchSnapshot, r: &ModFxCompiledRuntimePlan) {
        self.interp_mode
            .store(dsp_interp_to_u8(p.interp_mode), Ordering::Relaxed);
        self.fb_topology
            .store(dsp_fb_to_u8(p.feedback.topology), Ordering::Relaxed);
        self.fb_ll_bits
            .store(p.feedback.matrix_ll.to_bits(), Ordering::Relaxed);
        self.fb_lr_bits
            .store(p.feedback.matrix_lr.to_bits(), Ordering::Relaxed);
        self.fb_rl_bits
            .store(p.feedback.matrix_rl.to_bits(), Ordering::Relaxed);
        self.fb_rr_bits
            .store(p.feedback.matrix_rr.to_bits(), Ordering::Relaxed);
        self.fb_high_cut_bits
            .store(p.feedback.feedback_high_cut_hz.to_bits(), Ordering::Relaxed);
        self.fb_low_cut_bits
            .store(p.feedback.feedback_low_cut_hz.to_bits(), Ordering::Relaxed);
        self.fb_res_q_bits
            .store(p.feedback.feedback_resonance_q.to_bits(), Ordering::Relaxed);
        self.fb_diff_amt_bits
            .store(p.feedback.diffusion_amount.to_bits(), Ordering::Relaxed);
        self.fb_diff_size_bits
            .store(p.feedback.diffusion_size_ms.to_bits(), Ordering::Relaxed);
        self.color_mode
            .store(dsp_color_to_u8(p.color.mode), Ordering::Relaxed);
        self.color_drive_bits
            .store(p.color.drive_db.to_bits(), Ordering::Relaxed);
        self.color_bbd_stages
            .store(p.color.bbd_stages, Ordering::Relaxed);
        self.color_wow_bits
            .store(p.color.tape_wow_depth.to_bits(), Ordering::Relaxed);
        self.color_flutter_bits
            .store(p.color.tape_flutter_depth.to_bits(), Ordering::Relaxed);
        self.color_age_bits
            .store(p.color.tape_age_damping.to_bits(), Ordering::Relaxed);
        self.color_noise_bits
            .store(p.color.noise_floor_db.to_bits(), Ordering::Relaxed);
        for i in 0..MODFX_DSP_MOD_STAGES {
            self.mod_stages[i].store(&p.mod_stages[i]);
        }
        self.duck_enabled
            .store(p.ducking.enabled, Ordering::Relaxed);
        self.duck_ext_sc
            .store(p.ducking.use_external_sidechain, Ordering::Relaxed);
        self.duck_thresh_bits
            .store(p.ducking.threshold_db.to_bits(), Ordering::Relaxed);
        self.duck_ratio_bits
            .store(p.ducking.ratio.to_bits(), Ordering::Relaxed);
        self.duck_max_depth_bits
            .store(p.ducking.max_depth_db.to_bits(), Ordering::Relaxed);
        self.duck_attack_bits
            .store(p.ducking.attack_ms.to_bits(), Ordering::Relaxed);
        self.duck_release_bits
            .store(p.ducking.release_ms.to_bits(), Ordering::Relaxed);
        self.duck_hpf_bits
            .store(p.ducking.sidechain_hpf_hz.to_bits(), Ordering::Relaxed);
        self.stereo_width_bits
            .store(p.stereo_width.to_bits(), Ordering::Relaxed);
        self.dry_wet_mix_bits
            .store(p.dry_wet_mix.to_bits(), Ordering::Relaxed);
        self.output_trim_bits
            .store(p.output_trim_db.to_bits(), Ordering::Relaxed);
        self.plan_sample_rate
            .store(r.sample_rate, Ordering::Relaxed);
        self.plan_bpm_bits.store(r.bpm.to_bits(), Ordering::Relaxed);
        for i in 0..MODFX_DSP_MAX_TAPS {
            self.plan_taps[i].store(&r.taps[i]);
        }
        for i in 0..MODFX_DSP_MOD_STAGES {
            self.plan_lfos[i].store(&r.lfo_plans[i]);
        }
        self.plan_bbd_cutoff_bits
            .store(r.bbd_cutoff_hz.to_bits(), Ordering::Relaxed);
        self.plan_hash.store(r.plan_hash_fnv1a64, Ordering::Relaxed);
    }

    fn load(&self) -> (ModFxDspPatchSnapshot, ModFxCompiledRuntimePlan) {
        let patch = ModFxDspPatchSnapshot {
            interp_mode: dsp_interp_from_u8(self.interp_mode.load(Ordering::Relaxed)),
            feedback: FeedbackMatrixSnapshot {
                topology: dsp_fb_from_u8(self.fb_topology.load(Ordering::Relaxed)),
                matrix_ll: f32::from_bits(self.fb_ll_bits.load(Ordering::Relaxed)),
                matrix_lr: f32::from_bits(self.fb_lr_bits.load(Ordering::Relaxed)),
                matrix_rl: f32::from_bits(self.fb_rl_bits.load(Ordering::Relaxed)),
                matrix_rr: f32::from_bits(self.fb_rr_bits.load(Ordering::Relaxed)),
                feedback_high_cut_hz: f32::from_bits(self.fb_high_cut_bits.load(Ordering::Relaxed)),
                feedback_low_cut_hz: f32::from_bits(self.fb_low_cut_bits.load(Ordering::Relaxed)),
                feedback_resonance_q: f32::from_bits(self.fb_res_q_bits.load(Ordering::Relaxed)),
                diffusion_amount: f32::from_bits(self.fb_diff_amt_bits.load(Ordering::Relaxed)),
                diffusion_size_ms: f32::from_bits(self.fb_diff_size_bits.load(Ordering::Relaxed)),
            },
            color: AnalogColorSnapshot {
                mode: dsp_color_from_u8(self.color_mode.load(Ordering::Relaxed)),
                drive_db: f32::from_bits(self.color_drive_bits.load(Ordering::Relaxed)),
                bbd_stages: self.color_bbd_stages.load(Ordering::Relaxed),
                tape_wow_depth: f32::from_bits(self.color_wow_bits.load(Ordering::Relaxed)),
                tape_flutter_depth: f32::from_bits(self.color_flutter_bits.load(Ordering::Relaxed)),
                tape_age_damping: f32::from_bits(self.color_age_bits.load(Ordering::Relaxed)),
                noise_floor_db: f32::from_bits(self.color_noise_bits.load(Ordering::Relaxed)),
            },
            mod_stages: core::array::from_fn(|i| self.mod_stages[i].load()),
            ducking: DuckingSnapshot {
                enabled: self.duck_enabled.load(Ordering::Relaxed),
                use_external_sidechain: self.duck_ext_sc.load(Ordering::Relaxed),
                threshold_db: f32::from_bits(self.duck_thresh_bits.load(Ordering::Relaxed)),
                ratio: f32::from_bits(self.duck_ratio_bits.load(Ordering::Relaxed)),
                max_depth_db: f32::from_bits(self.duck_max_depth_bits.load(Ordering::Relaxed)),
                attack_ms: f32::from_bits(self.duck_attack_bits.load(Ordering::Relaxed)),
                release_ms: f32::from_bits(self.duck_release_bits.load(Ordering::Relaxed)),
                sidechain_hpf_hz: f32::from_bits(self.duck_hpf_bits.load(Ordering::Relaxed)),
            },
            stereo_width: f32::from_bits(self.stereo_width_bits.load(Ordering::Relaxed)),
            dry_wet_mix: f32::from_bits(self.dry_wet_mix_bits.load(Ordering::Relaxed)),
            output_trim_db: f32::from_bits(self.output_trim_bits.load(Ordering::Relaxed)),
        };
        let plan = ModFxCompiledRuntimePlan {
            sample_rate: self.plan_sample_rate.load(Ordering::Relaxed),
            bpm: f64::from_bits(self.plan_bpm_bits.load(Ordering::Relaxed)),
            taps: core::array::from_fn(|i| self.plan_taps[i].load()),
            lfo_plans: core::array::from_fn(|i| self.plan_lfos[i].load()),
            bbd_cutoff_hz: f32::from_bits(self.plan_bbd_cutoff_bits.load(Ordering::Relaxed)),
            plan_hash_fnv1a64: self.plan_hash.load(Ordering::Relaxed),
        };
        (patch, plan)
    }
}

struct AtomicModFxTelemetrySlot {
    input_peak_l_bits: AtomicU32,
    input_peak_r_bits: AtomicU32,
    wet_peak_l_bits: AtomicU32,
    wet_peak_r_bits: AtomicU32,
    ducking_gr_bits: AtomicU32,
    stereo_corr_bits: AtomicU32,
    tap_live_bits: [AtomicU32; MODFX_DSP_MAX_TAPS],
    filter_mag_bits: [AtomicU32; MODFX_FREQ_RESPONSE_BINS],
    lissajous_x_bits: [AtomicU32; MODFX_LISSAJOUS_POINTS],
    lissajous_y_bits: [AtomicU32; MODFX_LISSAJOUS_POINTS],
    lfo_phase_bits: [AtomicU32; 2],
}

impl AtomicModFxTelemetrySlot {
    fn new() -> Self {
        let d = ModFxTelemetrySnapshot::default();
        Self {
            input_peak_l_bits: AtomicU32::new(d.input_peak_l.to_bits()),
            input_peak_r_bits: AtomicU32::new(d.input_peak_r.to_bits()),
            wet_peak_l_bits: AtomicU32::new(d.wet_peak_l.to_bits()),
            wet_peak_r_bits: AtomicU32::new(d.wet_peak_r.to_bits()),
            ducking_gr_bits: AtomicU32::new(d.ducking_gain_reduction_db.to_bits()),
            stereo_corr_bits: AtomicU32::new(d.stereo_correlation.to_bits()),
            tap_live_bits: core::array::from_fn(|i| AtomicU32::new(d.tap_live_levels[i].to_bits())),
            filter_mag_bits: core::array::from_fn(|i| {
                AtomicU32::new(d.feedback_filter_mag_db[i].to_bits())
            }),
            lissajous_x_bits: core::array::from_fn(|i| AtomicU32::new(d.lissajous_x[i].to_bits())),
            lissajous_y_bits: core::array::from_fn(|i| AtomicU32::new(d.lissajous_y[i].to_bits())),
            lfo_phase_bits: core::array::from_fn(|i| AtomicU32::new(d.lfo_phase_norm[i].to_bits())),
        }
    }

    fn store(&self, s: &ModFxTelemetrySnapshot) {
        self.input_peak_l_bits
            .store(s.input_peak_l.to_bits(), Ordering::Relaxed);
        self.input_peak_r_bits
            .store(s.input_peak_r.to_bits(), Ordering::Relaxed);
        self.wet_peak_l_bits
            .store(s.wet_peak_l.to_bits(), Ordering::Relaxed);
        self.wet_peak_r_bits
            .store(s.wet_peak_r.to_bits(), Ordering::Relaxed);
        self.ducking_gr_bits
            .store(s.ducking_gain_reduction_db.to_bits(), Ordering::Relaxed);
        self.stereo_corr_bits
            .store(s.stereo_correlation.to_bits(), Ordering::Relaxed);
        for i in 0..MODFX_DSP_MAX_TAPS {
            self.tap_live_bits[i].store(s.tap_live_levels[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..MODFX_FREQ_RESPONSE_BINS {
            self.filter_mag_bits[i].store(s.feedback_filter_mag_db[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..MODFX_LISSAJOUS_POINTS {
            self.lissajous_x_bits[i].store(s.lissajous_x[i].to_bits(), Ordering::Relaxed);
            self.lissajous_y_bits[i].store(s.lissajous_y[i].to_bits(), Ordering::Relaxed);
        }
        for i in 0..2 {
            self.lfo_phase_bits[i].store(s.lfo_phase_norm[i].to_bits(), Ordering::Relaxed);
        }
    }

    fn load(&self) -> ModFxTelemetrySnapshot {
        ModFxTelemetrySnapshot {
            input_peak_l: f32::from_bits(self.input_peak_l_bits.load(Ordering::Relaxed)),
            input_peak_r: f32::from_bits(self.input_peak_r_bits.load(Ordering::Relaxed)),
            wet_peak_l: f32::from_bits(self.wet_peak_l_bits.load(Ordering::Relaxed)),
            wet_peak_r: f32::from_bits(self.wet_peak_r_bits.load(Ordering::Relaxed)),
            ducking_gain_reduction_db: f32::from_bits(self.ducking_gr_bits.load(Ordering::Relaxed)),
            stereo_correlation: f32::from_bits(self.stereo_corr_bits.load(Ordering::Relaxed)),
            tap_live_levels: core::array::from_fn(|i| {
                f32::from_bits(self.tap_live_bits[i].load(Ordering::Relaxed))
            }),
            feedback_filter_mag_db: core::array::from_fn(|i| {
                f32::from_bits(self.filter_mag_bits[i].load(Ordering::Relaxed))
            }),
            lissajous_x: core::array::from_fn(|i| {
                f32::from_bits(self.lissajous_x_bits[i].load(Ordering::Relaxed))
            }),
            lissajous_y: core::array::from_fn(|i| {
                f32::from_bits(self.lissajous_y_bits[i].load(Ordering::Relaxed))
            }),
            lfo_phase_norm: core::array::from_fn(|i| {
                f32::from_bits(self.lfo_phase_bits[i].load(Ordering::Relaxed))
            }),
        }
    }
}

pub struct ModFxLockFreeBridge {
    plan_active_slot: AtomicU8,
    plan_generation: AtomicU64,
    applied_generation: AtomicU64,
    plan_slots: [AtomicRuntimeBundleSlot; 2],
    telemetry_active_slot: AtomicU8,
    telemetry_generation: AtomicU64,
    telemetry_slots: [AtomicModFxTelemetrySlot; 2],
}

impl Default for ModFxLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ModFxLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            plan_active_slot: AtomicU8::new(0),
            plan_generation: AtomicU64::new(0),
            applied_generation: AtomicU64::new(0),
            plan_slots: [
                AtomicRuntimeBundleSlot::new(),
                AtomicRuntimeBundleSlot::new(),
            ],
            telemetry_active_slot: AtomicU8::new(0),
            telemetry_generation: AtomicU64::new(0),
            telemetry_slots: [
                AtomicModFxTelemetrySlot::new(),
                AtomicModFxTelemetrySlot::new(),
            ],
        }
    }

    pub fn publish_runtime_bundle(
        &self,
        patch: &ModFxDspPatchSnapshot,
        plan: &ModFxCompiledRuntimePlan,
    ) -> u64 {
        let current = self.plan_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.plan_slots[usize::from(next)].store(patch, plan);
        self.plan_active_slot.store(next, Ordering::Release);
        self.plan_generation
            .fetch_add(1, Ordering::Release)
            .saturating_add(1)
    }

    pub fn compile_and_publish_state(
        &self,
        state: &ModFxProjectState,
        bpm: f64,
        sample_rate: u32,
        transport_beat_pos: f64,
    ) -> Option<u64> {
        let patch = active_patch(state);
        let core_plan =
            compile_model_patch_plan(patch, bpm, sample_rate, transport_beat_pos).ok()?;
        let dsp_patch = core_patch_to_dsp_snapshot(patch);
        let dsp_plan = core_plan_to_dsp_plan(&core_plan);
        Some(self.publish_runtime_bundle(&dsp_patch, &dsp_plan))
    }

    pub fn apply_pending_plan_rt(&self, engine: &mut MultiTapBbdModDspEngine) -> bool {
        let target_gen = self.plan_generation.load(Ordering::Acquire);
        let applied_gen = self.applied_generation.load(Ordering::Relaxed);
        if target_gen == applied_gen {
            return false;
        }
        let active = self.plan_active_slot.load(Ordering::Acquire) & 1;
        let (patch, plan) = self.plan_slots[usize::from(active)].load();
        engine.apply_plan_and_params(&patch, &plan);
        self.applied_generation.store(target_gen, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, frame: &ModFxTelemetrySnapshot) {
        let current = self.telemetry_active_slot.load(Ordering::Relaxed) & 1;
        let next = current ^ 1;
        self.telemetry_slots[usize::from(next)].store(frame);
        self.telemetry_active_slot.store(next, Ordering::Release);
        self.telemetry_generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> ModFxTelemetrySnapshot {
        let active = self.telemetry_active_slot.load(Ordering::Acquire) & 1;
        self.telemetry_slots[usize::from(active)].load()
    }

    #[must_use]
    pub fn plan_generation(&self) -> u64 {
        self.plan_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn applied_generation(&self) -> u64 {
        self.applied_generation.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_generation.load(Ordering::Acquire)
    }
}

fn core_color_to_console(mode: AnalogColorMode) -> ConsoleColorMode {
    match mode {
        AnalogColorMode::CleanDigital => ConsoleColorMode::CleanDigital,
        AnalogColorMode::VintageBbd => ConsoleColorMode::VintageBbd,
        AnalogColorMode::AnalogTape => ConsoleColorMode::AnalogTape,
        AnalogColorMode::TubeDrive => ConsoleColorMode::TubeDrive,
    }
}

fn console_color_to_core(mode: ConsoleColorMode) -> AnalogColorMode {
    match mode {
        ConsoleColorMode::CleanDigital => AnalogColorMode::CleanDigital,
        ConsoleColorMode::VintageBbd => AnalogColorMode::VintageBbd,
        ConsoleColorMode::AnalogTape => AnalogColorMode::AnalogTape,
        ConsoleColorMode::TubeDrive => AnalogColorMode::TubeDrive,
    }
}

fn core_mod_kind_to_console(kind: ModEffectKind) -> ConsoleModKind {
    match kind {
        ModEffectKind::Bypass => ConsoleModKind::Bypass,
        ModEffectKind::PhaserAllpass => ConsoleModKind::PhaserAllpass,
        ModEffectKind::BbdChorusDimension => ConsoleModKind::BbdChorusDimension,
        ModEffectKind::StereoFlanger => ConsoleModKind::StereoFlanger,
    }
}

fn console_mod_kind_to_core(kind: ConsoleModKind) -> ModEffectKind {
    match kind {
        ConsoleModKind::Bypass => ModEffectKind::Bypass,
        ConsoleModKind::PhaserAllpass => ModEffectKind::PhaserAllpass,
        ConsoleModKind::BbdChorusDimension => ModEffectKind::BbdChorusDimension,
        ConsoleModKind::StereoFlanger => ModEffectKind::StereoFlanger,
    }
}

fn core_mod_ins_to_console(ins: ModInsertionPoint) -> ConsoleModInsertion {
    match ins {
        ModInsertionPoint::PreDelay => ConsoleModInsertion::PreDelay,
        ModInsertionPoint::InFeedback => ConsoleModInsertion::InFeedback,
        ModInsertionPoint::PostDelay => ConsoleModInsertion::PostDelay,
    }
}

fn console_mod_ins_to_core(ins: ConsoleModInsertion) -> ModInsertionPoint {
    match ins {
        ConsoleModInsertion::PreDelay => ModInsertionPoint::PreDelay,
        ConsoleModInsertion::InFeedback => ModInsertionPoint::InFeedback,
        ConsoleModInsertion::PostDelay => ModInsertionPoint::PostDelay,
    }
}

fn canvas_rhythm_to_planner(preset: CanvasRhythmPreset) -> TapRhythmPattern {
    match preset {
        CanvasRhythmPreset::StraightGrid => TapRhythmPattern::StraightGrid,
        CanvasRhythmPreset::DottedSyncopation => TapRhythmPattern::DottedSyncopation,
        CanvasRhythmPreset::TripletCascade => TapRhythmPattern::TripletCascade,
        CanvasRhythmPreset::CrescendoBuild => TapRhythmPattern::CrescendoBuild,
        CanvasRhythmPreset::DecrescendoTail => TapRhythmPattern::DecrescendoTail,
        CanvasRhythmPreset::GoldenRatioAccelerando => TapRhythmPattern::GoldenRatioAccelerando,
        CanvasRhythmPreset::GoldenRatioRitardando => TapRhythmPattern::GoldenRatioRitardando,
        CanvasRhythmPreset::PingPongPolyrhythm => TapRhythmPattern::PingPongPolyrhythm,
    }
}

pub fn sync_views_from_modfx_state(
    state: &ModFxProjectState,
    canvas: &mut MultiTapDelayCanvasState,
    console: &mut ModFxRoutingConsoleState,
) {
    let patch = active_patch(state);
    let any_sync = patch
        .taps
        .iter()
        .any(|t| t.enabled && t.time_mode == TapTimeMode::TempoSync);
    canvas.time_mode = if any_sync {
        CanvasTimeDisplayMode::TempoSync
    } else {
        CanvasTimeDisplayMode::Milliseconds
    };

    for idx in 0..MODFX_CANVAS_TAP_COUNT.min(MODFX_MAX_TAPS) {
        let src = &patch.taps[idx];
        let delay_ms = src.delay_ms.clamp(1.0, 2000.0);
        canvas.taps[idx].tap_index = idx as u8;
        canvas.taps[idx].enabled = src.enabled;
        canvas.taps[idx].delay_ms = delay_ms;
        canvas.taps[idx].delay_norm = (delay_ms / 2000.0).clamp(0.0, 1.0);
        canvas.taps[idx].gain_db = src.gain_db.clamp(-36.0, 0.0);
        canvas.taps[idx].pan = src.pan.clamp(-1.0, 1.0);
        canvas.taps[idx].invert_polarity = src.invert_polarity;
    }

    canvas.feedback_low_cut_hz = patch.feedback.feedback_low_cut_hz.clamp(20.0, 20_000.0);
    canvas.feedback_high_cut_hz = patch.feedback.feedback_high_cut_hz.clamp(20.0, 20_000.0);
    canvas.feedback_resonance_q = patch.feedback.feedback_resonance_q.clamp(0.5, 12.0);
    canvas.diffusion_amount = patch.feedback.diffusion_amount.clamp(0.0, 1.0);
    canvas.recompute_filter_curve();

    console.active_slot_b = state.active_slot_b;
    console.color_mode = core_color_to_console(patch.color.mode);
    console.drive_db = patch.color.drive_db.clamp(0.0, 24.0);
    console.bbd_stages = patch.color.bbd_stages;
    console.tape_wow_depth = patch.color.tape_wow_depth.clamp(0.0, 1.0);
    console.tape_flutter_depth = patch.color.tape_flutter_depth.clamp(0.0, 1.0);
    console.tape_age_damping = patch.color.tape_age_damping.clamp(0.0, 1.0);
    console.diffusion_amount = patch.feedback.diffusion_amount.clamp(0.0, 1.0);
    console.stereo_width = patch.stereo_width.clamp(0.0, 2.0);
    console.dry_wet_mix = patch.dry_wet_mix.clamp(0.0, 1.0);

    for i in 0..MODFX_CONSOLE_MOD_STAGES.min(MODFX_MOD_STAGE_COUNT) {
        let src = &patch.mod_stages[i];
        console.mod_stages[i].enabled = src.enabled;
        console.mod_stages[i].kind = core_mod_kind_to_console(src.kind);
        console.mod_stages[i].insertion = core_mod_ins_to_console(src.insertion);
        console.mod_stages[i].tempo_sync = src.tempo_sync;
        console.mod_stages[i].rate_hz = src.rate_hz.clamp(0.05, 12.0);
        console.mod_stages[i].depth = src.depth.clamp(0.0, 1.0);
        console.mod_stages[i].feedback = src.feedback.clamp(-0.95, 0.95);
        console.mod_stages[i].stereo_phase_deg = src.stereo_phase_deg.clamp(0.0, 360.0);
        console.mod_stages[i].phaser_stages = src.phaser_stages;
        console.mod_stages[i].dimension_cross_mix = src.dimension_cross_mix.clamp(0.0, 1.0);
        console.mod_stages[i].thru_zero_flange = src.thru_zero_flange;
        console.mod_stages[i].mix = src.mix.clamp(0.0, 1.0);
    }

    console.ducking.enabled = patch.ducking.enabled;
    console.ducking.use_external_sidechain = patch.ducking.use_external_sidechain;
    console.ducking.threshold_db = patch.ducking.threshold_db.clamp(-60.0, 0.0);
    console.ducking.ratio = patch.ducking.ratio.clamp(1.0, 20.0);
    console.ducking.max_depth_db = patch.ducking.max_depth_db.abs().clamp(0.0, 36.0);
    console.ducking.attack_ms = patch.ducking.attack_ms.clamp(0.5, 250.0);
    console.ducking.release_ms = patch.ducking.release_ms.clamp(10.0, 2000.0);
}

pub fn feed_telemetry_to_modfx_views(
    frame: &ModFxTelemetrySnapshot,
    canvas: &mut MultiTapDelayCanvasState,
    console: &mut ModFxRoutingConsoleState,
) {
    for i in 0..MODFX_CANVAS_TAP_COUNT.min(MODFX_DSP_MAX_TAPS) {
        let lvl = frame.tap_live_levels[i];
        canvas.taps[i].live_level = if lvl.is_finite() {
            lvl.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    for i in 0..MODFX_CANVAS_FREQ_BINS.min(MODFX_FREQ_RESPONSE_BINS) {
        let mag = frame.feedback_filter_mag_db[i];
        canvas.feedback_filter_mag_db[i] = if mag.is_finite() {
            mag.clamp(-24.0, 12.0)
        } else {
            0.0
        };
    }
    for i in 0..MODFX_CANVAS_LISSAJOUS_POINTS.min(MODFX_LISSAJOUS_POINTS) {
        let lx = frame.lissajous_x[i];
        let ly = frame.lissajous_y[i];
        canvas.lissajous_x[i] = if lx.is_finite() {
            lx.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        canvas.lissajous_y[i] = if ly.is_finite() {
            ly.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }
    canvas.stereo_correlation = if frame.stereo_correlation.is_finite() {
        frame.stereo_correlation.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let duck_gr = if frame.ducking_gain_reduction_db.is_finite() {
        frame.ducking_gain_reduction_db.clamp(-36.0, 0.0)
    } else {
        0.0
    };
    canvas.ducking_gain_reduction_db = duck_gr;
    console.ducking.live_reduction_db = duck_gr;
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_delay_canvas_intent_bridged(
    state: &mut ModFxProjectState,
    canvas: &mut MultiTapDelayCanvasState,
    console: &mut ModFxRoutingConsoleState,
    bridge: &ModFxLockFreeBridge,
    intent: DelayCanvasIntent,
    bpm: f64,
    sample_rate: u32,
    transport_beat_pos: f64,
) -> Option<u64> {
    apply_multitap_delay_canvas_intent(canvas, intent);
    let safe_bpm = if bpm.is_finite() && bpm > 0.0 {
        bpm.clamp(20.0, 300.0)
    } else {
        DEFAULT_MODFX_BPM
    };
    let safe_sr = if sample_rate >= 8_000 {
        sample_rate
    } else {
        DEFAULT_MODFX_SAMPLE_RATE_HZ
    };

    let cmd = match intent {
        DelayCanvasIntent::SelectTap(_) => None,
        DelayCanvasIntent::ToggleTapEnabled(idx) => {
            let i = usize::from(idx);
            if i < MODFX_MAX_TAPS {
                let mut tap = active_patch(state).taps[i];
                tap.enabled = canvas.taps[i].enabled;
                Some(ModFxStudioCommand::SetTap {
                    tap_index: idx,
                    spec: tap,
                })
            } else {
                None
            }
        }
        DelayCanvasIntent::ToggleTapPolarity(idx) => {
            let i = usize::from(idx);
            if i < MODFX_MAX_TAPS {
                let mut tap = active_patch(state).taps[i];
                tap.invert_polarity = canvas.taps[i].invert_polarity;
                Some(ModFxStudioCommand::SetTap {
                    tap_index: idx,
                    spec: tap,
                })
            } else {
                None
            }
        }
        DelayCanvasIntent::MoveTap { tap_index, .. } => {
            let i = usize::from(tap_index);
            if i < MODFX_MAX_TAPS {
                let mut tap = active_patch(state).taps[i];
                tap.enabled = true;
                tap.time_mode = TapTimeMode::Milliseconds;
                tap.delay_ms = canvas.taps[i].delay_ms.clamp(1.0, 2000.0);
                tap.gain_db = canvas.taps[i].gain_db.clamp(-36.0, 0.0);
                Some(ModFxStudioCommand::SetTap {
                    tap_index,
                    spec: tap,
                })
            } else {
                None
            }
        }
        DelayCanvasIntent::SetTapPan { tap_index, .. } => {
            let i = usize::from(tap_index);
            if i < MODFX_MAX_TAPS {
                let mut tap = active_patch(state).taps[i];
                tap.pan = canvas.taps[i].pan.clamp(-1.0, 1.0);
                Some(ModFxStudioCommand::SetTap {
                    tap_index,
                    spec: tap,
                })
            } else {
                None
            }
        }
        DelayCanvasIntent::SetTimeDisplayMode(mode) => {
            let mut patch = active_patch(state).clone();
            for (i, tap) in patch.taps.iter_mut().enumerate() {
                tap.time_mode = match mode {
                    CanvasTimeDisplayMode::TempoSync => TapTimeMode::TempoSync,
                    CanvasTimeDisplayMode::Milliseconds => TapTimeMode::Milliseconds,
                };
                if i < MODFX_CANVAS_TAP_COUNT {
                    tap.delay_ms = canvas.taps[i].delay_ms.clamp(1.0, 2000.0);
                }
            }
            Some(ModFxStudioCommand::ReplaceActivePatch { patch })
        }
        DelayCanvasIntent::ApplyRhythmPreset(preset) => {
            Some(ModFxStudioCommand::ApplyRhythmPattern {
                request: RhythmGridRequest {
                    pattern: canvas_rhythm_to_planner(preset),
                    active_tap_count: 16,
                    bpm: safe_bpm,
                    base_division: PlannerSyncNoteDivision::Eighth,
                    swing_pct: 8.0,
                    stereo_spread: 0.85,
                    gain_slope_db: -8.0,
                },
            })
        }
        DelayCanvasIntent::SetFeedbackLowCutHz(_)
        | DelayCanvasIntent::SetFeedbackHighCutHz(_)
        | DelayCanvasIntent::SetFeedbackResonanceQ(_) => {
            let mut fb = active_patch(state).feedback;
            fb.feedback_low_cut_hz = canvas.feedback_low_cut_hz.clamp(20.0, 19_900.0);
            fb.feedback_high_cut_hz = canvas
                .feedback_high_cut_hz
                .clamp(fb.feedback_low_cut_hz + 10.0, 20_000.0);
            fb.feedback_resonance_q = canvas.feedback_resonance_q.clamp(0.5, 12.0);
            Some(ModFxStudioCommand::SetFeedbackMatrix { feedback: fb })
        }
    };

    if let Some(command) = cmd {
        let _ = apply_mod_fx_command(state, &command);
    }
    sync_views_from_modfx_state(state, canvas, console);
    bridge.compile_and_publish_state(state, safe_bpm, safe_sr, transport_beat_pos)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_mod_console_intent_bridged(
    state: &mut ModFxProjectState,
    canvas: &mut MultiTapDelayCanvasState,
    console: &mut ModFxRoutingConsoleState,
    bridge: &ModFxLockFreeBridge,
    intent: ModConsoleIntent,
    bpm: f64,
    sample_rate: u32,
    transport_beat_pos: f64,
) -> Option<u64> {
    apply_mod_console_intent(console, intent);
    let safe_bpm = if bpm.is_finite() && bpm > 0.0 {
        bpm.clamp(20.0, 300.0)
    } else {
        DEFAULT_MODFX_BPM
    };
    let safe_sr = if sample_rate >= 8_000 {
        sample_rate
    } else {
        DEFAULT_MODFX_SAMPLE_RATE_HZ
    };

    let cmd = match intent {
        ModConsoleIntent::SelectPresetCategory(_) | ModConsoleIntent::StepPreset(_) => {
            let presets = factory_preset_model_patches_24();
            let idx = usize::from(console.preset_index) % presets.len().max(1);
            Some(ModFxStudioCommand::LoadFactoryPresetByIndex { index: idx })
        }
        ModConsoleIntent::ToggleSlotAb => Some(ModFxStudioCommand::SetActiveSlotB {
            active_slot_b: console.active_slot_b,
        }),
        ModConsoleIntent::CopySlotAToB => Some(ModFxStudioCommand::CopySlotAToB),
        ModConsoleIntent::ToggleDryWetLock | ModConsoleIntent::ToggleBypass => None,
        ModConsoleIntent::SetColorMode(_)
        | ModConsoleIntent::SetDriveDb(_)
        | ModConsoleIntent::CycleBbdStages
        | ModConsoleIntent::SetTapeWowDepth(_)
        | ModConsoleIntent::SetTapeFlutterDepth(_)
        | ModConsoleIntent::SetTapeAgeDamping(_) => {
            let mut color = active_patch(state).color;
            color.mode = console_color_to_core(console.color_mode);
            color.drive_db = console.drive_db.clamp(0.0, 24.0);
            color.bbd_stages = console.bbd_stages;
            color.tape_wow_depth = console.tape_wow_depth.clamp(0.0, 1.0);
            color.tape_flutter_depth = console.tape_flutter_depth.clamp(0.0, 1.0);
            color.tape_age_damping = console.tape_age_damping.clamp(0.0, 1.0);
            Some(ModFxStudioCommand::SetAnalogColor { color })
        }
        ModConsoleIntent::SetDiffusionAmount(_) => {
            let mut fb = active_patch(state).feedback;
            fb.diffusion_amount = console.diffusion_amount.clamp(0.0, 1.0);
            Some(ModFxStudioCommand::SetFeedbackMatrix { feedback: fb })
        }
        ModConsoleIntent::SetStereoWidth(_) | ModConsoleIntent::SetDryWetMix(_) => {
            let p = active_patch(state);
            Some(ModFxStudioCommand::SetGlobalMix {
                stereo_width: console.stereo_width.clamp(0.0, 2.0),
                dry_wet_mix: console.dry_wet_mix.clamp(0.0, 1.0),
                output_trim_db: p.output_trim_db,
            })
        }
        ModConsoleIntent::ToggleModStageEnabled(stage)
        | ModConsoleIntent::SetModStageKind { stage, .. }
        | ModConsoleIntent::SetModStageInsertion { stage, .. }
        | ModConsoleIntent::ToggleModStageSync(stage)
        | ModConsoleIntent::SetModStageDepth { stage, .. }
        | ModConsoleIntent::SetModStageFeedback { stage, .. }
        | ModConsoleIntent::CycleModPhaserStages(stage)
        | ModConsoleIntent::ToggleModThruZero(stage) => {
            let idx = usize::from(stage);
            if idx < MODFX_MOD_STAGE_COUNT {
                let ui = console.mod_stages[idx];
                let mut m = active_patch(state).mod_stages[idx];
                m.enabled = ui.enabled;
                m.kind = console_mod_kind_to_core(ui.kind);
                m.insertion = console_mod_ins_to_core(ui.insertion);
                m.tempo_sync = ui.tempo_sync;
                m.rate_hz = ui.rate_hz.clamp(0.05, 12.0);
                m.depth = ui.depth.clamp(0.0, 1.0);
                m.feedback = ui.feedback.clamp(-0.95, 0.95);
                m.stereo_phase_deg = ui.stereo_phase_deg.clamp(0.0, 360.0);
                m.phaser_stages = ui.phaser_stages;
                m.dimension_cross_mix = ui.dimension_cross_mix.clamp(0.0, 1.0);
                m.thru_zero_flange = ui.thru_zero_flange;
                m.mix = ui.mix.clamp(0.0, 1.0);
                Some(ModFxStudioCommand::SetModStage {
                    stage_index: stage,
                    stage: m,
                })
            } else {
                None
            }
        }
        ModConsoleIntent::ToggleDuckingEnabled
        | ModConsoleIntent::ToggleDuckingExternalSidechain
        | ModConsoleIntent::SetDuckingThresholdDb(_)
        | ModConsoleIntent::SetDuckingRatio(_)
        | ModConsoleIntent::SetDuckingMaxDepthDb(_)
        | ModConsoleIntent::SetDuckingAttackMs(_)
        | ModConsoleIntent::SetDuckingReleaseMs(_) => {
            let mut duck = active_patch(state).ducking;
            duck.enabled = console.ducking.enabled;
            duck.use_external_sidechain = console.ducking.use_external_sidechain;
            duck.threshold_db = console.ducking.threshold_db.clamp(-60.0, 0.0);
            duck.ratio = console.ducking.ratio.clamp(1.0, 20.0);
            duck.max_depth_db = -console.ducking.max_depth_db.abs().clamp(0.0, 36.0);
            duck.attack_ms = console.ducking.attack_ms.clamp(0.5, 250.0);
            duck.release_ms = console.ducking.release_ms.clamp(10.0, 2000.0);
            Some(ModFxStudioCommand::SetDucking { ducking: duck })
        }
    };

    if let Some(command) = cmd {
        let _ = apply_mod_fx_command(state, &command);
    }
    sync_views_from_modfx_state(state, canvas, console);
    bridge.compile_and_publish_state(state, safe_bpm, safe_sr, transport_beat_pos)
}
