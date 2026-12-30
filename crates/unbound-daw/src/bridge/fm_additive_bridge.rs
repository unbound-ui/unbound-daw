use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::fm_additive_studio_bridge::{
    apply_factory_preset_to_track, factory_fm_additive_preset_by_index,
    factory_fm_additive_presets, save_track_fm_additive_patch,
};
use unbound_daw_core::fm_additive_synth_model::{
    ADDITIVE_HARMONIC_COUNT, FM_OPERATOR_COUNT, FmAdditiveModelError, FmAdditivePatch,
    FmModulationMode as CoreModMode, MSEG_CHANNEL_COUNT, MSEG_MAX_POINTS,
    MsegLoopMode as CoreLoopMode, MsegPoint as CoreMsegPoint, OperatorFreqMode as CoreFreqMode,
    OperatorWaveform as CoreWaveform, OversampleFactor as CoreOversample,
};
use unbound_daw_core::model::Project;
use unbound_daw_dsp::fm_additive_synth_dsp::{
    FmAdditiveMeterSnapshot, LISSAJOUS_SCOPE_POINTS, OversampleFactor as DspOversample,
};
use unbound_daw_dsp::nodes::fm_additive_studio::FmAdditiveStudioProcessor;

use crate::views::fm_matrix_harmonic_canvas_ui::{
    CanvasModMode, FmCanvasIntent, FmMatrixHarmonicCanvasState, apply_fm_canvas_intent,
};
use crate::views::fm_mseg_operator_console_ui::{
    ConsoleLoopMode, ConsoleModMode, ConsoleMsegPoint, ConsoleOversample, FmConsoleIntent,
    FmMsegOperatorConsoleState, apply_fm_console_intent,
};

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

const HASH_OVERSAMPLE: u64 = fnv1a_64_const(b"oversample");
const HASH_POLYPHONY_LIMIT: u64 = fnv1a_64_const(b"polyphony_limit");
const HASH_MASTER_GAIN_DB: u64 = fnv1a_64_const(b"master_gain_db");
const HASH_ADDITIVE_MIX: u64 = fnv1a_64_const(b"additive_mix");
const HASH_PRISM_AMOUNT: u64 = fnv1a_64_const(b"prism_amount");
const HASH_INHARM: u64 = fnv1a_64_const(b"inharmonicity");
const HASH_FORMANT_SHIFT: u64 = fnv1a_64_const(b"formant_shift_semitones");
const HASH_FORMANT_Q: u64 = fnv1a_64_const(b"formant_q");
const HASH_TILT_DB: u64 = fnv1a_64_const(b"tilt_db_per_oct");
const HASH_ODD_EVEN: u64 = fnv1a_64_const(b"odd_even_balance");
const HASH_OP0_RATIO: u64 = fnv1a_64_const(b"op0_ratio");
const HASH_OP0_FEEDBACK: u64 = fnv1a_64_const(b"op0_feedback");
const HASH_OP1_TO_OP0_DEPTH: u64 = fnv1a_64_const(b"op1_to_op0_depth");

pub struct FmAdditiveLockFreeBridge {
    param_gen: AtomicU64,
    applied_gen: AtomicU64,
    oversample: AtomicU32,
    polyphony_limit: AtomicU32,
    master_gain_db: AtomicU32,
    additive_mix: AtomicU32,
    prism_amount: AtomicU32,
    inharmonicity: AtomicU32,
    formant_shift_semitones: AtomicU32,
    formant_q: AtomicU32,
    tilt_db_per_oct: AtomicU32,
    odd_even_balance: AtomicU32,
    op0_ratio: AtomicU32,
    op0_feedback: AtomicU32,
    op1_to_op0_depth: AtomicU32,
    telemetry_gen: AtomicU64,
    tel_active_voices: AtomicU32,
    tel_peak_l: AtomicU32,
    tel_peak_r: AtomicU32,
    tel_operator_levels: [AtomicU32; FM_OPERATOR_COUNT],
    tel_harmonic_live_amps: [AtomicU32; ADDITIVE_HARMONIC_COUNT],
    tel_lissajous_x: [AtomicU32; LISSAJOUS_SCOPE_POINTS],
    tel_lissajous_y: [AtomicU32; LISSAJOUS_SCOPE_POINTS],
}

impl Default for FmAdditiveLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl FmAdditiveLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        let patch = FmAdditivePatch::default();
        let bridge = Self {
            param_gen: AtomicU64::new(0),
            applied_gen: AtomicU64::new(0),
            oversample: AtomicU32::new(u32::from(patch.oversample.discriminant_u8())),
            polyphony_limit: AtomicU32::new(u32::from(patch.polyphony_limit)),
            master_gain_db: AtomicU32::new(patch.master_gain_db.to_bits()),
            additive_mix: AtomicU32::new(patch.additive.mix_level.to_bits()),
            prism_amount: AtomicU32::new(patch.additive.prism_amount.to_bits()),
            inharmonicity: AtomicU32::new(patch.additive.inharmonicity.to_bits()),
            formant_shift_semitones: AtomicU32::new(
                patch.additive.formant_shift_semitones.to_bits(),
            ),
            formant_q: AtomicU32::new(patch.additive.formant_q.to_bits()),
            tilt_db_per_oct: AtomicU32::new(patch.additive.tilt_db_per_oct.to_bits()),
            odd_even_balance: AtomicU32::new(patch.additive.odd_even_balance.to_bits()),
            op0_ratio: AtomicU32::new(patch.operators[0].ratio.to_bits()),
            op0_feedback: AtomicU32::new(patch.operators[0].self_feedback.to_bits()),
            op1_to_op0_depth: AtomicU32::new(patch.matrix.mod_depths[1][0].to_bits()),
            telemetry_gen: AtomicU64::new(0),
            tel_active_voices: AtomicU32::new(0),
            tel_peak_l: AtomicU32::new(0.0_f32.to_bits()),
            tel_peak_r: AtomicU32::new(0.0_f32.to_bits()),
            tel_operator_levels: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_harmonic_live_amps: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_lissajous_x: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            tel_lissajous_y: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
        };
        let _ = bridge.publish_patch(&patch);
        bridge
    }

    pub fn publish_patch(&self, patch: &FmAdditivePatch) -> u64 {
        let mut clean = patch.clone();
        clean.sanitize();
        self.oversample.store(
            u32::from(clean.oversample.discriminant_u8()),
            Ordering::Relaxed,
        );
        self.polyphony_limit
            .store(u32::from(clean.polyphony_limit), Ordering::Relaxed);
        self.master_gain_db
            .store(clean.master_gain_db.to_bits(), Ordering::Relaxed);
        self.additive_mix
            .store(clean.additive.mix_level.to_bits(), Ordering::Relaxed);
        self.prism_amount
            .store(clean.additive.prism_amount.to_bits(), Ordering::Relaxed);
        self.inharmonicity
            .store(clean.additive.inharmonicity.to_bits(), Ordering::Relaxed);
        self.formant_shift_semitones.store(
            clean.additive.formant_shift_semitones.to_bits(),
            Ordering::Relaxed,
        );
        self.formant_q
            .store(clean.additive.formant_q.to_bits(), Ordering::Relaxed);
        self.tilt_db_per_oct
            .store(clean.additive.tilt_db_per_oct.to_bits(), Ordering::Relaxed);
        self.odd_even_balance
            .store(clean.additive.odd_even_balance.to_bits(), Ordering::Relaxed);
        self.op0_ratio
            .store(clean.operators[0].ratio.to_bits(), Ordering::Relaxed);
        self.op0_feedback.store(
            clean.operators[0].self_feedback.to_bits(),
            Ordering::Relaxed,
        );
        self.op1_to_op0_depth
            .store(clean.matrix.mod_depths[1][0].to_bits(), Ordering::Relaxed);
        self.param_gen.fetch_add(1, Ordering::Release) + 1
    }

    pub fn apply_pending_params_rt(&self, processor: &mut FmAdditiveStudioProcessor) -> bool {
        let latest = self.param_gen.load(Ordering::Acquire);
        let applied = self.applied_gen.load(Ordering::Relaxed);
        if latest == applied {
            return false;
        }
        let _ = processor.set_enum_index_by_hash(
            HASH_OVERSAMPLE,
            self.oversample.load(Ordering::Relaxed) as u16,
        );
        let _ = processor.set_float_param_by_hash(
            HASH_POLYPHONY_LIMIT,
            f64::from(self.polyphony_limit.load(Ordering::Relaxed)),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_MASTER_GAIN_DB,
            f64::from(f32::from_bits(self.master_gain_db.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_ADDITIVE_MIX,
            f64::from(f32::from_bits(self.additive_mix.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_PRISM_AMOUNT,
            f64::from(f32::from_bits(self.prism_amount.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_INHARM,
            f64::from(f32::from_bits(self.inharmonicity.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_FORMANT_SHIFT,
            f64::from(f32::from_bits(
                self.formant_shift_semitones.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_FORMANT_Q,
            f64::from(f32::from_bits(self.formant_q.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_TILT_DB,
            f64::from(f32::from_bits(self.tilt_db_per_oct.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_ODD_EVEN,
            f64::from(f32::from_bits(
                self.odd_even_balance.load(Ordering::Relaxed),
            )),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_OP0_RATIO,
            f64::from(f32::from_bits(self.op0_ratio.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_OP0_FEEDBACK,
            f64::from(f32::from_bits(self.op0_feedback.load(Ordering::Relaxed))),
        );
        let _ = processor.set_float_param_by_hash(
            HASH_OP1_TO_OP0_DEPTH,
            f64::from(f32::from_bits(
                self.op1_to_op0_depth.load(Ordering::Relaxed),
            )),
        );
        self.applied_gen.store(latest, Ordering::Release);
        true
    }

    pub fn push_dsp_telemetry_rt(&self, telemetry: &FmAdditiveMeterSnapshot) {
        self.tel_active_voices
            .store(u32::from(telemetry.active_voices), Ordering::Relaxed);
        self.tel_peak_l
            .store(telemetry.peak_l.to_bits(), Ordering::Relaxed);
        self.tel_peak_r
            .store(telemetry.peak_r.to_bits(), Ordering::Relaxed);
        for (slot, &lvl) in self
            .tel_operator_levels
            .iter()
            .zip(telemetry.operator_levels.iter())
        {
            slot.store(lvl.to_bits(), Ordering::Relaxed);
        }
        for (slot, &amp) in self
            .tel_harmonic_live_amps
            .iter()
            .zip(telemetry.harmonic_live_amps.iter())
        {
            slot.store(amp.to_bits(), Ordering::Relaxed);
        }
        for (slot, &x) in self
            .tel_lissajous_x
            .iter()
            .zip(telemetry.lissajous_x.iter())
        {
            slot.store(x.to_bits(), Ordering::Relaxed);
        }
        for (slot, &y) in self
            .tel_lissajous_y
            .iter()
            .zip(telemetry.lissajous_y.iter())
        {
            slot.store(y.to_bits(), Ordering::Relaxed);
        }
        self.telemetry_gen.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_generation(&self) -> u64 {
        self.telemetry_gen.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn pull_ui_telemetry(&self) -> FmAdditiveMeterSnapshot {
        let _ = self.telemetry_gen.load(Ordering::Acquire);
        let mut operator_levels = [0.0_f32; FM_OPERATOR_COUNT];
        for (dst, src) in operator_levels
            .iter_mut()
            .zip(self.tel_operator_levels.iter())
        {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        let mut harmonic_live_amps = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
        for (dst, src) in harmonic_live_amps
            .iter_mut()
            .zip(self.tel_harmonic_live_amps.iter())
        {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        let mut lissajous_x = [0.0_f32; LISSAJOUS_SCOPE_POINTS];
        for (dst, src) in lissajous_x.iter_mut().zip(self.tel_lissajous_x.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        let mut lissajous_y = [0.0_f32; LISSAJOUS_SCOPE_POINTS];
        for (dst, src) in lissajous_y.iter_mut().zip(self.tel_lissajous_y.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        FmAdditiveMeterSnapshot {
            active_voices: self.tel_active_voices.load(Ordering::Relaxed).min(255) as u8,
            peak_l: f32::from_bits(self.tel_peak_l.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.tel_peak_r.load(Ordering::Relaxed)),
            operator_levels,
            harmonic_live_amps,
            lissajous_x,
            lissajous_y,
        }
    }
}

pub fn sync_views_from_core_patch(
    core_patch: &FmAdditivePatch,
    canvas: &mut FmMatrixHarmonicCanvasState,
    console: &mut FmMsegOperatorConsoleState,
) {
    let mut clean = core_patch.clone();
    clean.sanitize();

    for idx in 0..FM_OPERATOR_COUNT {
        let op = clean.operators[idx];
        canvas.operator_enabled[idx] = op.enabled;
        canvas.operator_modes[idx] = core_mod_to_canvas(op.mod_mode);
        canvas.operator_levels[idx] = op.output_level.clamp(0.0, 1.0);
    }
    canvas.mod_depths = clean.matrix.mod_depths;
    canvas.carrier_mix = clean.matrix.carrier_mix;
    canvas.harmonic_amplitudes = clean.additive.amplitudes;
    canvas.prism_amount = clean.additive.prism_amount;
    canvas.formant_shift_semitones = clean.additive.formant_shift_semitones;
    canvas.formant_q = clean.additive.formant_q;

    let sel = (canvas.selected_operator as usize).min(FM_OPERATOR_COUNT - 1);
    let sel_op = clean.operators[sel];
    console.operator.operator_index = sel as u8;
    console.operator.enabled = sel_op.enabled;
    console.operator.waveform_index = sel_op.waveform.discriminant_u8();
    console.operator.mod_mode = core_mod_to_console(sel_op.mod_mode);
    console.operator.fixed_freq_mode = matches!(sel_op.freq_mode, CoreFreqMode::FixedHz);
    console.operator.ratio = sel_op.ratio;
    console.operator.fixed_hz = sel_op.fixed_hz;
    console.operator.detune_cents = sel_op.detune_cents;
    console.operator.self_feedback = sel_op.self_feedback;
    console.operator.feedback_damping = ((sel_op.feedback_damping - 0.5) / 2.0).clamp(0.0, 1.0);
    console.operator.velocity_sensitivity = sel_op.velocity_sensitivity;
    console.operator.key_tracking = sel_op.key_tracking;

    for ch_idx in 0..MSEG_CHANNEL_COUNT {
        let src = &clean.mseg_channels[ch_idx];
        let dst = &mut console.mseg_channels[ch_idx];
        dst.enabled = src.enabled;
        dst.loop_mode = core_loop_to_console(src.loop_mode);
        dst.tempo_sync = src.tempo_sync;
        dst.point_count = src.point_count;
        dst.loop_start_idx = src.loop_start_idx;
        dst.loop_end_idx = src.loop_end_idx;
        dst.release_idx = src.release_idx;
        dst.depth = src.depth;
        for pt_idx in 0..MSEG_MAX_POINTS {
            dst.points[pt_idx] = ConsoleMsegPoint {
                time_sec: src.points[pt_idx].time_sec,
                level: src.points[pt_idx].level,
                tension: src.points[pt_idx].tension,
            };
        }
    }

    console.morph_position = clean.morph_position;
    console.oversample = core_oversample_to_console(clean.oversample);
    if let Some(pos) = factory_fm_additive_presets()
        .iter()
        .position(|p| p.patch_id == clean.patch_id)
    {
        console.preset_index = pos as u8;
        console.preset_category_index = (pos / 4) as u8;
    }
}

pub fn feed_telemetry_to_canvas_view(
    telemetry: &FmAdditiveMeterSnapshot,
    canvas: &mut FmMatrixHarmonicCanvasState,
) {
    canvas.active_voices = telemetry.active_voices;
    canvas.peak_db_l = linear_peak_to_db(telemetry.peak_l);
    canvas.peak_db_r = linear_peak_to_db(telemetry.peak_r);
    for idx in 0..FM_OPERATOR_COUNT {
        let v = telemetry.operator_levels[idx];
        canvas.operator_levels[idx] = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    for idx in 0..ADDITIVE_HARMONIC_COUNT {
        let v = telemetry.harmonic_live_amps[idx];
        canvas.harmonic_live_amps[idx] = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    for idx in 0..LISSAJOUS_SCOPE_POINTS {
        let x = telemetry.lissajous_x[idx];
        let y = telemetry.lissajous_y[idx];
        canvas.lissajous_x[idx] = if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        canvas.lissajous_y[idx] = if y.is_finite() {
            y.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }
}

pub fn load_factory_preset_bridged(
    project: &mut Project,
    track_id: u64,
    preset_id: &str,
    core_patch: &mut FmAdditivePatch,
    canvas: &mut FmMatrixHarmonicCanvasState,
    console: &mut FmMsegOperatorConsoleState,
    bridge: &FmAdditiveLockFreeBridge,
) -> Result<FmAdditivePatch, FmAdditiveModelError> {
    let loaded = apply_factory_preset_to_track(project, track_id, preset_id)?;
    *core_patch = loaded.clone();
    sync_views_from_core_patch(core_patch, canvas, console);
    let _ = bridge.publish_patch(core_patch);
    Ok(loaded)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_canvas_intent_bridged(
    project: &mut Project,
    track_id: u64,
    core_patch: &mut FmAdditivePatch,
    canvas: &mut FmMatrixHarmonicCanvasState,
    console: &mut FmMsegOperatorConsoleState,
    bridge: &FmAdditiveLockFreeBridge,
    intent: FmCanvasIntent,
) -> Result<u64, FmAdditiveModelError> {
    apply_fm_canvas_intent(canvas, intent);
    for idx in 0..FM_OPERATOR_COUNT {
        core_patch.operators[idx].mod_mode = canvas_mod_to_core(canvas.operator_modes[idx]);
    }
    core_patch.matrix.mod_depths = canvas.mod_depths;
    core_patch.matrix.carrier_mix = canvas.carrier_mix;
    core_patch.additive.amplitudes = canvas.harmonic_amplitudes;
    core_patch.additive.prism_amount = canvas.prism_amount;
    core_patch.additive.formant_shift_semitones = canvas.formant_shift_semitones;
    core_patch.sanitize();
    sync_views_from_core_patch(core_patch, canvas, console);
    let _ = bridge.publish_patch(core_patch);
    save_track_fm_additive_patch(project, track_id, core_patch)
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_console_intent_bridged(
    project: &mut Project,
    track_id: u64,
    core_patch: &mut FmAdditivePatch,
    canvas: &mut FmMatrixHarmonicCanvasState,
    console: &mut FmMsegOperatorConsoleState,
    bridge: &FmAdditiveLockFreeBridge,
    intent: FmConsoleIntent,
) -> Result<u64, FmAdditiveModelError> {
    apply_fm_console_intent(console, intent);
    match intent {
        FmConsoleIntent::SelectPresetCategory(_) | FmConsoleIntent::StepPreset(_) => {
            let preset = factory_fm_additive_preset_by_index(usize::from(console.preset_index));
            *core_patch = preset;
            sync_views_from_core_patch(core_patch, canvas, console);
            let _ = bridge.publish_patch(core_patch);
            return save_track_fm_additive_patch(project, track_id, core_patch);
        }
        _ => {}
    }

    let sel = (console.operator.operator_index as usize).min(FM_OPERATOR_COUNT - 1);
    let op = &mut core_patch.operators[sel];
    op.enabled = console.operator.enabled;
    op.waveform = waveform_from_index(console.operator.waveform_index);
    op.mod_mode = console_mod_to_core(console.operator.mod_mode);
    op.freq_mode = if console.operator.fixed_freq_mode {
        CoreFreqMode::FixedHz
    } else {
        CoreFreqMode::Ratio
    };
    op.ratio = console.operator.ratio;
    op.fixed_hz = console.operator.fixed_hz;
    op.detune_cents = console.operator.detune_cents;
    op.self_feedback = console.operator.self_feedback;
    op.feedback_damping = (0.5 + console.operator.feedback_damping * 2.0).clamp(0.5, 2.5);
    op.velocity_sensitivity = console.operator.velocity_sensitivity;
    op.key_tracking = console.operator.key_tracking;

    let ch_idx = (console.active_mseg_channel as usize).min(MSEG_CHANNEL_COUNT - 1);
    let src_ch = &console.mseg_channels[ch_idx];
    let dst_ch = &mut core_patch.mseg_channels[ch_idx];
    dst_ch.enabled = src_ch.enabled;
    dst_ch.loop_mode = console_loop_to_core(src_ch.loop_mode);
    dst_ch.tempo_sync = src_ch.tempo_sync;
    dst_ch.point_count = src_ch.point_count;
    dst_ch.loop_start_idx = src_ch.loop_start_idx;
    dst_ch.loop_end_idx = src_ch.loop_end_idx;
    dst_ch.release_idx = src_ch.release_idx;
    dst_ch.depth = src_ch.depth;
    for pt_idx in 0..MSEG_MAX_POINTS {
        dst_ch.points[pt_idx] = CoreMsegPoint {
            time_sec: src_ch.points[pt_idx].time_sec,
            level: src_ch.points[pt_idx].level,
            tension: src_ch.points[pt_idx].tension,
        };
    }

    core_patch.morph_position = console.morph_position;
    core_patch.oversample = console_oversample_to_core(console.oversample);
    core_patch.sanitize();
    sync_views_from_core_patch(core_patch, canvas, console);
    let _ = bridge.publish_patch(core_patch);
    save_track_fm_additive_patch(project, track_id, core_patch)
}

pub const fn dsp_oversample_from_core(v: CoreOversample) -> DspOversample {
    match v {
        CoreOversample::X1 => DspOversample::X1,
        CoreOversample::X2 => DspOversample::X2,
        CoreOversample::X4 => DspOversample::X4,
    }
}

fn linear_peak_to_db(peak: f32) -> f32 {
    if !peak.is_finite() || peak <= 1e-5 {
        return -96.0;
    }
    (20.0 * peak.log10()).clamp(-96.0, 12.0)
}

const fn core_mod_to_canvas(v: CoreModMode) -> CanvasModMode {
    match v {
        CoreModMode::PhaseMod => CanvasModMode::PhaseMod,
        CoreModMode::ThruZeroLinearFm => CanvasModMode::ThruZeroLinearFm,
        CoreModMode::RingMod => CanvasModMode::RingMod,
    }
}

const fn canvas_mod_to_core(v: CanvasModMode) -> CoreModMode {
    match v {
        CanvasModMode::PhaseMod => CoreModMode::PhaseMod,
        CanvasModMode::ThruZeroLinearFm => CoreModMode::ThruZeroLinearFm,
        CanvasModMode::RingMod => CoreModMode::RingMod,
    }
}

const fn core_mod_to_console(v: CoreModMode) -> ConsoleModMode {
    match v {
        CoreModMode::PhaseMod => ConsoleModMode::PhaseMod,
        CoreModMode::ThruZeroLinearFm => ConsoleModMode::ThruZeroLinearFm,
        CoreModMode::RingMod => ConsoleModMode::RingMod,
    }
}

const fn console_mod_to_core(v: ConsoleModMode) -> CoreModMode {
    match v {
        ConsoleModMode::PhaseMod => CoreModMode::PhaseMod,
        ConsoleModMode::ThruZeroLinearFm => CoreModMode::ThruZeroLinearFm,
        ConsoleModMode::RingMod => CoreModMode::RingMod,
    }
}

const fn core_loop_to_console(v: CoreLoopMode) -> ConsoleLoopMode {
    match v {
        CoreLoopMode::OneShot => ConsoleLoopMode::OneShot,
        CoreLoopMode::SustainLoop => ConsoleLoopMode::SustainLoop,
        CoreLoopMode::FreeLoop => ConsoleLoopMode::FreeLoop,
    }
}

const fn console_loop_to_core(v: ConsoleLoopMode) -> CoreLoopMode {
    match v {
        ConsoleLoopMode::OneShot => CoreLoopMode::OneShot,
        ConsoleLoopMode::SustainLoop => CoreLoopMode::SustainLoop,
        ConsoleLoopMode::FreeLoop => CoreLoopMode::FreeLoop,
    }
}

const fn core_oversample_to_console(v: CoreOversample) -> ConsoleOversample {
    match v {
        CoreOversample::X1 => ConsoleOversample::X1,
        CoreOversample::X2 => ConsoleOversample::X2,
        CoreOversample::X4 => ConsoleOversample::X4,
    }
}

const fn console_oversample_to_core(v: ConsoleOversample) -> CoreOversample {
    match v {
        ConsoleOversample::X1 => CoreOversample::X1,
        ConsoleOversample::X2 => CoreOversample::X2,
        ConsoleOversample::X4 => CoreOversample::X4,
    }
}

const fn waveform_from_index(idx: u8) -> CoreWaveform {
    match idx % 8 {
        0 => CoreWaveform::Sine,
        1 => CoreWaveform::BandlimitedSaw,
        2 => CoreWaveform::BandlimitedSquare,
        3 => CoreWaveform::Triangle,
        4 => CoreWaveform::HalfSine,
        5 => CoreWaveform::AbsSine,
        6 => CoreWaveform::EvenHarmonicSine,
        _ => CoreWaveform::OddHarmonicPulse,
    }
}
