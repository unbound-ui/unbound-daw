use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY: &str = "convolution_reverb_studio_v1";
pub const CONVOLUTION_REVERB_SCHEMA_VERSION: u32 = 1;
pub const ABSORPTION_BANDS_HZ: [f64; 6] = [125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0];

pub const MIN_PRE_DELAY_MS: f64 = 0.0;
pub const MAX_PRE_DELAY_MS: f64 = 500.0;
pub const MIN_TIME_STRETCH_RATIO: f64 = 0.25;
pub const MAX_TIME_STRETCH_RATIO: f64 = 4.0;
pub const MIN_EARLY_LATE_SPLIT_MS: f64 = 10.0;
pub const MAX_EARLY_LATE_SPLIT_MS: f64 = 250.0;
pub const MIN_EARLY_GAIN_DB: f64 = -60.0;
pub const MAX_EARLY_GAIN_DB: f64 = 12.0;
pub const MIN_LATE_GAIN_DB: f64 = -60.0;
pub const MAX_LATE_GAIN_DB: f64 = 12.0;
pub const MIN_STEREO_WIDTH_PCT: f64 = 0.0;
pub const MAX_STEREO_WIDTH_PCT: f64 = 200.0;
pub const MIN_LOW_CUT_HZ: f64 = 20.0;
pub const MAX_LOW_CUT_HZ: f64 = 2_000.0;
pub const MIN_HIGH_CUT_HZ: f64 = 1_000.0;
pub const MAX_HIGH_CUT_HZ: f64 = 20_000.0;
pub const MIN_CURVE: f64 = -1.0;
pub const MAX_CURVE: f64 = 1.0;

pub const MIN_ALPHA: f64 = 0.01;
pub const MAX_ALPHA: f64 = 0.99;
pub const MIN_ROOM_LENGTH_M: f64 = 2.0;
pub const MAX_ROOM_LENGTH_M: f64 = 120.0;
pub const MIN_ROOM_WIDTH_M: f64 = 2.0;
pub const MAX_ROOM_WIDTH_M: f64 = 80.0;
pub const MIN_ROOM_HEIGHT_M: f64 = 2.0;
pub const MAX_ROOM_HEIGHT_M: f64 = 50.0;
pub const WALL_CLEARANCE_M: f64 = 0.1;
pub const MIN_EAR_SPACING_M: f64 = 0.05;
pub const MAX_EAR_SPACING_M: f64 = 0.50;
pub const MIN_AIR_ABSORPTION_SCALE: f64 = 0.0;
pub const MAX_AIR_ABSORPTION_SCALE: f64 = 3.0;
pub const MIN_DIFFUSION_PCT: f64 = 0.0;
pub const MAX_DIFFUSION_PCT: f64 = 100.0;

pub const MIN_MOD_RATE_HZ: f64 = 0.0;
pub const MAX_MOD_RATE_HZ: f64 = 10.0;
pub const MIN_MOD_DEPTH_CENTS: f64 = 0.0;
pub const MAX_MOD_DEPTH_CENTS: f64 = 50.0;
pub const MIN_SHIMMER_MIX_PCT: f64 = 0.0;
pub const MAX_SHIMMER_MIX_PCT: f64 = 100.0;
pub const MIN_SHIMMER_SEMITONES: i8 = -12;
pub const MAX_SHIMMER_SEMITONES: i8 = 24;
pub const MIN_DUCKING_THRESHOLD_DB: f64 = -60.0;
pub const MAX_DUCKING_THRESHOLD_DB: f64 = 0.0;
pub const MIN_DUCKING_DEPTH_DB: f64 = 0.0;
pub const MAX_DUCKING_DEPTH_DB: f64 = 36.0;
pub const MIN_DUCKING_RELEASE_MS: f64 = 10.0;
pub const MAX_DUCKING_RELEASE_MS: f64 = 2_000.0;
pub const MIN_DRY_WET_PCT: f64 = 0.0;
pub const MAX_DRY_WET_PCT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IrChannelTopology {
    Mono,
    Stereo,
    TrueStereo4Ch,
}

impl IrChannelTopology {
    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::TrueStereo4Ch => 4,
        }
    }

    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道脉冲",
            Self::Stereo => "双声道立体声",
            Self::TrueStereo4Ch => "真立体声四通道矩阵",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SpacePresetKind {
    ConcertHall,
    ChamberRoom,
    Cathedral,
    StudioBooth,
    VintagePlate,
    SpringTank,
    CustomImported,
}

impl SpacePresetKind {
    #[must_use]
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::ConcertHall => "音乐厅",
            Self::ChamberRoom => "室内乐厅",
            Self::Cathedral => "大教堂",
            Self::StudioBooth => "录音棚与隔音间",
            Self::VintagePlate => "经典板式混响",
            Self::SpringTank => "复古弹簧混响",
            Self::CustomImported => "自定义实录脉冲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeNode {
    pub time_norm: f64,
    pub value_norm: f64,
    pub curve: f64,
}

impl EnvelopeNode {
    #[must_use]
    pub const fn new(time_norm: f64, value_norm: f64, curve: f64) -> Self {
        Self {
            time_norm,
            value_norm,
            curve,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrSculptParams {
    pub pre_delay_ms: f64,
    pub time_stretch_ratio: f64,
    pub reverse: bool,
    pub early_late_split_ms: f64,
    pub early_gain_db: f64,
    pub late_gain_db: f64,
    pub stereo_width_pct: f64,
    pub high_cut_hz: f64,
    pub low_cut_hz: f64,
    pub amp_envelope: Vec<EnvelopeNode>,
    pub filter_envelope: Vec<EnvelopeNode>,
}

impl IrSculptParams {
    #[must_use]
    pub fn unity_envelope() -> Vec<EnvelopeNode> {
        vec![
            EnvelopeNode::new(0.0, 1.0, 0.0),
            EnvelopeNode::new(1.0, 1.0, 0.0),
        ]
    }

    #[must_use]
    pub fn sample_envelope(nodes: &[EnvelopeNode], time_norm: f64) -> f64 {
        if nodes.is_empty() {
            return 1.0;
        }
        let target_t = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else if time_norm.is_sign_negative() {
            0.0
        } else {
            1.0
        };

        let mut sorted: Vec<EnvelopeNode> = nodes
            .iter()
            .filter(|node| {
                node.time_norm.is_finite() && node.value_norm.is_finite() && node.curve.is_finite()
            })
            .map(|node| EnvelopeNode {
                time_norm: node.time_norm.clamp(0.0, 1.0),
                value_norm: node.value_norm.clamp(0.0, 1.0),
                curve: node.curve.clamp(MIN_CURVE, MAX_CURVE),
            })
            .collect();

        if sorted.is_empty() {
            return 1.0;
        }

        sorted.sort_by(|a, b| a.time_norm.total_cmp(&b.time_norm));

        let Some(first) = sorted.first() else {
            return 1.0;
        };
        if target_t <= first.time_norm {
            return first.value_norm;
        }

        let Some(last) = sorted.last() else {
            return 1.0;
        };
        if target_t >= last.time_norm {
            return last.value_norm;
        }

        for pair in sorted.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if target_t >= left.time_norm && target_t <= right.time_norm {
                let span = right.time_norm - left.time_norm;
                if span <= 1e-12 {
                    return right.value_norm;
                }
                let local_t = ((target_t - left.time_norm) / span).clamp(0.0, 1.0);
                let shaped_t = if left.curve.abs() <= 1e-9 {
                    local_t
                } else {
                    let exponent = 2.0_f64.powf(left.curve * 2.0);
                    local_t.powf(exponent)
                };
                let interpolated =
                    left.value_norm + (right.value_norm - left.value_norm) * shaped_t;
                return interpolated.clamp(0.0, 1.0);
            }
        }

        last.value_norm
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceAbsorption6Band {
    pub bands_hz: [f64; 6],
    pub alpha: [f64; 6],
}

impl SurfaceAbsorption6Band {
    #[must_use]
    pub const fn new(alpha: [f64; 6]) -> Self {
        Self {
            bands_hz: ABSORPTION_BANDS_HZ,
            alpha,
        }
    }

    #[must_use]
    pub const fn wood_paneling() -> Self {
        Self::new([0.15, 0.11, 0.10, 0.07, 0.06, 0.07])
    }

    #[must_use]
    pub const fn acoustic_foam() -> Self {
        Self::new([0.18, 0.42, 0.72, 0.88, 0.92, 0.94])
    }

    #[must_use]
    pub const fn concrete() -> Self {
        Self::new([0.02, 0.02, 0.03, 0.03, 0.04, 0.05])
    }

    #[must_use]
    pub const fn velvet_curtain() -> Self {
        Self::new([0.14, 0.35, 0.55, 0.72, 0.70, 0.65])
    }

    #[must_use]
    pub const fn glass() -> Self {
        Self::new([0.18, 0.06, 0.04, 0.03, 0.02, 0.02])
    }

    #[must_use]
    pub const fn plaster() -> Self {
        Self::new([0.05, 0.06, 0.08, 0.09, 0.10, 0.12])
    }

    #[must_use]
    pub const fn stage_timber() -> Self {
        Self::new([0.18, 0.14, 0.10, 0.08, 0.07, 0.07])
    }

    #[must_use]
    pub const fn carpet_floor() -> Self {
        Self::new([0.08, 0.24, 0.57, 0.69, 0.71, 0.73])
    }

    #[must_use]
    pub const fn stone_vault() -> Self {
        Self::new([0.02, 0.02, 0.03, 0.04, 0.05, 0.06])
    }

    #[must_use]
    pub const fn audience_seating() -> Self {
        Self::new([0.39, 0.57, 0.80, 0.92, 0.92, 0.87])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticRoomSpec {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub source_pos_m: [f64; 3],
    pub listener_pos_m: [f64; 3],
    pub listener_ear_spacing_m: f64,
    pub walls: [SurfaceAbsorption6Band; 6],
    pub air_absorption_scale: f64,
    pub diffusion_pct: f64,
    pub seed: u64,
}

impl AcousticRoomSpec {
    #[must_use]
    pub fn volume_m3(&self) -> f64 {
        self.length_m * self.width_m * self.height_m
    }

    #[must_use]
    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.length_m * self.width_m
            + self.length_m * self.height_m
            + self.width_m * self.height_m)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReverbSendModParams {
    pub mod_rate_hz: f64,
    pub mod_depth_cents: f64,
    pub shimmer_mix_pct: f64,
    pub shimmer_semitones: i8,
    pub ducking_threshold_db: f64,
    pub ducking_depth_db: f64,
    pub ducking_release_ms: f64,
    pub dry_wet_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvolutionReverbPreset {
    pub id: String,
    pub name_zh: String,
    pub category_zh: String,
    pub description_zh: String,
    pub kind: SpacePresetKind,
    pub topology: IrChannelTopology,
    pub sculpt: IrSculptParams,
    pub room: AcousticRoomSpec,
    pub modulation: ReverbSendModParams,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvolutionReverbProjectState {
    pub schema_version: u32,
    pub active_preset_id: String,
    pub topology: IrChannelTopology,
    pub sculpt: IrSculptParams,
    pub room: AcousticRoomSpec,
    pub modulation: ReverbSendModParams,
    pub custom_presets: BTreeMap<String, ConvolutionReverbPreset>,
}

impl Default for ConvolutionReverbProjectState {
    fn default() -> Self {
        Self::default_concert_hall()
    }
}
