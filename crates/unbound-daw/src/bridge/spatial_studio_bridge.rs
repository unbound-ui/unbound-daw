use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::spatial_bed_model::{
    BedLayoutKind as CoreBedLayoutKind, SpatialStudioProjectState,
};
use unbound_daw_dsp::ambisonics_hoa_dsp::{HoaRotationAngles, HoaSourceParams, SphericalDirection};
use unbound_daw_dsp::binaural_hrtf_dsp::{
    BinauralMonitorMode, BinauralTelemetrySnapshot, CHANNELS_ATMOS_714, LfeCrossoverConfig,
};
use unbound_daw_dsp::nodes::spatial_studio_adapter::{
    SpatialStudioNode, SpatialStudioTelemetrySnapshot,
};

use crate::views::spatial_dome_ui::{
    BedLayoutKind as W4BedLayoutKind, SpatialDomeUiState, SphericalPosition as W4SphericalPosition,
};
use crate::views::surround_matrix_ui::{
    BedLayoutMode as W5BedLayoutMode, LfeCrossoverHz, MonitorOutputMode, SpeakerSlotId,
    SurroundMatrixState,
};

pub struct SpatialStudioLockFreeBridge {
    source_azimuth_bits: AtomicU32,
    source_elevation_bits: AtomicU32,
    source_spread_bits: AtomicU32,
    yaw_bits: AtomicU32,
    pitch_bits: AtomicU32,
    roll_bits: AtomicU32,
    monitor_mode_index: AtomicU8,
    lfe_cutoff_hz: AtomicU32,
    lfe_gain_db_bits: AtomicU32,
    lfe_bypass: AtomicBool,
    param_revision: AtomicU64,
    itd_us_bits: AtomicU32,
    ild_4khz_db_bits: AtomicU32,
    pinna_notch_hz_bits: AtomicU32,
    binaural_rms_l_bits: AtomicU32,
    binaural_rms_r_bits: AtomicU32,
    downmix_rms_l_bits: AtomicU32,
    downmix_rms_r_bits: AtomicU32,
    phase_correlation_bits: AtomicU32,
    lfe_rms_bits: AtomicU32,
    speaker_rms_bits: [AtomicU32; CHANNELS_ATMOS_714],
    telemetry_sequence: AtomicU64,
}

impl Default for SpatialStudioLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            source_azimuth_bits: AtomicU32::new(0.0_f32.to_bits()),
            source_elevation_bits: AtomicU32::new(0.0_f32.to_bits()),
            source_spread_bits: AtomicU32::new(0.15_f32.to_bits()),
            yaw_bits: AtomicU32::new(0.0_f32.to_bits()),
            pitch_bits: AtomicU32::new(0.0_f32.to_bits()),
            roll_bits: AtomicU32::new(0.0_f32.to_bits()),
            monitor_mode_index: AtomicU8::new(0),
            lfe_cutoff_hz: AtomicU32::new(80),
            lfe_gain_db_bits: AtomicU32::new(0.0_f32.to_bits()),
            lfe_bypass: AtomicBool::new(false),
            param_revision: AtomicU64::new(0),
            itd_us_bits: AtomicU32::new(0.0_f32.to_bits()),
            ild_4khz_db_bits: AtomicU32::new(0.0_f32.to_bits()),
            pinna_notch_hz_bits: AtomicU32::new(7_000.0_f32.to_bits()),
            binaural_rms_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            binaural_rms_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            downmix_rms_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            downmix_rms_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            phase_correlation_bits: AtomicU32::new(0.0_f32.to_bits()),
            lfe_rms_bits: AtomicU32::new(0.0_f32.to_bits()),
            speaker_rms_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            telemetry_sequence: AtomicU64::new(0),
        }
    }

    pub fn push_source_pose(&self, azimuth_deg: f32, elevation_deg: f32, spread: f32) {
        self.source_azimuth_bits.store(
            sanitize_f32(azimuth_deg).clamp(-180.0, 180.0).to_bits(),
            Ordering::Relaxed,
        );
        self.source_elevation_bits.store(
            sanitize_f32(elevation_deg).clamp(-90.0, 90.0).to_bits(),
            Ordering::Relaxed,
        );
        self.source_spread_bits.store(
            sanitize_f32(spread).clamp(0.0, 1.0).to_bits(),
            Ordering::Relaxed,
        );
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    pub fn push_hoa_rotation(&self, yaw_deg: f32, pitch_deg: f32, roll_deg: f32) {
        self.yaw_bits.store(
            sanitize_f32(yaw_deg).clamp(-180.0, 180.0).to_bits(),
            Ordering::Relaxed,
        );
        self.pitch_bits.store(
            sanitize_f32(pitch_deg).clamp(-90.0, 90.0).to_bits(),
            Ordering::Relaxed,
        );
        self.roll_bits.store(
            sanitize_f32(roll_deg).clamp(-180.0, 180.0).to_bits(),
            Ordering::Relaxed,
        );
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    pub fn push_monitor_mode(&self, mode: BinauralMonitorMode) {
        let idx = match mode {
            BinauralMonitorMode::BinauralHrtf => 0,
            BinauralMonitorMode::DownmixStereo => 1,
        };
        self.monitor_mode_index.store(idx, Ordering::Relaxed);
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    pub fn push_lfe_config(&self, cutoff_hz: u32, gain_db: f32, bypass: bool) {
        let clamped_cutoff = match cutoff_hz {
            0..=70 => 60,
            71..=90 => 80,
            91..=110 => 100,
            _ => 120,
        };
        self.lfe_cutoff_hz.store(clamped_cutoff, Ordering::Relaxed);
        self.lfe_gain_db_bits.store(
            sanitize_f32(gain_db).clamp(-24.0, 12.0).to_bits(),
            Ordering::Relaxed,
        );
        self.lfe_bypass.store(bypass, Ordering::Relaxed);
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    pub fn apply_params_to_dsp(&self, node: &mut SpatialStudioNode) {
        let _ = self.param_revision.load(Ordering::Acquire);
        let az = f64::from(f32::from_bits(
            self.source_azimuth_bits.load(Ordering::Relaxed),
        ));
        let el = f64::from(f32::from_bits(
            self.source_elevation_bits.load(Ordering::Relaxed),
        ));
        let spread = f64::from(f32::from_bits(
            self.source_spread_bits.load(Ordering::Relaxed),
        ));
        node.set_source_params(HoaSourceParams {
            direction: SphericalDirection::new(az, el),
            spread,
            gain: 1.0,
        });

        let yaw = f64::from(f32::from_bits(self.yaw_bits.load(Ordering::Relaxed)));
        let pitch = f64::from(f32::from_bits(self.pitch_bits.load(Ordering::Relaxed)));
        let roll = f64::from(f32::from_bits(self.roll_bits.load(Ordering::Relaxed)));
        node.set_rotation_angles(HoaRotationAngles::new(yaw, pitch, roll));

        let mode = match self.monitor_mode_index.load(Ordering::Relaxed) {
            0 => BinauralMonitorMode::BinauralHrtf,
            _ => BinauralMonitorMode::DownmixStereo,
        };
        node.set_monitor_mode(mode);

        node.set_lfe_config(LfeCrossoverConfig {
            cutoff_hz: f64::from(self.lfe_cutoff_hz.load(Ordering::Relaxed)),
            lfe_gain_db: f64::from(f32::from_bits(
                self.lfe_gain_db_bits.load(Ordering::Relaxed),
            )),
            bypass: self.lfe_bypass.load(Ordering::Relaxed),
        });
    }

    pub fn publish_telemetry_rt(&self, snap: &SpatialStudioTelemetrySnapshot) {
        self.itd_us_bits.store(
            sanitize_f32(snap.binaural.itd_us as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.ild_4khz_db_bits.store(
            sanitize_f32(snap.binaural.ild_4khz_db as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.pinna_notch_hz_bits.store(
            sanitize_f32(snap.binaural.pinna_notch_hz as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.binaural_rms_l_bits.store(
            sanitize_f32(snap.binaural.binaural_rms_l as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.binaural_rms_r_bits.store(
            sanitize_f32(snap.binaural.binaural_rms_r as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.downmix_rms_l_bits.store(
            sanitize_f32(snap.binaural.downmix_rms_l as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.downmix_rms_r_bits.store(
            sanitize_f32(snap.binaural.downmix_rms_r as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.phase_correlation_bits.store(
            sanitize_f32(snap.binaural.phase_correlation as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.lfe_rms_bits.store(
            sanitize_f32(snap.binaural.lfe_rms as f32).to_bits(),
            Ordering::Relaxed,
        );
        for (slot, &rms) in self.speaker_rms_bits.iter().zip(snap.speaker_rms.iter()) {
            slot.store(sanitize_f32(rms).to_bits(), Ordering::Relaxed);
        }
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn read_telemetry_ui(&self) -> (u64, SpatialStudioTelemetrySnapshot) {
        let seq = self.telemetry_sequence.load(Ordering::Acquire);
        let mut speaker_rms = [0.0_f32; CHANNELS_ATMOS_714];
        for (idx, slot) in self.speaker_rms_bits.iter().enumerate() {
            speaker_rms[idx] = f32::from_bits(slot.load(Ordering::Relaxed));
        }
        let binaural = BinauralTelemetrySnapshot {
            itd_us: f64::from(f32::from_bits(self.itd_us_bits.load(Ordering::Relaxed))),
            ild_4khz_db: f64::from(f32::from_bits(
                self.ild_4khz_db_bits.load(Ordering::Relaxed),
            )),
            pinna_notch_hz: f64::from(f32::from_bits(
                self.pinna_notch_hz_bits.load(Ordering::Relaxed),
            )),
            binaural_rms_l: f64::from(f32::from_bits(
                self.binaural_rms_l_bits.load(Ordering::Relaxed),
            )),
            binaural_rms_r: f64::from(f32::from_bits(
                self.binaural_rms_r_bits.load(Ordering::Relaxed),
            )),
            downmix_rms_l: f64::from(f32::from_bits(
                self.downmix_rms_l_bits.load(Ordering::Relaxed),
            )),
            downmix_rms_r: f64::from(f32::from_bits(
                self.downmix_rms_r_bits.load(Ordering::Relaxed),
            )),
            phase_correlation: f64::from(f32::from_bits(
                self.phase_correlation_bits.load(Ordering::Relaxed),
            )),
            lfe_rms: f64::from(f32::from_bits(self.lfe_rms_bits.load(Ordering::Relaxed))),
            processed_frames: seq,
        };
        (
            seq,
            SpatialStudioTelemetrySnapshot {
                binaural,
                speaker_rms,
                total_hoa_energy: 0.0,
                total_speaker_energy: 0.0,
            },
        )
    }
}

#[must_use]
pub const fn w4_layout_from_core(layout: CoreBedLayoutKind) -> W4BedLayoutKind {
    match layout {
        CoreBedLayoutKind::Stereo20 => W4BedLayoutKind::Stereo20,
        CoreBedLayoutKind::Surround51 => W4BedLayoutKind::Surround51,
        CoreBedLayoutKind::Atmos714 => W4BedLayoutKind::Atmos714,
    }
}

#[must_use]
pub const fn w5_layout_from_core(layout: CoreBedLayoutKind) -> W5BedLayoutMode {
    match layout {
        CoreBedLayoutKind::Stereo20 => W5BedLayoutMode::Stereo20,
        CoreBedLayoutKind::Surround51 => W5BedLayoutMode::Surround51,
        CoreBedLayoutKind::Atmos714 => W5BedLayoutMode::Atmos714,
    }
}

pub fn sync_views_from_spatial_project_state(
    project_state: &SpatialStudioProjectState,
    dome: &mut SpatialDomeUiState,
    matrix: &mut SurroundMatrixState,
) {
    dome.layout_kind = w4_layout_from_core(project_state.master_bed_layout);
    matrix.bed_layout = w5_layout_from_core(project_state.master_bed_layout);
    matrix.lfe.bypassed = !project_state.lfe_management.enabled;
    matrix.lfe.send_gain_db = (project_state.lfe_management.lfe_gain_db as f32).clamp(-12.0, 10.0);
    matrix.lfe.crossover = match project_state.lfe_management.cutoff_hz {
        0..=70 => LfeCrossoverHz::Hz60,
        71..=90 => LfeCrossoverHz::Hz80,
        91..=110 => LfeCrossoverHz::Hz100,
        _ => LfeCrossoverHz::Hz120,
    };

    if let Some(first_obj) = project_state.objects.values().next() {
        if let Some(dome_obj) = dome.objects.first_mut() {
            dome_obj.position = W4SphericalPosition::clamped(
                first_obj.default_position.azimuth_deg,
                first_obj.default_position.elevation_deg,
                first_obj.default_position.distance_m,
            );
            dome_obj.spread = first_obj.default_spread.clamp(0.0, 1.0) as f32;
        }
        matrix.binaural.focus_azimuth_deg = first_obj
            .default_position
            .azimuth_deg
            .round()
            .clamp(-180.0, 180.0) as i16;
        matrix.binaural.focus_elevation_deg = first_obj
            .default_position
            .elevation_deg
            .round()
            .clamp(-90.0, 90.0) as i16;
    }
}

pub fn feed_spatial_telemetry_to_matrix(
    snap: &SpatialStudioTelemetrySnapshot,
    matrix: &mut SurroundMatrixState,
) {
    matrix.binaural.phase_correlation =
        sanitize_f32(snap.binaural.phase_correlation as f32).clamp(-1.0, 1.0);
    let lfe_db = linear_to_dbfs(snap.binaural.lfe_rms as f32);
    matrix.lfe.lfe_peak_db = lfe_db;

    for slot in SpeakerSlotId::ALL {
        let rms = snap.speaker_rms[slot.index()];
        let rms_db = linear_to_dbfs(rms);
        if let Some(meter) = matrix.channels.get_mut(&slot) {
            meter.rms_db = rms_db;
            meter.peak_db = (rms_db + 2.5).min(0.0);
            meter.peak_hold_db = meter.peak_hold_db.max(meter.peak_db);
            meter.energy_norm = ((rms_db + 60.0) / 60.0).clamp(0.0, 1.0);
            meter.clipped = rms >= 0.999;
        }
    }
}

#[must_use]
pub const fn dsp_monitor_mode_from_w5(mode: MonitorOutputMode) -> BinauralMonitorMode {
    match mode {
        MonitorOutputMode::BinauralHrtf => BinauralMonitorMode::BinauralHrtf,
        MonitorOutputMode::DownmixReference => BinauralMonitorMode::DownmixStereo,
    }
}

#[inline]
fn linear_to_dbfs(linear: f32) -> f32 {
    let safe = sanitize_f32(linear).abs();
    if safe <= 1e-6 {
        -60.0
    } else {
        (20.0 * safe.log10()).clamp(-60.0, 0.0)
    }
}

#[inline]
fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}
