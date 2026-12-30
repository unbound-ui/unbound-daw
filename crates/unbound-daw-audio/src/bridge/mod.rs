mod controller;
mod processor;
mod snapshot_publish;

use rtrb::RingBuffer;
use triple_buffer::TripleBuffer;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, SILENCE_DBFS, linear_to_dbfs};

use crate::rt_budget::{RealtimePerfSnapshot, StreamBufferConfig, create_telemetry_channel};
use crate::rt_safety::{DecimatedTelemetryConfig, create_decimated_telemetry_channel};
use crate::snapshot::{
    ChannelMeterSnapshot, EngineSnapshot, M6EngineTelemetry, MAX_METER_BUSES, MAX_METER_TRACKS,
    ModularEngineTelemetry, SpatialReverbEngineTelemetry, TrackPerfSnapshot,
};
use crate::telemetry_fft::{TelemetryFftConfig, create_telemetry_fft_channel};

pub use controller::AudioEngineController;
pub use processor::AudioRenderProcessor;

pub const PLAN_CROSSFADE_FRAMES: usize = 64;
pub const MAX_AUTOMATION_PATCHES_PER_CALLBACK: usize = 16;
pub const DEFAULT_XRUN_COALESCE_INTERVAL_BLOCKS: u32 = 4;
pub const DEFAULT_TELEMETRY_DECIMATION_BLOCKS: u32 = 4;
pub(super) const EVENT_SCRATCH_CAP: usize = 256;
const MIN_AUTOMATION_PATCH_QUEUE_CAPACITY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeConfig {
    pub plan_queue_capacity: usize,
    pub retired_queue_capacity: usize,
    pub command_queue_capacity: usize,
}

impl BridgeConfig {
    pub const fn new(
        plan_queue_capacity: usize,
        retired_queue_capacity: usize,
        command_queue_capacity: usize,
    ) -> Self {
        Self {
            plan_queue_capacity,
            retired_queue_capacity,
            command_queue_capacity,
        }
    }

    pub const fn standard() -> Self {
        Self {
            plan_queue_capacity: 8,
            retired_queue_capacity: 8,
            command_queue_capacity: 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LinearChannelMeter {
    pub id: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub clipped: bool,
}

impl LinearChannelMeter {
    pub const fn silent() -> Self {
        Self {
            id: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            rms_l: 0.0,
            rms_r: 0.0,
            clipped: false,
        }
    }

    fn to_dbfs_snapshot(self) -> ChannelMeterSnapshot {
        ChannelMeterSnapshot {
            id: self.id,
            peak_dbfs_l: linear_to_dbfs(f64::from(self.peak_l)) as f32,
            peak_dbfs_r: linear_to_dbfs(f64::from(self.peak_r)) as f32,
            rms_dbfs_l: linear_to_dbfs(f64::from(self.rms_l)) as f32,
            rms_dbfs_r: linear_to_dbfs(f64::from(self.rms_r)) as f32,
            clipped: self.clipped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LinearEngineSnapshot {
    pub playhead_frame: u64,
    pub active_revision: u64,
    pub is_playing: bool,
    pub loop_enabled: bool,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub clip_count: u64,
    pub nan_inf_count: u64,
    pub xrun_count: u64,
    pub block_counter: u64,
    pub swap_deferred_count: u64,
    pub low_rms_linear: f32,
    pub mid_rms_linear: f32,
    pub high_rms_linear: f32,
    pub track_meter_count: u8,
    pub track_meters: [LinearChannelMeter; MAX_METER_TRACKS],
    pub bus_meter_count: u8,
    pub bus_meters: [LinearChannelMeter; MAX_METER_BUSES],
    pub cpu_load_ratio: f32,
    pub cpu_load_peak_ratio: f32,
    pub last_callback_frames: u32,
    pub callback_frame_min: u32,
    pub callback_frame_max: u32,
    pub frozen_bypass_track_count: u8,
    pub active_track_dsp_nodes: u32,
    pub active_voices: u32,
    pub track_perf_count: u8,
    pub track_perfs: [TrackPerfSnapshot; MAX_METER_TRACKS],
    pub m6: M6EngineTelemetry,
    pub modular: ModularEngineTelemetry,
    pub spatial_reverb: SpatialReverbEngineTelemetry,
}

impl LinearEngineSnapshot {
    pub const fn initial() -> Self {
        Self {
            playhead_frame: 0,
            active_revision: 0,
            is_playing: false,
            loop_enabled: false,
            peak_l: 0.0,
            peak_r: 0.0,
            rms_l: 0.0,
            rms_r: 0.0,
            clip_count: 0,
            nan_inf_count: 0,
            xrun_count: 0,
            block_counter: 0,
            swap_deferred_count: 0,
            low_rms_linear: 0.0,
            mid_rms_linear: 0.0,
            high_rms_linear: 0.0,
            track_meter_count: 0,
            track_meters: [LinearChannelMeter::silent(); MAX_METER_TRACKS],
            bus_meter_count: 0,
            bus_meters: [LinearChannelMeter::silent(); MAX_METER_BUSES],
            cpu_load_ratio: 0.0,
            cpu_load_peak_ratio: 0.0,
            last_callback_frames: 0,
            callback_frame_min: 0,
            callback_frame_max: 0,
            frozen_bypass_track_count: 0,
            active_track_dsp_nodes: 0,
            active_voices: 0,
            track_perf_count: 0,
            track_perfs: [TrackPerfSnapshot::empty(); MAX_METER_TRACKS],
            m6: M6EngineTelemetry::initial(),
            modular: ModularEngineTelemetry::initial(),
            spatial_reverb: SpatialReverbEngineTelemetry::initial(),
        }
    }

    pub fn to_engine_snapshot(self) -> EngineSnapshot {
        let mut track_meters = [ChannelMeterSnapshot::silent(); MAX_METER_TRACKS];
        let track_count = usize::from(self.track_meter_count).min(MAX_METER_TRACKS);
        for i in 0..track_count {
            track_meters[i] = self.track_meters[i].to_dbfs_snapshot();
        }
        let mut bus_meters = [ChannelMeterSnapshot::silent(); MAX_METER_BUSES];
        let bus_count = usize::from(self.bus_meter_count).min(MAX_METER_BUSES);
        for i in 0..bus_count {
            bus_meters[i] = self.bus_meters[i].to_dbfs_snapshot();
        }
        EngineSnapshot {
            playhead_frame: self.playhead_frame,
            active_revision: self.active_revision,
            is_playing: self.is_playing,
            loop_enabled: self.loop_enabled,
            peak_l: self.peak_l,
            peak_r: self.peak_r,
            rms_l: self.rms_l,
            rms_r: self.rms_r,
            master_peak_dbfs_l: linear_to_dbfs(f64::from(self.peak_l)) as f32,
            master_peak_dbfs_r: linear_to_dbfs(f64::from(self.peak_r)) as f32,
            master_rms_dbfs_l: linear_to_dbfs(f64::from(self.rms_l)) as f32,
            master_rms_dbfs_r: linear_to_dbfs(f64::from(self.rms_r)) as f32,
            clip_count: self.clip_count,
            nan_inf_count: self.nan_inf_count,
            xrun_count: self.xrun_count,
            block_counter: self.block_counter,
            swap_deferred_count: self.swap_deferred_count,
            low_energy_dbfs: linear_to_dbfs(f64::from(self.low_rms_linear)) as f32,
            mid_energy_dbfs: linear_to_dbfs(f64::from(self.mid_rms_linear)) as f32,
            high_energy_dbfs: linear_to_dbfs(f64::from(self.high_rms_linear)) as f32,
            track_meter_count: self.track_meter_count,
            track_meters,
            bus_meter_count: self.bus_meter_count,
            bus_meters,
            cpu_load_ratio: self.cpu_load_ratio,
            cpu_load_peak_ratio: self.cpu_load_peak_ratio,
            last_callback_frames: self.last_callback_frames,
            callback_frame_min: self.callback_frame_min,
            callback_frame_max: self.callback_frame_max,
            frozen_bypass_track_count: self.frozen_bypass_track_count,
            active_track_dsp_nodes: self.active_track_dsp_nodes,
            active_voices: self.active_voices,
            track_perf_count: self.track_perf_count,
            track_perfs: self.track_perfs,
            m6: self.m6,
            modular: self.modular,
            spatial_reverb: self.spatial_reverb,
        }
    }
}

fn build_fallback_rt_config(sample_rate: SampleRate) -> StreamBufferConfig {
    if let Ok(cfg) = StreamBufferConfig::new(sample_rate.get(), BLOCK_FRAMES as u32) {
        return cfg;
    }
    if let Ok(cfg) = StreamBufferConfig::new(48_000, BLOCK_FRAMES as u32) {
        return cfg;
    }
    StreamBufferConfig::fallback_for(sample_rate)
}

pub fn create_audio_bridge(
    sample_rate: SampleRate,
    config: BridgeConfig,
) -> (AudioEngineController, AudioRenderProcessor) {
    let (plan_tx, plan_rx) = RingBuffer::new(config.plan_queue_capacity.max(1));
    let (retired_tx, retired_rx) = RingBuffer::new(config.retired_queue_capacity.max(1));
    let patch_cap = config
        .plan_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let retired_patch_cap = config
        .retired_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let (lane_patch_tx, lane_patch_rx) = RingBuffer::new(patch_cap);
    let (retired_lane_tx, retired_lane_rx) = RingBuffer::new(retired_patch_cap);
    let (cmd_tx, cmd_rx) = RingBuffer::new(config.command_queue_capacity.max(1));
    let initial_snapshot = LinearEngineSnapshot::initial();
    let (snapshot_tx, snapshot_rx) = TripleBuffer::new(&initial_snapshot).split();
    let rt_config = build_fallback_rt_config(sample_rate);
    let initial_perf = RealtimePerfSnapshot::initial(rt_config);
    let (perf_tx, perf_rx) = match create_telemetry_channel(initial_perf, 1) {
        Ok(pair) => pair,
        Err(_) => unreachable!(),
    };
    let (telemetry_fft_tx, telemetry_fft_rx) =
        match create_telemetry_fft_channel(TelemetryFftConfig::new(sample_rate)) {
            Ok(pair) => pair,
            Err(_) => unreachable!(),
        };
    let tele_cfg = DecimatedTelemetryConfig {
        decimation_blocks: DEFAULT_TELEMETRY_DECIMATION_BLOCKS,
        silence_floor_dbfs: SILENCE_DBFS as f32,
    };
    let (linear_telemetry_tx, linear_telemetry_rx) =
        create_decimated_telemetry_channel(tele_cfg);

    let controller = AudioEngineController::new(
        plan_tx,
        retired_rx,
        lane_patch_tx,
        retired_lane_rx,
        cmd_tx,
        snapshot_rx,
        perf_rx,
        telemetry_fft_rx,
        linear_telemetry_rx,
    );

    let processor = AudioRenderProcessor::new(
        sample_rate,
        rt_config,
        plan_rx,
        retired_tx,
        lane_patch_rx,
        retired_lane_tx,
        cmd_rx,
        snapshot_tx,
        perf_tx,
        telemetry_fft_tx,
        linear_telemetry_tx,
        initial_snapshot,
    );

    (controller, processor)
}
