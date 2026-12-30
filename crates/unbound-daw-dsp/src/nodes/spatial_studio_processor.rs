use unbound_daw_core::spatial_bed_model::{BedLayoutKind, SpatialStudioProjectState};

use crate::BLOCK_FRAMES;
use crate::ambisonics_hoa_dsp::{
    AmbisonicsHoaEngine, HOA3_CHANNEL_COUNT, HoaDecodeMode, HoaEngineConfig, HoaOrder,
    HoaRotationAngles, HoaSourceParams, MAX_SPEAKERS, SphericalDirection, atmos_704_speakers,
    sanitize_f32,
};
use crate::binaural_hrtf_dsp::{
    AnalyticHrtfConfig, BinauralHrtfEngine, BinauralMonitorMode, CHANNELS_ATMOS_714, DownmixConfig,
    LfeCrossoverConfig, SpatialDirection,
};
use crate::smoother::flush_denormal;

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_BED_LAYOUT: u64 = param_hash("bed_layout");
const HASH_HOA_ORDER: u64 = param_hash("hoa_order");
const HASH_DECODE_MODE: u64 = param_hash("decode_mode");
const HASH_MONITOR_MODE: u64 = param_hash("monitor_mode");
const HASH_SOURCE_AZIMUTH_DEG: u64 = param_hash("source_azimuth_deg");
const HASH_SOURCE_ELEVATION_DEG: u64 = param_hash("source_elevation_deg");
const HASH_SOURCE_SPREAD: u64 = param_hash("source_spread");
const HASH_YAW_DEG: u64 = param_hash("yaw_deg");
const HASH_PITCH_DEG: u64 = param_hash("pitch_deg");
const HASH_ROLL_DEG: u64 = param_hash("roll_deg");
const HASH_EARLY_REFLECTION_MIX: u64 = param_hash("early_reflection_mix");
const HASH_ROOM_ABSORPTION: u64 = param_hash("room_absorption");
const HASH_LFE_ENABLED: u64 = param_hash("lfe_enabled");
const HASH_LFE_CUTOFF_HZ: u64 = param_hash("lfe_cutoff_hz");
const HASH_LFE_GAIN_DB: u64 = param_hash("lfe_gain_db");
const HASH_LFE_INCLUDE_DOWNMIX: u64 = param_hash("lfe_include_downmix");
const HASH_BYPASS: u64 = param_hash("bypass");

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && (8_000.0..=384_000.0).contains(&sample_rate_hz) {
        sample_rate_hz
    } else {
        48_000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialStudioTelemetrySnapshot {
    pub bed_layout_u8: u8,
    pub hoa_order_u8: u8,
    pub monitor_mode_u8: u8,
    pub lfe_cutoff_hz: u16,
    pub speaker_rms: [f32; CHANNELS_ATMOS_714],
    pub itd_us: f32,
    pub ild_4khz_db: f32,
    pub pinna_notch_hz: f32,
    pub binaural_rms_l: f32,
    pub binaural_rms_r: f32,
    pub downmix_rms_l: f32,
    pub downmix_rms_r: f32,
    pub phase_correlation: f32,
    pub lfe_rms: f32,
    pub total_hoa_energy: f32,
    pub processed_frames: u64,
}

impl Default for SpatialStudioTelemetrySnapshot {
    fn default() -> Self {
        Self {
            bed_layout_u8: 2,
            hoa_order_u8: 3,
            monitor_mode_u8: 0,
            lfe_cutoff_hz: 80,
            speaker_rms: [0.0; CHANNELS_ATMOS_714],
            itd_us: 0.0,
            ild_4khz_db: 0.0,
            pinna_notch_hz: 7_000.0,
            binaural_rms_l: 0.0,
            binaural_rms_r: 0.0,
            downmix_rms_l: 0.0,
            downmix_rms_r: 0.0,
            phase_correlation: 0.0,
            lfe_rms: 0.0,
            total_hoa_energy: 0.0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpatialStudioProcessor {
    sample_rate_hz: f64,
    bed_layout_u8: u8,
    hoa_order: HoaOrder,
    decode_mode: HoaDecodeMode,
    monitor_mode: BinauralMonitorMode,
    source_azimuth_deg: f64,
    source_elevation_deg: f64,
    source_spread: f64,
    rotation_angles: HoaRotationAngles,
    hrtf_config: AnalyticHrtfConfig,
    lfe_config: LfeCrossoverConfig,
    downmix_config: DownmixConfig,
    bypass: bool,
    hoa_engine: Option<Box<AmbisonicsHoaEngine>>,
    binaural_engine: Option<Box<BinauralHrtfEngine>>,
    mono_buf: [f32; BLOCK_FRAMES],
    hoa_buf: [[f32; HOA3_CHANNEL_COUNT]; BLOCK_FRAMES],
    spk_buf: [[f32; MAX_SPEAKERS]; BLOCK_FRAMES],
    bed_714_buf: [[f64; CHANNELS_ATMOS_714]; BLOCK_FRAMES],
    out_l_f64: [f64; BLOCK_FRAMES],
    out_r_f64: [f64; BLOCK_FRAMES],
    telemetry: SpatialStudioTelemetrySnapshot,
}

impl SpatialStudioProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let hoa_cfg = HoaEngineConfig {
            order: HoaOrder::Third,
            decode_mode: HoaDecodeMode::AllRad,
            sample_rate_hz: sr,
            smoothing_tau_ms: 0.0,
        };
        let speakers = atmos_704_speakers();
        let mut hoa_engine = AmbisonicsHoaEngine::new(hoa_cfg, &speakers)
            .ok()
            .map(Box::new);
        let source_azimuth_deg = 0.0;
        let source_elevation_deg = 12.0;
        let source_spread = 0.24;
        if let Some(engine) = hoa_engine.as_mut() {
            engine.set_source_params(HoaSourceParams {
                direction: SphericalDirection::new(source_azimuth_deg, source_elevation_deg),
                spread: source_spread,
                gain: 1.0,
            });
            engine.snap_parameters_to_targets();
        }
        let hrtf_config = AnalyticHrtfConfig::default();
        let lfe_config = LfeCrossoverConfig::default();
        let downmix_config = DownmixConfig::default();
        let mut binaural_engine =
            BinauralHrtfEngine::new(sr, hrtf_config, lfe_config, downmix_config)
                .ok()
                .map(Box::new);
        if let Some(engine) = binaural_engine.as_mut() {
            let _ = engine.set_focus_direction(SpatialDirection::new(
                source_azimuth_deg,
                source_elevation_deg,
                2.0,
            ));
        }

        Self {
            sample_rate_hz: sr,
            bed_layout_u8: 2,
            hoa_order: HoaOrder::Third,
            decode_mode: HoaDecodeMode::AllRad,
            monitor_mode: BinauralMonitorMode::BinauralHrtf,
            source_azimuth_deg,
            source_elevation_deg,
            source_spread,
            rotation_angles: HoaRotationAngles::default(),
            hrtf_config,
            lfe_config,
            downmix_config,
            bypass: false,
            hoa_engine,
            binaural_engine,
            mono_buf: [0.0; BLOCK_FRAMES],
            hoa_buf: [[0.0; HOA3_CHANNEL_COUNT]; BLOCK_FRAMES],
            spk_buf: [[0.0; MAX_SPEAKERS]; BLOCK_FRAMES],
            bed_714_buf: [[0.0; CHANNELS_ATMOS_714]; BLOCK_FRAMES],
            out_l_f64: [0.0; BLOCK_FRAMES],
            out_r_f64: [0.0; BLOCK_FRAMES],
            telemetry: SpatialStudioTelemetrySnapshot::default(),
        }
    }

    #[must_use]
    pub fn from_core_state(sample_rate_hz: f64, state: &SpatialStudioProjectState) -> Self {
        let mut proc = Self::new(sample_rate_hz);
        proc.apply_core_state(state);
        proc
    }

    pub fn apply_core_state(&mut self, state: &SpatialStudioProjectState) {
        self.bed_layout_u8 = match state.master_bed_layout {
            BedLayoutKind::Stereo20 => 0,
            BedLayoutKind::Surround51 => 1,
            BedLayoutKind::Atmos714 => 2,
        };
        self.lfe_config.cutoff_hz = match state.lfe_management.cutoff_hz {
            60 => 60.0,
            100 => 100.0,
            120 => 120.0,
            _ => 80.0,
        };
        self.lfe_config.lfe_gain_db = state.lfe_management.lfe_gain_db.clamp(-12.0, 10.0);
        self.lfe_config.bypass = !state.lfe_management.enabled;
        if let Some(engine) = self.binaural_engine.as_mut() {
            let _ = engine.set_lfe_config(self.lfe_config);
        }

        if let Some(obj) = state.objects.values().next() {
            self.source_azimuth_deg = obj.default_position.azimuth_deg.clamp(-180.0, 180.0);
            self.source_elevation_deg = obj.default_position.elevation_deg.clamp(-90.0, 90.0);
            self.source_spread = obj.default_spread.clamp(0.0, 1.0);
            self.sync_source_and_focus();
        }
    }

    pub fn reset(&mut self) {
        if let Some(engine) = self.hoa_engine.as_mut() {
            engine.snap_parameters_to_targets();
        }
        if let Some(engine) = self.binaural_engine.as_mut() {
            engine.reset();
        }
        self.telemetry = SpatialStudioTelemetrySnapshot {
            bed_layout_u8: self.bed_layout_u8,
            hoa_order_u8: match self.hoa_order {
                HoaOrder::First => 1,
                HoaOrder::Third => 3,
            },
            monitor_mode_u8: match self.monitor_mode {
                BinauralMonitorMode::BinauralHrtf => 0,
                BinauralMonitorMode::DownmixStereo => 1,
            },
            lfe_cutoff_hz: self.lfe_config.cutoff_hz.round() as u16,
            ..SpatialStudioTelemetrySnapshot::default()
        };
    }

    #[must_use]
    pub const fn telemetry_snapshot(&self) -> SpatialStudioTelemetrySnapshot {
        self.telemetry
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_monitor_mode(&mut self, mode: BinauralMonitorMode) {
        self.monitor_mode = mode;
        if let Some(engine) = self.binaural_engine.as_mut() {
            engine.set_monitor_mode(mode);
        }
    }

    pub fn set_source_direction(&mut self, azimuth_deg: f64, elevation_deg: f64, spread: f64) {
        if azimuth_deg.is_finite() {
            self.source_azimuth_deg = azimuth_deg.clamp(-180.0, 180.0);
        }
        if elevation_deg.is_finite() {
            self.source_elevation_deg = elevation_deg.clamp(-90.0, 90.0);
        }
        if spread.is_finite() {
            self.source_spread = spread.clamp(0.0, 1.0);
        }
        self.sync_source_and_focus();
    }

    pub fn set_rotation(&mut self, yaw_deg: f64, pitch_deg: f64, roll_deg: f64) {
        self.rotation_angles = HoaRotationAngles::new(yaw_deg, pitch_deg, roll_deg).sanitized();
        if let Some(engine) = self.hoa_engine.as_mut() {
            engine.set_rotation_angles(self.rotation_angles);
        }
    }

    fn sync_source_and_focus(&mut self) {
        if let Some(engine) = self.hoa_engine.as_mut() {
            engine.set_source_params(HoaSourceParams {
                direction: SphericalDirection::new(
                    self.source_azimuth_deg,
                    self.source_elevation_deg,
                ),
                spread: self.source_spread,
                gain: 1.0,
            });
        }
        if let Some(engine) = self.binaural_engine.as_mut() {
            let _ = engine.set_focus_direction(SpatialDirection::new(
                self.source_azimuth_deg,
                self.source_elevation_deg,
                2.0,
            ));
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash_val: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash_val {
            HASH_SOURCE_AZIMUTH_DEG => {
                self.source_azimuth_deg = value.clamp(-180.0, 180.0);
                self.sync_source_and_focus();
                true
            }
            HASH_SOURCE_ELEVATION_DEG => {
                self.source_elevation_deg = value.clamp(-90.0, 90.0);
                self.sync_source_and_focus();
                true
            }
            HASH_SOURCE_SPREAD => {
                self.source_spread = value.clamp(0.0, 1.0);
                self.sync_source_and_focus();
                true
            }
            HASH_YAW_DEG => {
                self.rotation_angles.yaw_deg = value.clamp(-180.0, 180.0);
                if let Some(engine) = self.hoa_engine.as_mut() {
                    engine.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_PITCH_DEG => {
                self.rotation_angles.pitch_deg = value.clamp(-90.0, 90.0);
                if let Some(engine) = self.hoa_engine.as_mut() {
                    engine.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_ROLL_DEG => {
                self.rotation_angles.roll_deg = value.clamp(-180.0, 180.0);
                if let Some(engine) = self.hoa_engine.as_mut() {
                    engine.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_EARLY_REFLECTION_MIX => {
                self.hrtf_config.externalization = value.clamp(0.0, 1.0);
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_hrtf_config(self.hrtf_config);
                }
                true
            }
            HASH_ROOM_ABSORPTION => {
                self.hrtf_config.room_absorption = value.clamp(0.1, 0.95);
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_hrtf_config(self.hrtf_config);
                }
                true
            }
            HASH_LFE_ENABLED => {
                self.lfe_config.bypass = value < 0.5;
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_lfe_config(self.lfe_config);
                }
                true
            }
            HASH_LFE_GAIN_DB => {
                self.lfe_config.lfe_gain_db = value.clamp(-12.0, 10.0);
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_lfe_config(self.lfe_config);
                }
                true
            }
            HASH_LFE_INCLUDE_DOWNMIX => {
                self.downmix_config.include_lfe = value >= 0.5;
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_downmix_config(self.downmix_config);
                }
                true
            }
            HASH_BYPASS => {
                self.bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash_val: u64, index: u16) -> bool {
        match param_hash_val {
            HASH_BED_LAYOUT => {
                self.bed_layout_u8 = match index {
                    0 => 0,
                    1 => 1,
                    _ => 2,
                };
                true
            }
            HASH_HOA_ORDER => {
                self.hoa_order = match index {
                    0 => HoaOrder::First,
                    _ => HoaOrder::Third,
                };
                true
            }
            HASH_DECODE_MODE => {
                self.decode_mode = match index {
                    0 => HoaDecodeMode::Basic,
                    1 => HoaDecodeMode::MaxRe,
                    _ => HoaDecodeMode::AllRad,
                };
                true
            }
            HASH_MONITOR_MODE => {
                let mode = match index {
                    1 => BinauralMonitorMode::DownmixStereo,
                    _ => BinauralMonitorMode::BinauralHrtf,
                };
                self.set_monitor_mode(mode);
                true
            }
            HASH_LFE_CUTOFF_HZ => {
                self.lfe_config.cutoff_hz = match index {
                    0 => 60.0,
                    2 => 100.0,
                    3 => 120.0,
                    _ => 80.0,
                };
                if let Some(engine) = self.binaural_engine.as_mut() {
                    let _ = engine.set_lfe_config(self.lfe_config);
                }
                true
            }
            _ => false,
        }
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let limit = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= limit {
            return;
        }
        if self.bypass {
            for i in start..limit {
                let l = if in_l[i].is_finite() {
                    flush_denormal(in_l[i])
                } else {
                    0.0
                };
                let r = if in_r[i].is_finite() {
                    flush_denormal(in_r[i])
                } else {
                    0.0
                };
                out_l[i] = l;
                out_r[i] = r;
            }
            return;
        }

        let mut cursor = start;
        while cursor < limit {
            let n = (limit - cursor).min(BLOCK_FRAMES);
            for i in 0..n {
                let l = in_l[cursor + i];
                let r = in_r[cursor + i];
                let sl = if l.is_finite() { l } else { 0.0 };
                let sr = if r.is_finite() { r } else { 0.0 };
                self.mono_buf[i] = sanitize_f32((0.5 * (sl + sr)) as f32);
            }
            self.process_chunk(n);
            for i in 0..n {
                out_l[cursor + i] = flush_denormal(self.out_l_f64[i]);
                out_r[cursor + i] = flush_denormal(self.out_r_f64[i]);
            }
            cursor += n;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let limit = end
            .min(in_l.len())
            .min(in_r.len())
            .min(out_l.len())
            .min(out_r.len());
        if start >= limit {
            return;
        }
        if self.bypass {
            for i in start..limit {
                out_l[i] = sanitize_f32(in_l[i]);
                out_r[i] = sanitize_f32(in_r[i]);
            }
            return;
        }

        let mut cursor = start;
        while cursor < limit {
            let n = (limit - cursor).min(BLOCK_FRAMES);
            for i in 0..n {
                let sl = sanitize_f32(in_l[cursor + i]);
                let sr = sanitize_f32(in_r[cursor + i]);
                self.mono_buf[i] = sanitize_f32(0.5 * (sl + sr));
            }
            self.process_chunk(n);
            for i in 0..n {
                out_l[cursor + i] = sanitize_f32(flush_denormal(self.out_l_f64[i]) as f32);
                out_r[cursor + i] = sanitize_f32(flush_denormal(self.out_r_f64[i]) as f32);
            }
            cursor += n;
        }
    }

    fn process_chunk(&mut self, n: usize) {
        let (Some(hoa_engine), Some(binaural_engine)) =
            (self.hoa_engine.as_mut(), self.binaural_engine.as_mut())
        else {
            for i in 0..n {
                self.out_l_f64[i] = f64::from(self.mono_buf[i]);
                self.out_r_f64[i] = f64::from(self.mono_buf[i]);
            }
            return;
        };

        let hoa_snap = hoa_engine.process_mono_block(
            &self.mono_buf[..n],
            &mut self.hoa_buf[..n],
            &mut self.spk_buf[..n],
        );

        for i in 0..n {
            let spk = &self.spk_buf[i];
            let bed = &mut self.bed_714_buf[i];
            bed[0] = f64::from(spk[0]);
            bed[1] = f64::from(spk[1]);
            bed[2] = f64::from(spk[2]);
            bed[3] = 0.0;
            bed[4] = f64::from(spk[3]);
            bed[5] = f64::from(spk[4]);
            bed[6] = f64::from(spk[5]);
            bed[7] = f64::from(spk[6]);
            bed[8] = f64::from(spk[7]);
            bed[9] = f64::from(spk[8]);
            bed[10] = f64::from(spk[9]);
            bed[11] = f64::from(spk[10]);
        }

        if let Ok(bin_snap) = binaural_engine.process_block(
            &self.bed_714_buf[..n],
            &mut self.out_l_f64[..n],
            &mut self.out_r_f64[..n],
        ) {
            let mut speaker_rms = [0.0_f32; CHANNELS_ATMOS_714];
            speaker_rms[0] = hoa_snap.speaker_rms[0];
            speaker_rms[1] = hoa_snap.speaker_rms[1];
            speaker_rms[2] = hoa_snap.speaker_rms[2];
            speaker_rms[3] = sanitize_f32(bin_snap.lfe_rms as f32);
            speaker_rms[4] = hoa_snap.speaker_rms[3];
            speaker_rms[5] = hoa_snap.speaker_rms[4];
            speaker_rms[6] = hoa_snap.speaker_rms[5];
            speaker_rms[7] = hoa_snap.speaker_rms[6];
            speaker_rms[8] = hoa_snap.speaker_rms[7];
            speaker_rms[9] = hoa_snap.speaker_rms[8];
            speaker_rms[10] = hoa_snap.speaker_rms[9];
            speaker_rms[11] = hoa_snap.speaker_rms[10];

            self.telemetry = SpatialStudioTelemetrySnapshot {
                bed_layout_u8: self.bed_layout_u8,
                hoa_order_u8: match self.hoa_order {
                    HoaOrder::First => 1,
                    HoaOrder::Third => 3,
                },
                monitor_mode_u8: match self.monitor_mode {
                    BinauralMonitorMode::BinauralHrtf => 0,
                    BinauralMonitorMode::DownmixStereo => 1,
                },
                lfe_cutoff_hz: self.lfe_config.cutoff_hz.round() as u16,
                speaker_rms,
                itd_us: sanitize_f32(bin_snap.itd_us as f32),
                ild_4khz_db: sanitize_f32(bin_snap.ild_4khz_db as f32),
                pinna_notch_hz: sanitize_f32(bin_snap.pinna_notch_hz as f32),
                binaural_rms_l: sanitize_f32(bin_snap.binaural_rms_l as f32),
                binaural_rms_r: sanitize_f32(bin_snap.binaural_rms_r as f32),
                downmix_rms_l: sanitize_f32(bin_snap.downmix_rms_l as f32),
                downmix_rms_r: sanitize_f32(bin_snap.downmix_rms_r as f32),
                phase_correlation: sanitize_f32(bin_snap.phase_correlation as f32),
                lfe_rms: sanitize_f32(bin_snap.lfe_rms as f32),
                total_hoa_energy: sanitize_f32(hoa_snap.total_hoa_energy as f32),
                processed_frames: bin_snap.processed_frames,
            };
        }
    }
}
