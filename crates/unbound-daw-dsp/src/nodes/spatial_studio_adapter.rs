use crate::BLOCK_FRAMES;
use crate::ambisonics_hoa_dsp::{
    AmbisonicsHoaEngine, HOA3_CHANNEL_COUNT, HoaDecodeMode, HoaEngineConfig, HoaOrder,
    HoaRotationAngles, HoaSourceParams, MAX_SPEAKERS, SphericalDirection, atmos_704_speakers,
};
use crate::binaural_hrtf_dsp::{
    AnalyticHrtfConfig, BinauralHrtfEngine, BinauralMonitorMode, BinauralTelemetrySnapshot,
    CHANNELS_ATMOS_714, DownmixConfig, LfeCrossoverConfig, SpatialDirection,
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

const HASH_MONITOR_MODE: u64 = param_hash("monitor_mode");
const HASH_SOURCE_AZIMUTH_DEG: u64 = param_hash("source_azimuth_deg");
const HASH_SOURCE_ELEVATION_DEG: u64 = param_hash("source_elevation_deg");
const HASH_SOURCE_SPREAD: u64 = param_hash("source_spread");
const HASH_YAW_DEG: u64 = param_hash("yaw_deg");
const HASH_PITCH_DEG: u64 = param_hash("pitch_deg");
const HASH_ROLL_DEG: u64 = param_hash("roll_deg");
const HASH_EXTERNALIZATION: u64 = param_hash("externalization");
const HASH_PINNA_STRENGTH: u64 = param_hash("pinna_strength");
const HASH_LFE_CUTOFF_HZ: u64 = param_hash("lfe_cutoff_hz");
const HASH_LFE_GAIN_DB: u64 = param_hash("lfe_gain_db");
const HASH_LFE_BYPASS: u64 = param_hash("lfe_bypass");
const HASH_BYPASS: u64 = param_hash("bypass");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialStudioTelemetrySnapshot {
    pub binaural: BinauralTelemetrySnapshot,
    pub speaker_rms: [f32; CHANNELS_ATMOS_714],
    pub total_hoa_energy: f64,
    pub total_speaker_energy: f64,
}

impl Default for SpatialStudioTelemetrySnapshot {
    fn default() -> Self {
        Self {
            binaural: BinauralTelemetrySnapshot::default(),
            speaker_rms: [0.0; CHANNELS_ATMOS_714],
            total_hoa_energy: 0.0,
            total_speaker_energy: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpatialStudioNode {
    sample_rate_hz: f64,
    hoa_engine: Option<Box<AmbisonicsHoaEngine>>,
    binaural_engine: Option<Box<BinauralHrtfEngine>>,
    source_params: HoaSourceParams,
    rotation_angles: HoaRotationAngles,
    hrtf_config: AnalyticHrtfConfig,
    lfe_config: LfeCrossoverConfig,
    lfe_send_gain: f64,
    bypass: bool,
    last_telemetry: SpatialStudioTelemetrySnapshot,
    scratch_mono: Box<[f32]>,
    scratch_hoa: Box<[[f32; HOA3_CHANNEL_COUNT]]>,
    scratch_spk704: Box<[[f32; MAX_SPEAKERS]]>,
    scratch_spk714: Box<[[f64; CHANNELS_ATMOS_714]]>,
    scratch_out_l: Box<[f64]>,
    scratch_out_r: Box<[f64]>,
}

impl SpatialStudioNode {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let safe_sr =
            if sample_rate_hz.is_finite() && (8_000.0..=384_000.0).contains(&sample_rate_hz) {
                sample_rate_hz
            } else {
                48_000.0
            };
        let hoa_cfg = HoaEngineConfig {
            order: HoaOrder::Third,
            decode_mode: HoaDecodeMode::AllRad,
            sample_rate_hz: safe_sr,
            smoothing_tau_ms: 10.0,
        };
        let speakers = atmos_704_speakers();
        let hoa_engine = AmbisonicsHoaEngine::new(hoa_cfg, &speakers)
            .or_else(|_| AmbisonicsHoaEngine::new(HoaEngineConfig::default(), &speakers))
            .ok()
            .map(Box::new);
        let hrtf_config = AnalyticHrtfConfig::default();
        let lfe_config = LfeCrossoverConfig::default();
        let downmix_config = DownmixConfig::default();
        let binaural_engine =
            BinauralHrtfEngine::new(safe_sr, hrtf_config, lfe_config, downmix_config)
                .or_else(|_| {
                    BinauralHrtfEngine::new(
                        48_000.0,
                        AnalyticHrtfConfig::default(),
                        LfeCrossoverConfig::default(),
                        DownmixConfig::default(),
                    )
                })
                .ok()
                .map(Box::new);

        Self {
            sample_rate_hz: safe_sr,
            hoa_engine,
            binaural_engine,
            source_params: HoaSourceParams::default(),
            rotation_angles: HoaRotationAngles::default(),
            hrtf_config,
            lfe_config,
            lfe_send_gain: 0.15,
            bypass: false,
            last_telemetry: SpatialStudioTelemetrySnapshot::default(),
            scratch_mono: vec![0.0; BLOCK_FRAMES].into_boxed_slice(),
            scratch_hoa: vec![[0.0; HOA3_CHANNEL_COUNT]; BLOCK_FRAMES].into_boxed_slice(),
            scratch_spk704: vec![[0.0; MAX_SPEAKERS]; BLOCK_FRAMES].into_boxed_slice(),
            scratch_spk714: vec![[0.0; CHANNELS_ATMOS_714]; BLOCK_FRAMES].into_boxed_slice(),
            scratch_out_l: vec![0.0; BLOCK_FRAMES].into_boxed_slice(),
            scratch_out_r: vec![0.0; BLOCK_FRAMES].into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    pub fn reset(&mut self) {
        if let Some(binaural) = self.binaural_engine.as_deref_mut() {
            binaural.reset();
        }
        if let Some(hoa) = self.hoa_engine.as_deref_mut() {
            hoa.snap_parameters_to_targets();
        }
        self.last_telemetry = SpatialStudioTelemetrySnapshot::default();
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn last_telemetry(&self) -> SpatialStudioTelemetrySnapshot {
        self.last_telemetry
    }

    #[must_use]
    pub fn monitor_mode(&self) -> BinauralMonitorMode {
        self.binaural_engine.as_deref().map_or(
            BinauralMonitorMode::BinauralHrtf,
            BinauralHrtfEngine::monitor_mode,
        )
    }

    pub fn set_monitor_mode(&mut self, mode: BinauralMonitorMode) {
        if let Some(binaural) = self.binaural_engine.as_deref_mut() {
            binaural.set_monitor_mode(mode);
        }
    }

    pub fn set_source_params(&mut self, params: HoaSourceParams) {
        self.source_params = params;
        if let Some(hoa) = self.hoa_engine.as_deref_mut() {
            hoa.set_source_params(params);
        }
        let focus = SpatialDirection::new(
            params.direction.azimuth_deg,
            params.direction.elevation_deg,
            2.0,
        );
        if let Some(binaural) = self.binaural_engine.as_deref_mut() {
            let _ = binaural.set_focus_direction(focus);
        }
    }

    pub fn set_rotation_angles(&mut self, angles: HoaRotationAngles) {
        self.rotation_angles = angles.sanitized();
        if let Some(hoa) = self.hoa_engine.as_deref_mut() {
            hoa.set_rotation_angles(self.rotation_angles);
        }
    }

    pub fn set_lfe_config(&mut self, config: LfeCrossoverConfig) {
        if let Some(binaural) = self.binaural_engine.as_deref_mut()
            && binaural.set_lfe_config(config).is_ok()
        {
            self.lfe_config = config;
        }
    }

    pub fn set_hrtf_config(&mut self, config: AnalyticHrtfConfig) {
        if let Some(binaural) = self.binaural_engine.as_deref_mut()
            && binaural.set_hrtf_config(config).is_ok()
        {
            self.hrtf_config = config;
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_SOURCE_AZIMUTH_DEG => {
                self.source_params.direction = SphericalDirection::new(
                    value.clamp(-180.0, 180.0),
                    self.source_params.direction.elevation_deg,
                );
                self.set_source_params(self.source_params);
                true
            }
            HASH_SOURCE_ELEVATION_DEG => {
                self.source_params.direction = SphericalDirection::new(
                    self.source_params.direction.azimuth_deg,
                    value.clamp(-90.0, 90.0),
                );
                self.set_source_params(self.source_params);
                true
            }
            HASH_SOURCE_SPREAD => {
                self.source_params.spread = value.clamp(0.0, 1.0);
                if let Some(hoa) = self.hoa_engine.as_deref_mut() {
                    hoa.set_source_params(self.source_params);
                }
                true
            }
            HASH_YAW_DEG => {
                self.rotation_angles.yaw_deg = value.clamp(-180.0, 180.0);
                if let Some(hoa) = self.hoa_engine.as_deref_mut() {
                    hoa.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_PITCH_DEG => {
                self.rotation_angles.pitch_deg = value.clamp(-90.0, 90.0);
                if let Some(hoa) = self.hoa_engine.as_deref_mut() {
                    hoa.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_ROLL_DEG => {
                self.rotation_angles.roll_deg = value.clamp(-180.0, 180.0);
                if let Some(hoa) = self.hoa_engine.as_deref_mut() {
                    hoa.set_rotation_angles(self.rotation_angles);
                }
                true
            }
            HASH_EXTERNALIZATION => {
                let mut cfg = self.hrtf_config;
                cfg.externalization = value.clamp(0.0, 1.0);
                self.set_hrtf_config(cfg);
                true
            }
            HASH_PINNA_STRENGTH => {
                let mut cfg = self.hrtf_config;
                cfg.pinna_strength = value.clamp(0.0, 1.5);
                self.set_hrtf_config(cfg);
                true
            }
            HASH_LFE_CUTOFF_HZ => {
                let mut cfg = self.lfe_config;
                cfg.cutoff_hz = value.clamp(60.0, 120.0);
                self.set_lfe_config(cfg);
                true
            }
            HASH_LFE_GAIN_DB => {
                let mut cfg = self.lfe_config;
                cfg.lfe_gain_db = value.clamp(-24.0, 12.0);
                self.set_lfe_config(cfg);
                true
            }
            HASH_LFE_BYPASS => {
                let mut cfg = self.lfe_config;
                cfg.bypass = value >= 0.5;
                self.set_lfe_config(cfg);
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
        if param_hash == HASH_MONITOR_MODE {
            let mode = match index {
                0 => BinauralMonitorMode::BinauralHrtf,
                _ => BinauralMonitorMode::DownmixStereo,
            };
            self.set_monitor_mode(mode);
            return true;
        }
        false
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
                out_l[i] = sanitize_f64(in_l[i]);
                out_r[i] = sanitize_f64(in_r[i]);
            }
            return;
        }

        let mut offset = start;
        while offset < limit {
            let chunk = (limit - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let l = sanitize_f64(in_l[offset + i]);
                let r = sanitize_f64(in_r[offset + i]);
                self.scratch_mono[i] = sanitize_f64(0.5 * (l + r)) as f32;
            }
            self.process_chunk_internal(chunk);
            for i in 0..chunk {
                out_l[offset + i] = sanitize_f64(self.scratch_out_l[i]);
                out_r[offset + i] = sanitize_f64(self.scratch_out_r[i]);
            }
            offset += chunk;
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

        let mut offset = start;
        while offset < limit {
            let chunk = (limit - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                let l = sanitize_f32(in_l[offset + i]);
                let r = sanitize_f32(in_r[offset + i]);
                self.scratch_mono[i] = sanitize_f32(0.5 * (l + r));
            }
            self.process_chunk_internal(chunk);
            for i in 0..chunk {
                out_l[offset + i] = sanitize_f32(self.scratch_out_l[i] as f32);
                out_r[offset + i] = sanitize_f32(self.scratch_out_r[i] as f32);
            }
            offset += chunk;
        }
    }

    fn process_chunk_internal(&mut self, chunk: usize) {
        let (Some(hoa_engine), Some(binaural_engine)) = (
            self.hoa_engine.as_deref_mut(),
            self.binaural_engine.as_deref_mut(),
        ) else {
            for i in 0..chunk {
                let s = f64::from(self.scratch_mono[i]);
                self.scratch_out_l[i] = s;
                self.scratch_out_r[i] = s;
            }
            return;
        };

        let hoa_snap = hoa_engine.process_mono_block(
            &self.scratch_mono[..chunk],
            &mut self.scratch_hoa[..chunk],
            &mut self.scratch_spk704[..chunk],
        );

        for i in 0..chunk {
            let spk704 = self.scratch_spk704[i];
            let lfe = f64::from(self.scratch_mono[i]) * self.lfe_send_gain;
            self.scratch_spk714[i] = [
                f64::from(spk704[0]),
                f64::from(spk704[1]),
                f64::from(spk704[2]),
                lfe,
                f64::from(spk704[3]),
                f64::from(spk704[4]),
                f64::from(spk704[5]),
                f64::from(spk704[6]),
                f64::from(spk704[7]),
                f64::from(spk704[8]),
                f64::from(spk704[9]),
                f64::from(spk704[10]),
            ];
        }

        let bin_snap = match binaural_engine.process_block(
            &self.scratch_spk714[..chunk],
            &mut self.scratch_out_l[..chunk],
            &mut self.scratch_out_r[..chunk],
        ) {
            Ok(snap) => snap,
            Err(_) => {
                for i in 0..chunk {
                    self.scratch_out_l[i] = 0.0;
                    self.scratch_out_r[i] = 0.0;
                }
                self.last_telemetry.binaural
            }
        };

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

        self.last_telemetry = SpatialStudioTelemetrySnapshot {
            binaural: bin_snap,
            speaker_rms,
            total_hoa_energy: hoa_snap.total_hoa_energy,
            total_speaker_energy: hoa_snap.total_speaker_energy,
        };
    }
}

#[inline]
fn sanitize_f64(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample.clamp(-16.0, 16.0))
    } else {
        0.0
    }
}

#[inline]
fn sanitize_f32(sample: f32) -> f32 {
    if sample.is_finite() {
        let clamped = sample.clamp(-16.0, 16.0);
        if clamped.abs() < 1e-30 { 0.0 } else { clamped }
    } else {
        0.0
    }
}
