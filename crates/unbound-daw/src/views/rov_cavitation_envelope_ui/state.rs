use super::copy::{THRUSTER_MOUNT_LABELS_ZH, copy_value};

pub const W4_MAX_DRAW2D_OPS: usize = 1150;
pub const MAX_THRUSTER_CHANNELS: usize = 8;
pub const MAX_DEMON_BINS: usize = 64;
pub const ISO17208_THIRD_OCTAVE_BANDS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RovCavitationStageVm {
    Silent,
    Incipient,
    Developed,
    SuperCavitation,
}

impl RovCavitationStageVm {
    pub const fn copy_key(self) -> &'static str {
        match self {
            Self::Silent => "stage_silent",
            Self::Incipient => "stage_incipient",
            Self::Developed => "stage_developed",
            Self::SuperCavitation => "stage_super",
        }
    }

    pub fn label_zh(self) -> &'static str {
        copy_value(self.copy_key())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RovCavitationViewport {
    pub width: f32,
    pub height: f32,
}

impl RovCavitationViewport {
    pub const fn standard() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RovThrusterChannelVm {
    pub thruster_id: u8,
    pub mount_label_zh: String,
    pub rpm: f32,
    pub shaft_rate_hz: f32,
    pub bpf_hz: f32,
    pub cavitation_number: f32,
    pub inception_sigma_threshold: f32,
    pub envelope_modulation_index: f32,
    pub stage: RovCavitationStageVm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RovCavitationTelemetryFrame {
    pub vessel_tag: String,
    pub has_telemetry: bool,
    pub depth_m: f32,
    pub range_m: f32,
    pub broadband_sl_db: f32,
    pub lloyd_mirror_corr_db: f32,
    pub third_octave_sl_db: [f32; ISO17208_THIRD_OCTAVE_BANDS],
    pub demon_bins: Vec<f32>,
    pub thrusters: Vec<RovThrusterChannelVm>,
}

impl RovCavitationTelemetryFrame {
    pub fn empty(vessel_tag: impl Into<String>) -> Self {
        Self {
            vessel_tag: vessel_tag.into(),
            has_telemetry: false,
            depth_m: 0.0,
            range_m: 0.0,
            broadband_sl_db: 0.0,
            lloyd_mirror_corr_db: 0.0,
            third_octave_sl_db: [0.0; ISO17208_THIRD_OCTAVE_BANDS],
            demon_bins: Vec::new(),
            thrusters: Vec::new(),
        }
    }

    pub fn full_load_fixture(super_alert: bool) -> Self {
        let mut thrusters = Vec::with_capacity(MAX_THRUSTER_CHANNELS);
        for (idx, mount_label) in THRUSTER_MOUNT_LABELS_ZH
            .iter()
            .enumerate()
            .take(MAX_THRUSTER_CHANNELS)
        {
            let thruster_id = (idx + 1) as u8;
            let mount_label_zh = String::from(*mount_label);
            let rpm = 960.0 + (idx as f32) * 140.0;
            let shaft_rate_hz = rpm / 60.0;
            let blade_count = if idx < 4 { 4.0 } else { 3.0 };
            let bpf_hz = shaft_rate_hz * blade_count;
            let inception_sigma_threshold = 1.45;
            let (cavitation_number, modulation_index, stage) = if super_alert && idx == 0 {
                (0.58, 0.86, RovCavitationStageVm::SuperCavitation)
            } else if idx % 4 == 1 {
                (0.96, 0.58, RovCavitationStageVm::Developed)
            } else if idx % 4 == 2 {
                (1.32, 0.34, RovCavitationStageVm::Incipient)
            } else {
                (2.15, 0.12, RovCavitationStageVm::Silent)
            };
            thrusters.push(RovThrusterChannelVm {
                thruster_id,
                mount_label_zh,
                rpm,
                shaft_rate_hz,
                bpf_hz,
                cavitation_number,
                inception_sigma_threshold,
                envelope_modulation_index: modulation_index,
                stage,
            });
        }

        let mut third_octave_sl_db = [0.0_f32; ISO17208_THIRD_OCTAVE_BANDS];
        for (idx, slot) in third_octave_sl_db.iter_mut().enumerate() {
            let norm = idx as f32 / (ISO17208_THIRD_OCTAVE_BANDS as f32);
            let hump = (-((norm - 0.55) * 3.4).powi(2)).exp() * 24.0;
            let alert_boost = if super_alert { 9.5 } else { 0.0 };
            *slot = 118.0 + hump + alert_boost - norm * 8.0;
        }

        let mut demon_bins = Vec::with_capacity(MAX_DEMON_BINS);
        for idx in 0..MAX_DEMON_BINS {
            let norm = idx as f32 / (MAX_DEMON_BINS as f32);
            let base = 0.12 + 0.08 * (1.0 - norm);
            let sr_peak = (-((norm - 0.16) * 24.0).powi(2)).exp() * 0.48;
            let bpf_peak =
                (-((norm - 0.48) * 20.0).powi(2)).exp() * if super_alert { 0.86 } else { 0.64 };
            let bpf2_peak = (-((norm - 0.80) * 22.0).powi(2)).exp() * 0.36;
            demon_bins.push((base + sr_peak + bpf_peak + bpf2_peak).clamp(0.0, 1.0));
        }

        Self {
            vessel_tag: String::from("深海一号作业潜器"),
            has_telemetry: true,
            depth_m: 1480.0,
            range_m: 25.0,
            broadband_sl_db: if super_alert { 164.8 } else { 149.2 },
            lloyd_mirror_corr_db: 2.4,
            third_octave_sl_db,
            demon_bins,
            thrusters,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RovCavitationEnvelopeViewState {
    pub selected_thruster_id: u8,
    pub selected_theme_index: u8,
    pub show_lloyd_correction: bool,
    pub show_inception_threshold: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RovCavitationRenderStats {
    pub total_commands: usize,
    pub thrusters_rendered: usize,
    pub demon_bins_rendered: usize,
    pub iso_bands_rendered: usize,
    pub within_budget: bool,
}

pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

pub fn sanitize_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
