use unbound_daw_core::model::Project;
use unbound_daw_core::spatial_reverb_model::{
    EarlyReflectionSpec as CoreEarlySpec, FdnTailSpec as CoreTailSpec, SpatialReverbProjectState,
    load_project_spatial_reverb_optional, synthesize_spatial_reverb_ir_package,
};
use unbound_daw_core::spatial_room_ir_synthesizer::UniformIrPartitionSet as CorePartitionSet;
use unbound_daw_core::timebase::SampleRate;

use crate::hybrid_spatial_reverb_dsp::{
    DEFAULT_CROSSFADE_FRAMES, EarlyReflectionSpec as DspEarlySpec, FdnTailSpec as DspTailSpec,
    HybridReverbTelemetry, HybridSpatialReverbEngine,
    UniformIrPartitionSet as DspUniformIrPartitionSet,
};
use crate::{BLOCK_FRAMES, RenderSeed};

pub const MAX_SPATIAL_REVERB_IR_PARTITIONS: usize = 256;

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
        }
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
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialReverbDspTelemetry {
    pub active: bool,
    pub early_rms_db: f32,
    pub late_rms_db: f32,
    pub wet_peak_l_db: f32,
    pub wet_peak_r_db: f32,
    pub crossfade_progress: f32,
    pub active_partitions: u16,
    pub effective_rt60_mid_s: f32,
    pub total_frames_processed: u64,
}

impl SpatialReverbDspTelemetry {
    pub const fn initial() -> Self {
        Self {
            active: false,
            early_rms_db: -120.0,
            late_rms_db: -120.0,
            wet_peak_l_db: -120.0,
            wet_peak_r_db: -120.0,
            crossfade_progress: 1.0,
            active_partitions: 0,
            effective_rt60_mid_s: 1.8,
            total_frames_processed: 0,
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
    engine: Option<HybridSpatialReverbEngine>,
    scratch_in_l: [f32; BLOCK_FRAMES],
    scratch_in_r: [f32; BLOCK_FRAMES],
    scratch_out_l: [f32; BLOCK_FRAMES],
    scratch_out_r: [f32; BLOCK_FRAMES],
    total_frames_processed: u64,
    last_early: DspEarlySpec,
    last_tail: DspTailSpec,
}

impl CompiledSpatialReverbState {
    pub fn inactive() -> Self {
        Self {
            active: false,
            engine: None,
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
            total_frames_processed: 0,
            last_early: DspEarlySpec::default(),
            last_tail: DspTailSpec::default(),
        }
    }

    pub fn compile(project: &Project, sample_rate: SampleRate, seed: RenderSeed) -> Self {
        let Ok(Some(state)) = load_project_spatial_reverb_optional(project) else {
            return Self::inactive();
        };
        Self::compile_from_state(&state, sample_rate.get(), seed)
    }

    pub fn compile_from_state(
        state: &SpatialReverbProjectState,
        sample_rate_hz: u32,
        seed: RenderSeed,
    ) -> Self {
        let Ok(pkg) = synthesize_spatial_reverb_ir_package(state, sample_rate_hz, 12) else {
            return Self::inactive();
        };
        let dsp_partitions = map_core_partitions_to_dsp(&pkg.partitions);
        let max_partitions = dsp_partitions
            .partition_count
            .clamp(16, MAX_SPATIAL_REVERB_IR_PARTITIONS);
        let combined_seed = seed.get() ^ state.seed;
        let Ok(mut engine) =
            HybridSpatialReverbEngine::new(sample_rate_hz, max_partitions, combined_seed)
        else {
            return Self::inactive();
        };
        let dsp_early = map_core_early_to_dsp(&state.early);
        let dsp_tail = map_core_tail_to_dsp(&state.tail);
        let _ = engine.stage_partition_set(&dsp_partitions, 0);
        engine.update_tail_params(&dsp_early, &dsp_tail);
        engine.snap_params_to_targets();
        Self {
            active: true,
            engine: Some(engine),
            scratch_in_l: [0.0; BLOCK_FRAMES],
            scratch_in_r: [0.0; BLOCK_FRAMES],
            scratch_out_l: [0.0; BLOCK_FRAMES],
            scratch_out_r: [0.0; BLOCK_FRAMES],
            total_frames_processed: 0,
            last_early: dsp_early,
            last_tail: dsp_tail,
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

    pub fn dsp_telemetry(&self) -> SpatialReverbDspTelemetry {
        let Some(engine) = &self.engine else {
            return SpatialReverbDspTelemetry::initial();
        };
        let raw = engine.telemetry_snapshot();
        SpatialReverbDspTelemetry {
            active: self.active,
            early_rms_db: sanitize_f32_db(raw.early_rms_db),
            late_rms_db: sanitize_f32_db(raw.late_rms_db),
            wet_peak_l_db: sanitize_f32_db(raw.wet_peak_l_db),
            wet_peak_r_db: sanitize_f32_db(raw.wet_peak_r_db),
            crossfade_progress: if raw.crossfade_progress.is_finite() {
                raw.crossfade_progress.clamp(0.0, 1.0)
            } else {
                1.0
            },
            active_partitions: raw.active_partitions.min(usize::from(u16::MAX)) as u16,
            effective_rt60_mid_s: if raw.effective_rt60_mid_s.is_finite() {
                raw.effective_rt60_mid_s.clamp(0.15, 25.0)
            } else {
                1.8
            },
            total_frames_processed: self.total_frames_processed,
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
        let Some(engine) = &mut self.engine else {
            return;
        };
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
        self.total_frames_processed = self
            .total_frames_processed
            .saturating_add(BLOCK_FRAMES as u64);
    }
}

fn sanitize_f32_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-120.0, 24.0)
    } else {
        -120.0
    }
}
