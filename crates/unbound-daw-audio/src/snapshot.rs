use unbound_daw_dsp::{
    M6DspTelemetry, ModularDspTelemetry, SILENCE_DBFS, SpatialReverbDspTelemetry,
};

pub type M6EngineTelemetry = M6DspTelemetry;
pub type ModularEngineTelemetry = ModularDspTelemetry;
pub type SpatialReverbEngineTelemetry = SpatialReverbDspTelemetry;

pub const MAX_METER_TRACKS: usize = 32;
pub const MAX_METER_BUSES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterSnapshot {
    pub id: u64,
    pub peak_dbfs_l: f32,
    pub peak_dbfs_r: f32,
    pub rms_dbfs_l: f32,
    pub rms_dbfs_r: f32,
    pub clipped: bool,
}

impl ChannelMeterSnapshot {
    pub const fn silent() -> Self {
        Self {
            id: 0,
            peak_dbfs_l: SILENCE_DBFS as f32,
            peak_dbfs_r: SILENCE_DBFS as f32,
            rms_dbfs_l: SILENCE_DBFS as f32,
            rms_dbfs_r: SILENCE_DBFS as f32,
            clipped: false,
        }
    }
}

impl Default for ChannelMeterSnapshot {
    fn default() -> Self {
        Self::silent()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackPerfSnapshot {
    pub track_id: u64,
    pub active_voices: u32,
    pub active_dsp_nodes: u16,
    pub frozen: bool,
    pub render_us: f32,
}

impl TrackPerfSnapshot {
    pub const fn empty() -> Self {
        Self {
            track_id: 0,
            active_voices: 0,
            active_dsp_nodes: 0,
            frozen: false,
            render_us: 0.0,
        }
    }
}

impl Default for TrackPerfSnapshot {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineSnapshot {
    pub playhead_frame: u64,
    pub active_revision: u64,
    pub is_playing: bool,
    pub loop_enabled: bool,
    pub peak_l: f32,
    pub peak_r: f32,
    pub rms_l: f32,
    pub rms_r: f32,
    pub master_peak_dbfs_l: f32,
    pub master_peak_dbfs_r: f32,
    pub master_rms_dbfs_l: f32,
    pub master_rms_dbfs_r: f32,
    pub clip_count: u64,
    pub nan_inf_count: u64,
    pub xrun_count: u64,
    pub block_counter: u64,
    pub swap_deferred_count: u64,
    pub low_energy_dbfs: f32,
    pub mid_energy_dbfs: f32,
    pub high_energy_dbfs: f32,
    pub track_meter_count: u8,
    pub track_meters: [ChannelMeterSnapshot; MAX_METER_TRACKS],
    pub bus_meter_count: u8,
    pub bus_meters: [ChannelMeterSnapshot; MAX_METER_BUSES],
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

pub type AudioEngineSnapshot = EngineSnapshot;

impl EngineSnapshot {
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
            master_peak_dbfs_l: SILENCE_DBFS as f32,
            master_peak_dbfs_r: SILENCE_DBFS as f32,
            master_rms_dbfs_l: SILENCE_DBFS as f32,
            master_rms_dbfs_r: SILENCE_DBFS as f32,
            clip_count: 0,
            nan_inf_count: 0,
            xrun_count: 0,
            block_counter: 0,
            swap_deferred_count: 0,
            low_energy_dbfs: SILENCE_DBFS as f32,
            mid_energy_dbfs: SILENCE_DBFS as f32,
            high_energy_dbfs: SILENCE_DBFS as f32,
            track_meter_count: 0,
            track_meters: [ChannelMeterSnapshot::silent(); MAX_METER_TRACKS],
            bus_meter_count: 0,
            bus_meters: [ChannelMeterSnapshot::silent(); MAX_METER_BUSES],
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
}

impl Default for EngineSnapshot {
    fn default() -> Self {
        Self::initial()
    }
}
