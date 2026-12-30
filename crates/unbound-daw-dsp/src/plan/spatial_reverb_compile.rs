use std::f64::consts::FRAC_PI_2;

use unbound_daw_core::convolution_reverb_studio::{
    ConvolutionReverbProjectState, ReverbSendModParams,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::spatial_reverb_model::{
    EarlyReflectionSpec as CoreEarlySpec, FdnTailSpec as CoreTailSpec, SpatialReverbProjectState,
    load_project_spatial_or_conv_reverb, sync_room_geometry_to_conv_spec,
    synthesize_conv_ir_and_iso3382, synthesize_spatial_reverb_ir_package,
};
use unbound_daw_core::spatial_room_ir_synthesizer::UniformIrPartitionSet as CorePartitionSet;
use unbound_daw_core::timebase::SampleRate;

use crate::hybrid_spatial_reverb_dsp::{
    DEFAULT_CROSSFADE_FRAMES, EarlyReflectionSpec as DspEarlySpec, FdnTailSpec as DspTailSpec,
    HybridReverbTelemetry, HybridSpatialReverbEngine,
    UniformIrPartitionSet as DspUniformIrPartitionSet,
};
use crate::partitioned_ir_reverb_dsp::{
    PartitionedIrReverbEngine, PreparedIrPartitionSet, ReverbTelemetrySnapshot,
};
use crate::{BLOCK_FRAMES, RenderSeed};

pub const MAX_SPATIAL_REVERB_IR_PARTITIONS: usize = 256;
pub const DEFAULT_MODE_CROSSFADE_FRAMES: usize = 256;
pub const DEFAULT_CONV_MAX_IR_SECONDS: f32 = 3.0;
pub const DEFAULT_CONV_SYNTH_DURATION_S: f64 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpatialReverbEngineMode {
    #[default]
    HybridSpatialRoom,
    TrueStereoConvIr,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialReverbRtParams {
    pub pre_delay_ms: f64,
    pub early_level_db: f64,
    pub rt60_low_s: f64,
    pub rt60_mid_s: f64,
    pub rt60_high_s: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub diffusion_pct: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_cents: f64,
    pub late_level_db: f64,
    pub stereo_width_pct: f64,
    pub dry_wet_pct: f64,
    pub engine_mode: SpatialReverbEngineMode,
    pub conv_mod_rate_hz: f64,
    pub conv_mod_depth_cents: f64,
    pub conv_shimmer_mix_pct: f64,
    pub conv_shimmer_semitones: i8,
    pub conv_ducking_threshold_db: f64,
    pub conv_ducking_depth_db: f64,
    pub conv_ducking_release_ms: f64,
    pub conv_dry_wet_pct: f64,
}

impl SpatialReverbRtParams {
    pub fn from_core(early: &CoreEarlySpec, tail: &CoreTailSpec) -> Self {
        Self {
            pre_delay_ms: early.pre_delay_ms,
            early_level_db: early.early_level_db,
            rt60_low_s: tail.rt60_low_s,
            rt60_mid_s: tail.rt60_mid_s,
            rt60_high_s: tail.rt60_high_s,
            low_crossover_hz: tail.low_crossover_hz,
            high_crossover_hz: tail.high_crossover_hz,
            diffusion_pct: tail.diffusion_pct,
            mod_rate_hz: tail.mod_rate_hz,
            mod_depth_cents: tail.mod_depth_cents,
            late_level_db: tail.late_level_db,
            stereo_width_pct: tail.stereo_width_pct,
            dry_wet_pct: tail.dry_wet_pct,
            engine_mode: SpatialReverbEngineMode::HybridSpatialRoom,
            conv_mod_rate_hz: tail.mod_rate_hz.clamp(0.0, 10.0),
            conv_mod_depth_cents: tail.mod_depth_cents.clamp(0.0, 50.0),
            conv_shimmer_mix_pct: 0.0,
            conv_shimmer_semitones: 12,
            conv_ducking_threshold_db: -24.0,
            conv_ducking_depth_db: 0.0,
            conv_ducking_release_ms: 180.0,
            conv_dry_wet_pct: tail.dry_wet_pct.clamp(0.0, 100.0),
        }
    }

    pub fn from_core_with_conv(
        early: &CoreEarlySpec,
        tail: &CoreTailSpec,
        engine_mode: SpatialReverbEngineMode,
        conv_mod: &ReverbSendModParams,
    ) -> Self {
        let mut params = Self::from_core(early, tail);
        params.engine_mode = engine_mode;
        params.conv_mod_rate_hz = conv_mod.mod_rate_hz;
        params.conv_mod_depth_cents = conv_mod.mod_depth_cents;
        params.conv_shimmer_mix_pct = conv_mod.shimmer_mix_pct;
        params.conv_shimmer_semitones = conv_mod.shimmer_semitones;
        params.conv_ducking_threshold_db = conv_mod.ducking_threshold_db;
        params.conv_ducking_depth_db = conv_mod.ducking_depth_db;
        params.conv_ducking_release_ms = conv_mod.ducking_release_ms;
        params.conv_dry_wet_pct = conv_mod.dry_wet_pct;
        params
    }

    pub fn to_dsp_specs(self) -> (DspEarlySpec, DspTailSpec) {
        let early = DspEarlySpec {
            max_order: 4,
            early_window_ms: 160.0,
            pre_delay_ms: self.pre_delay_ms,
            air_absorption_scale: 1.0,
            early_level_db: self.early_level_db,
        };
        let tail = DspTailSpec {
            rt60_low_s: self.rt60_low_s,
            rt60_mid_s: self.rt60_mid_s,
            rt60_high_s: self.rt60_high_s,
            low_crossover_hz: self.low_crossover_hz,
            high_crossover_hz: self.high_crossover_hz,
            diffusion_pct: self.diffusion_pct,
            mod_rate_hz: self.mod_rate_hz,
            mod_depth_cents: self.mod_depth_cents,
            late_level_db: self.late_level_db,
            stereo_width_pct: self.stereo_width_pct,
            dry_wet_pct: self.dry_wet_pct,
        };
        (early, tail)
    }

    pub fn to_conv_mod_params(self) -> ReverbSendModParams {
        ReverbSendModParams {
            mod_rate_hz: self.conv_mod_rate_hz,
            mod_depth_cents: self.conv_mod_depth_cents,
            shimmer_mix_pct: self.conv_shimmer_mix_pct,
            shimmer_semitones: self.conv_shimmer_semitones,
            ducking_threshold_db: self.conv_ducking_threshold_db,
            ducking_depth_db: self.conv_ducking_depth_db,
            ducking_release_ms: self.conv_ducking_release_ms,
            dry_wet_pct: self.conv_dry_wet_pct,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialReverbDspTelemetry {
    pub active: bool,
    pub engine_mode: SpatialReverbEngineMode,
    pub mode_crossfade_norm: f32,
    pub early_rms_db: f32,
    pub late_rms_db: f32,
    pub wet_peak_l_db: f32,
    pub wet_peak_r_db: f32,
    pub crossfade_progress: f32,
    pub active_partitions: u16,
    pub effective_rt60_mid_s: f32,
    pub total_frames_processed: u64,
    pub conv_active: bool,
    pub conv_ir_frames: u32,
    pub conv_ducking_gr_db: f32,
    pub conv_cpu_load_pct: f32,
}

impl SpatialReverbDspTelemetry {
    pub const fn initial() -> Self {
        Self {
            active: false,
            engine_mode: SpatialReverbEngineMode::HybridSpatialRoom,
            mode_crossfade_norm: 1.0,
            early_rms_db: -120.0,
            late_rms_db: -120.0,
            wet_peak_l_db: -120.0,
            wet_peak_r_db: -120.0,
            crossfade_progress: 1.0,
            active_partitions: 0,
            effective_rt60_mid_s: 1.8,
            total_frames_processed: 0,
            conv_active: false,
            conv_ir_frames: 0,
            conv_ducking_gr_db: 0.0,
            conv_cpu_load_pct: 0.0,
        }
    }
}

impl Default for SpatialReverbDspTelemetry {
    fn default() -> Self {
        Self::initial()
    }
}

pub fn map_core_early_to_dsp(early: &CoreEarlySpec) -> DspEarlySpec {
    DspEarlySpec {
        max_order: early.max_order,
        early_window_ms: early.early_window_ms,
        pre_delay_ms: early.pre_delay_ms,
        air_absorption_scale: early.air_absorption_scale,
        early_level_db: early.early_level_db,
    }
}

pub fn map_core_tail_to_dsp(tail: &CoreTailSpec) -> DspTailSpec {
    DspTailSpec {
        rt60_low_s: tail.rt60_low_s,
        rt60_mid_s: tail.rt60_mid_s,
        rt60_high_s: tail.rt60_high_s,
        low_crossover_hz: tail.low_crossover_hz,
        high_crossover_hz: tail.high_crossover_hz,
        diffusion_pct: tail.diffusion_pct,
        mod_rate_hz: tail.mod_rate_hz,
        mod_depth_cents: tail.mod_depth_cents,
        late_level_db: tail.late_level_db,
        stereo_width_pct: tail.stereo_width_pct,
        dry_wet_pct: tail.dry_wet_pct,
    }
}

pub fn map_core_partitions_to_dsp(core: &CorePartitionSet) -> DspUniformIrPartitionSet {
    DspUniformIrPartitionSet {
        sample_rate: core.sample_rate,
        block_size: core.block_size,
        fft_size: core.fft_size,
        partition_count: core.partition_count,
        bins_l_re: core.bins_l_re.clone(),
        bins_l_im: core.bins_l_im.clone(),
        bins_r_re: core.bins_r_re.clone(),
        bins_r_im: core.bins_r_im.clone(),
    }
}

#[derive(Debug, Clone)]
pub struct CompiledSpatialReverbState {
    pub active: bool,
    engine: Option<Box<HybridSpatialReverbEngine>>,
    conv_engine: Option<Box<PartitionedIrReverbEngine>>,
    active_mode: SpatialReverbEngineMode,
    target_mode: SpatialReverbEngineMode,
    mode_xfade_pos: usize,
    mode_xfade_len: usize,
    scratch_in_l: [f32; BLOCK_FRAMES],
    scratch_in_r: [f32; BLOCK_FRAMES],
    scratch_out_l: [f32; BLOCK_FRAMES],
    scratch_out_r: [f32; BLOCK_FRAMES],
    scratch_conv_out_l: [f32; BLOCK_FRAMES],
    scratch_conv_out_r: [f32; BLOCK_FRAMES],
    total_frames_processed: u64,
    last_early: DspEarlySpec,
    last_tail: DspTailSpec,
}

impl CompiledSpatialReverbState {
    pub fn inactive() -> Self {
        Self {
            active: false,
            engine: None,
            conv_engine: None,
            active_mode: SpatialReverbEngineMode::HybridSpatialRoom,
            target_mode: SpatialReverbEngineMode::HybridSpatialRoom,
            mode_xfade_pos: 0,
            mode_xfade_len: 0,
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
            scratch_conv_out_l: [0.0; BLOCK_FRAMES],
            scratch_conv_out_r: [0.0; BLOCK_FRAMES],
            total_frames_processed: 0,
            last_early: DspEarlySpec::default(),
            last_tail: DspTailSpec::default(),
        }
    }

    pub fn compile(project: &Project, sample_rate: SampleRate, seed: RenderSeed) -> Self {
        let Ok(Some(dual)) = load_project_spatial_or_conv_reverb(project) else {
            return Self::inactive();
        };
        let initial_mode = if dual.primary_conv_mode {
            SpatialReverbEngineMode::TrueStereoConvIr
        } else {
            SpatialReverbEngineMode::HybridSpatialRoom
        };
        Self::compile_from_dual_state(
            &dual.spatial,
            &dual.conv,
            initial_mode,
            sample_rate.get(),
            seed,
        )
    }

    pub fn compile_from_state(
        state: &SpatialReverbProjectState,
        sample_rate_hz: u32,
        seed: RenderSeed,
    ) -> Self {
        let mut conv = ConvolutionReverbProjectState::default_concert_hall();
        conv.room = sync_room_geometry_to_conv_spec(state);
        conv.sculpt.pre_delay_ms = state.early.pre_delay_ms;
        conv.modulation.dry_wet_pct = state.tail.dry_wet_pct;
        conv.modulation.mod_rate_hz = state.tail.mod_rate_hz;
        conv.modulation.mod_depth_cents = state.tail.mod_depth_cents;
        let _ = conv.validate_and_clamp();
        Self::compile_from_dual_state(
            state,
            &conv,
            SpatialReverbEngineMode::HybridSpatialRoom,
            sample_rate_hz,
            seed,
        )
    }

    pub fn compile_from_dual_state(
        state: &SpatialReverbProjectState,
        conv_state: &ConvolutionReverbProjectState,
        initial_mode: SpatialReverbEngineMode,
        sample_rate_hz: u32,
        seed: RenderSeed,
    ) -> Self {
        let hybrid_engine = build_hybrid_engine(state, sample_rate_hz, seed).map(Box::new);
        let conv_engine = build_conv_engine(conv_state, sample_rate_hz).map(Box::new);

        if hybrid_engine.is_none() && conv_engine.is_none() {
            return Self::inactive();
        }

        let resolved_mode = match initial_mode {
            SpatialReverbEngineMode::TrueStereoConvIr if conv_engine.is_some() => {
                SpatialReverbEngineMode::TrueStereoConvIr
            }
            SpatialReverbEngineMode::HybridSpatialRoom if hybrid_engine.is_some() => {
                SpatialReverbEngineMode::HybridSpatialRoom
            }
            _ if hybrid_engine.is_some() => SpatialReverbEngineMode::HybridSpatialRoom,
            _ => SpatialReverbEngineMode::TrueStereoConvIr,
        };

        let dsp_early = map_core_early_to_dsp(&state.early);
        let dsp_tail = map_core_tail_to_dsp(&state.tail);

        Self {
            active: true,
            engine: hybrid_engine,
            conv_engine,
            active_mode: resolved_mode,
            target_mode: resolved_mode,
            mode_xfade_pos: 0,
            mode_xfade_len: 0,
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
            scratch_conv_out_l: [0.0; BLOCK_FRAMES],
            scratch_conv_out_r: [0.0; BLOCK_FRAMES],
            total_frames_processed: 0,
            last_early: dsp_early,
            last_tail: dsp_tail,
        }
    }

    pub const fn active_mode(&self) -> SpatialReverbEngineMode {
        self.active_mode
    }

    pub const fn target_mode(&self) -> SpatialReverbEngineMode {
        self.target_mode
    }

    pub const fn has_conv_engine(&self) -> bool {
        self.conv_engine.is_some()
    }

    pub fn request_engine_mode(&mut self, mode: SpatialReverbEngineMode, crossfade_frames: usize) {
        let supported = match mode {
            SpatialReverbEngineMode::HybridSpatialRoom => self.engine.is_some(),
            SpatialReverbEngineMode::TrueStereoConvIr => self.conv_engine.is_some(),
        };
        if !supported {
            return;
        }
        if mode == self.target_mode {
            return;
        }
        if crossfade_frames == 0 {
            self.active_mode = mode;
            self.target_mode = mode;
            self.mode_xfade_pos = 0;
            self.mode_xfade_len = 0;
        } else {
            self.target_mode = mode;
            self.mode_xfade_pos = 0;
            self.mode_xfade_len = crossfade_frames;
        }
    }

    pub fn update_rt_params(&mut self, params: SpatialReverbRtParams) {
        let (mut early, tail) = params.to_dsp_specs();
        early.max_order = self.last_early.max_order;
        early.early_window_ms = self.last_early.early_window_ms;
        early.air_absorption_scale = self.last_early.air_absorption_scale;
        self.last_early = early;
        self.last_tail = tail;
        if let Some(engine) = &mut self.engine {
            engine.update_tail_params(&self.last_early, &self.last_tail);
        }
        if let Some(conv) = &mut self.conv_engine {
            let conv_mod = params.to_conv_mod_params();
            conv.set_mod_params(&conv_mod);
        }
        self.request_engine_mode(params.engine_mode, DEFAULT_MODE_CROSSFADE_FRAMES);
    }

    pub fn stage_partition_set(
        &mut self,
        next: &DspUniformIrPartitionSet,
        crossfade_frames: usize,
    ) {
        if let Some(engine) = &mut self.engine {
            let frames = if crossfade_frames == 0 {
                DEFAULT_CROSSFADE_FRAMES
            } else {
                crossfade_frames
            };
            let _ = engine.stage_partition_set(next, frames);
        }
    }

    pub fn stage_conv_ir(&mut self, next_ir: PreparedIrPartitionSet, crossfade_ms: f32) -> bool {
        if let Some(conv) = &mut self.conv_engine {
            conv.try_stage_next_ir(next_ir, crossfade_ms).is_ok()
        } else {
            false
        }
    }

    pub fn telemetry_snapshot(&self) -> HybridReverbTelemetry {
        match &self.engine {
            Some(engine) => engine.telemetry_snapshot(),
            None => HybridReverbTelemetry {
                early_rms_db: -120.0,
                late_rms_db: -120.0,
                wet_peak_l_db: -120.0,
                wet_peak_r_db: -120.0,
                crossfade_progress: 1.0,
                active_partitions: 0,
                effective_rt60_mid_s: 1.8,
            },
        }
    }

    pub fn conv_telemetry_snapshot(&self) -> ReverbTelemetrySnapshot {
        match &self.conv_engine {
            Some(conv) => conv.telemetry_snapshot(),
            None => ReverbTelemetrySnapshot::default(),
        }
    }

    pub fn dsp_telemetry(&self) -> SpatialReverbDspTelemetry {
        if !self.active {
            return SpatialReverbDspTelemetry::initial();
        }
        let hybrid_raw = self.telemetry_snapshot();
        let conv_raw = self.conv_telemetry_snapshot();
        let conv_active = self.conv_engine.is_some();
        let mode_crossfade_norm = if self.mode_xfade_len > 0 && self.active_mode != self.target_mode
        {
            (self.mode_xfade_pos as f32 / self.mode_xfade_len as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (wet_peak_l_db, wet_peak_r_db, crossfade_progress) = match self.target_mode {
            SpatialReverbEngineMode::HybridSpatialRoom => (
                sanitize_f32_db(hybrid_raw.wet_peak_l_db),
                sanitize_f32_db(hybrid_raw.wet_peak_r_db),
                if hybrid_raw.crossfade_progress.is_finite() {
                    hybrid_raw.crossfade_progress.clamp(0.0, 1.0)
                } else {
                    1.0
                },
            ),
            SpatialReverbEngineMode::TrueStereoConvIr => (
                sanitize_f32_db(conv_raw.wet_peak_l_db),
                sanitize_f32_db(conv_raw.wet_peak_r_db),
                if conv_raw.active_crossfade_norm.is_finite() {
                    (1.0 - conv_raw.active_crossfade_norm).clamp(0.0, 1.0)
                } else {
                    1.0
                },
            ),
        };

        SpatialReverbDspTelemetry {
            active: self.active,
            engine_mode: self.target_mode,
            mode_crossfade_norm,
            early_rms_db: sanitize_f32_db(hybrid_raw.early_rms_db),
            late_rms_db: sanitize_f32_db(hybrid_raw.late_rms_db),
            wet_peak_l_db,
            wet_peak_r_db,
            crossfade_progress,
            active_partitions: hybrid_raw.active_partitions.min(usize::from(u16::MAX)) as u16,
            effective_rt60_mid_s: if hybrid_raw.effective_rt60_mid_s.is_finite() {
                hybrid_raw.effective_rt60_mid_s.clamp(0.15, 25.0)
            } else {
                1.8
            },
            total_frames_processed: self.total_frames_processed,
            conv_active,
            conv_ir_frames: conv_raw.active_ir_frames.min(u32::MAX as usize) as u32,
            conv_ducking_gr_db: if conv_raw.ducking_gain_reduction_db.is_finite() {
                conv_raw.ducking_gain_reduction_db.clamp(0.0, 48.0)
            } else {
                0.0
            },
            conv_cpu_load_pct: if conv_raw.cpu_load_pct.is_finite() {
                conv_raw.cpu_load_pct.clamp(0.0, 100.0)
            } else {
                0.0
            },
        }
    }

    pub fn all_internal_states_denormal_free(&self) -> bool {
        match &self.engine {
            Some(engine) => engine.all_internal_states_denormal_free(),
            None => true,
        }
    }

    pub fn process_master_block(
        &mut self,
        master_l: &mut [f64; BLOCK_FRAMES],
        master_r: &mut [f64; BLOCK_FRAMES],
    ) {
        if !self.active {
            return;
        }
        for i in 0..BLOCK_FRAMES {
            self.scratch_in_l[i] = if master_l[i].is_finite() {
                master_l[i] as f32
            } else {
                0.0
            };
            self.scratch_in_r[i] = if master_r[i].is_finite() {
                master_r[i] as f32
            } else {
                0.0
            };
        }

        let is_crossfading = self.active_mode != self.target_mode && self.mode_xfade_len > 0;
        if is_crossfading {
            if let Some(engine) = &mut self.engine {
                engine.process_block(
                    &self.scratch_in_l,
                    &self.scratch_in_r,
                    &mut self.scratch_out_l,
                    &mut self.scratch_out_r,
                );
            } else {
                self.scratch_out_l.copy_from_slice(&self.scratch_in_l);
                self.scratch_out_r.copy_from_slice(&self.scratch_in_r);
            }

            if let Some(conv) = &mut self.conv_engine {
                conv.process_block(
                    &self.scratch_in_l,
                    &self.scratch_in_r,
                    &mut self.scratch_conv_out_l,
                    &mut self.scratch_conv_out_r,
                );
            } else {
                self.scratch_conv_out_l.copy_from_slice(&self.scratch_in_l);
                self.scratch_conv_out_r.copy_from_slice(&self.scratch_in_r);
            }

            let len_f64 = self.mode_xfade_len.max(1) as f64;
            for i in 0..BLOCK_FRAMES {
                let t = (self.mode_xfade_pos as f64 / len_f64).clamp(0.0, 1.0);
                let angle = t * FRAC_PI_2;
                let g_out = angle.cos();
                let g_in = angle.sin();
                let (from_l, from_r, to_l, to_r) = match self.target_mode {
                    SpatialReverbEngineMode::TrueStereoConvIr => (
                        f64::from(self.scratch_out_l[i]),
                        f64::from(self.scratch_out_r[i]),
                        f64::from(self.scratch_conv_out_l[i]),
                        f64::from(self.scratch_conv_out_r[i]),
                    ),
                    SpatialReverbEngineMode::HybridSpatialRoom => (
                        f64::from(self.scratch_conv_out_l[i]),
                        f64::from(self.scratch_conv_out_r[i]),
                        f64::from(self.scratch_out_l[i]),
                        f64::from(self.scratch_out_r[i]),
                    ),
                };
                let mixed_l = from_l * g_out + to_l * g_in;
                let mixed_r = from_r * g_out + to_r * g_in;
                master_l[i] = if mixed_l.is_finite() { mixed_l } else { 0.0 };
                master_r[i] = if mixed_r.is_finite() { mixed_r } else { 0.0 };
                if self.mode_xfade_pos < self.mode_xfade_len {
                    self.mode_xfade_pos = self.mode_xfade_pos.saturating_add(1);
                }
            }
            if self.mode_xfade_pos >= self.mode_xfade_len {
                self.active_mode = self.target_mode;
                self.mode_xfade_pos = 0;
                self.mode_xfade_len = 0;
            }
        } else {
            match self.active_mode {
                SpatialReverbEngineMode::HybridSpatialRoom => {
                    let Some(engine) = &mut self.engine else {
                        return;
                    };
                    engine.process_block(
                        &self.scratch_in_l,
                        &self.scratch_in_r,
                        &mut self.scratch_out_l,
                        &mut self.scratch_out_r,
                    );
                    for i in 0..BLOCK_FRAMES {
                        master_l[i] = if self.scratch_out_l[i].is_finite() {
                            f64::from(self.scratch_out_l[i])
                        } else {
                            0.0
                        };
                        master_r[i] = if self.scratch_out_r[i].is_finite() {
                            f64::from(self.scratch_out_r[i])
                        } else {
                            0.0
                        };
                    }
                }
                SpatialReverbEngineMode::TrueStereoConvIr => {
                    let Some(conv) = &mut self.conv_engine else {
                        return;
                    };
                    conv.process_block(
                        &self.scratch_in_l,
                        &self.scratch_in_r,
                        &mut self.scratch_conv_out_l,
                        &mut self.scratch_conv_out_r,
                    );
                    for i in 0..BLOCK_FRAMES {
                        master_l[i] = if self.scratch_conv_out_l[i].is_finite() {
                            f64::from(self.scratch_conv_out_l[i])
                        } else {
                            0.0
                        };
                        master_r[i] = if self.scratch_conv_out_r[i].is_finite() {
                            f64::from(self.scratch_conv_out_r[i])
                        } else {
                            0.0
                        };
                    }
                }
            }
        }

        self.total_frames_processed = self
            .total_frames_processed
            .saturating_add(BLOCK_FRAMES as u64);
    }
}

fn build_hybrid_engine(
    state: &SpatialReverbProjectState,
    sample_rate_hz: u32,
    seed: RenderSeed,
) -> Option<HybridSpatialReverbEngine> {
    let pkg = synthesize_spatial_reverb_ir_package(state, sample_rate_hz, 12).ok()?;
    let dsp_partitions = map_core_partitions_to_dsp(&pkg.partitions);
    let max_partitions = dsp_partitions
        .partition_count
        .clamp(16, MAX_SPATIAL_REVERB_IR_PARTITIONS);
    let combined_seed = seed.get() ^ state.seed;
    let mut engine =
        HybridSpatialReverbEngine::new(sample_rate_hz, max_partitions, combined_seed).ok()?;
    let dsp_early = map_core_early_to_dsp(&state.early);
    let dsp_tail = map_core_tail_to_dsp(&state.tail);
    let _ = engine.stage_partition_set(&dsp_partitions, 0);
    engine.update_tail_params(&dsp_early, &dsp_tail);
    engine.snap_params_to_targets();
    Some(engine)
}

fn build_conv_engine(
    conv_state: &ConvolutionReverbProjectState,
    sample_rate_hz: u32,
) -> Option<PartitionedIrReverbEngine> {
    let pkg = synthesize_conv_ir_and_iso3382(
        conv_state,
        sample_rate_hz,
        DEFAULT_CONV_SYNTH_DURATION_S,
        12,
    )
    .ok()?;
    let prepared = PreparedIrPartitionSet::build_from_ir(&pkg.ir, conv_state.topology).ok()?;
    let ir_secs = (pkg.ir.frame_count as f32 / sample_rate_hz.max(1) as f32)
        .max(DEFAULT_CONV_MAX_IR_SECONDS)
        .clamp(1.0, 10.0);
    let mut engine = PartitionedIrReverbEngine::new(sample_rate_hz, ir_secs).ok()?;
    engine.try_stage_next_ir(prepared, 0.0).ok()?;
    engine.set_mod_params(&conv_state.modulation);
    Some(engine)
}

fn sanitize_f32_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-120.0, 24.0)
    } else {
        -120.0
    }
}
