use unbound_daw_dsp::SILENCE_DBFS;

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
    pub clip_count: u64,
    pub nan_inf_count: u64,
    pub xrun_count: u64,
    pub block_counter: u64,
    pub swap_deferred_count: u64,
    pub low_energy_dbfs: f32,
    pub mid_energy_dbfs: f32,
    pub high_energy_dbfs: f32,
}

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
            clip_count: 0,
            nan_inf_count: 0,
            xrun_count: 0,
            block_counter: 0,
            swap_deferred_count: 0,
            low_energy_dbfs: SILENCE_DBFS as f32,
            mid_energy_dbfs: SILENCE_DBFS as f32,
            high_energy_dbfs: SILENCE_DBFS as f32,
        }
    }
}

impl Default for EngineSnapshot {
    fn default() -> Self {
        Self::initial()
    }
}
