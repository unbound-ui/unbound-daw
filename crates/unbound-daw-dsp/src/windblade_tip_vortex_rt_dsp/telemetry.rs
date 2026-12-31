#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindbladeRtTelemetry {
    pub broadband_rms_db: f32,
    pub tip_vortex_band_rms_db: f32,
    pub erosion_band_rms_db: f32,
    pub icing_band_rms_db: f32,
    pub bpf_modulation_depth_db: f32,
    pub acoustic_icing_index: f32,
    pub acoustic_erosion_index: f32,
}
