use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::ConvolutionReverbError;
use super::presets;

pub const CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY: &str = "convolution_reverb_studio_v1";
pub const CONVOLUTION_REVERB_SCHEMA_VERSION: u32 = 1;
pub const SURFACE_ABSORPTION_BANDS_HZ: [f64; 6] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];

pub const MIN_PRE_DELAY_MS: f64 = 0.0;
pub const MAX_PRE_DELAY_MS: f64 = 500.0;
pub const MIN_TIME_STRETCH_RATIO: f64 = 0.25;
pub const MAX_TIME_STRETCH_RATIO: f64 = 4.0;
pub const MIN_EARLY_LATE_SPLIT_MS: f64 = 5.0;
pub const MAX_EARLY_LATE_SPLIT_MS: f64 = 250.0;
pub const MIN_GAIN_DB: f64 = -60.0;
pub const MAX_GAIN_DB: f64 = 12.0;
pub const MIN_STEREO_WIDTH_PCT: f64 = 0.0;
pub const MAX_STEREO_WIDTH_PCT: f64 = 200.0;
pub const MIN_LOW_CUT_HZ: f64 = 20.0;
pub const MAX_LOW_CUT_HZ: f64 = 2000.0;
pub const MIN_HIGH_CUT_HZ: f64 = 1000.0;
pub const MAX_HIGH_CUT_HZ: f64 = 22000.0;
pub const MIN_CUTOFF_GAP_HZ: f64 = 100.0;

pub const MIN_ROOM_LENGTH_M: f64 = 2.0;
pub const MAX_ROOM_LENGTH_M: f64 = 120.0;
pub const MIN_ROOM_WIDTH_M: f64 = 2.0;
pub const MAX_ROOM_WIDTH_M: f64 = 100.0;
pub const MIN_ROOM_HEIGHT_M: f64 = 2.2;
pub const MAX_ROOM_HEIGHT_M: f64 = 60.0;
pub const ROOM_WALL_MARGIN_M: f64 = 0.15;
pub const MIN_EAR_SPACING_M: f64 = 0.10;
pub const MAX_EAR_SPACING_M: f64 = 0.40;
pub const MIN_SURFACE_ALPHA: f64 = 0.01;
pub const MAX_SURFACE_ALPHA: f64 = 0.99;
pub const MIN_AIR_ABSORPTION_SCALE: f64 = 0.0;
pub const MAX_AIR_ABSORPTION_SCALE: f64 = 3.0;
pub const MIN_DIFFUSION_PCT: f64 = 0.0;
pub const MAX_DIFFUSION_PCT: f64 = 100.0;

pub const MIN_MOD_RATE_HZ: f64 = 0.05;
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
pub const MAX_DUCKING_RELEASE_MS: f64 = 2000.0;
pub const MIN_DRY_WET_PCT: f64 = 0.0;
pub const MAX_DRY_WET_PCT: f64 = 100.0;

fn ensure_finite(value: f64, field: &str) -> Result<f64, ConvolutionReverbError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ConvolutionReverbError::NonFiniteValue {
            field: field.to_string(),
        })
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum IrChannelTopology {
    Mono,
    Stereo,
    #[default]
    TrueStereo4Ch,
}

impl IrChannelTopology {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::TrueStereo4Ch => 4,
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "常规立体声",
            Self::TrueStereo4Ch => "真立体声四通道",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum SpacePresetKind {
    #[default]
    ConcertHall,
    ChamberRoom,
    Cathedral,
    StudioBooth,
    VintagePlate,
    SpringTank,
    CustomImported,
}

impl SpacePresetKind {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::ConcertHall => "音乐厅",
            Self::ChamberRoom => "室内乐厅",
            Self::Cathedral => "大教堂",
            Self::StudioBooth => "录音棚",
            Self::VintagePlate => "经典钢板",
            Self::SpringTank => "复古弹簧",
            Self::CustomImported => "自定义导入",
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
    pub const fn new(time_norm: f64, value_norm: f64, curve: f64) -> Self {
        Self {
            time_norm,
            value_norm,
            curve,
        }
    }

    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        self.time_norm =
            ensure_finite(self.time_norm, &format!("{prefix}.time_norm"))?.clamp(0.0, 1.0);
        self.value_norm =
            ensure_finite(self.value_norm, &format!("{prefix}.value_norm"))?.clamp(0.0, 1.0);
        self.curve = ensure_finite(self.curve, &format!("{prefix}.curve"))?.clamp(-1.0, 1.0);
        Ok(())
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

impl Default for IrSculptParams {
    fn default() -> Self {
        Self {
            pre_delay_ms: 22.0,
            time_stretch_ratio: 1.0,
            reverse: false,
            early_late_split_ms: 65.0,
            early_gain_db: 0.0,
            late_gain_db: 0.0,
            stereo_width_pct: 100.0,
            high_cut_hz: 14500.0,
            low_cut_hz: 80.0,
            amp_envelope: vec![
                EnvelopeNode::new(0.0, 1.0, 0.0),
                EnvelopeNode::new(0.35, 0.85, 0.15),
                EnvelopeNode::new(1.0, 0.0, 0.35),
            ],
            filter_envelope: vec![
                EnvelopeNode::new(0.0, 1.0, 0.0),
                EnvelopeNode::new(0.5, 0.72, 0.2),
                EnvelopeNode::new(1.0, 0.35, 0.25),
            ],
        }
    }
}

impl IrSculptParams {
    pub fn sample_envelope(nodes: &[EnvelopeNode], time_norm: f64) -> f64 {
        if nodes.is_empty() {
            return 1.0;
        }
        let t = if time_norm.is_finite() {
            time_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut sanitized: Vec<(usize, EnvelopeNode)> = nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| {
                let tn = if node.time_norm.is_finite() {
                    node.time_norm.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let vn = if node.value_norm.is_finite() {
                    node.value_norm.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cv = if node.curve.is_finite() {
                    node.curve.clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                (idx, EnvelopeNode::new(tn, vn, cv))
            })
            .collect();

        sanitized.sort_by(|(idx_a, a), (idx_b, b)| {
            a.time_norm
                .total_cmp(&b.time_norm)
                .then_with(|| idx_a.cmp(idx_b))
        });

        let Some((_, first)) = sanitized.first() else {
            return 1.0;
        };
        if sanitized.len() == 1 || t <= first.time_norm {
            return first.value_norm;
        }
        let Some((_, last)) = sanitized.last() else {
            return 1.0;
        };
        if t >= last.time_norm {
            return last.value_norm;
        }

        for pair in sanitized.windows(2) {
            let a = pair[0].1;
            let b = pair[1].1;
            if t >= a.time_norm && t <= b.time_norm {
                let span = b.time_norm - a.time_norm;
                if span <= f64::EPSILON {
                    return b.value_norm;
                }
                let u = ((t - a.time_norm) / span).clamp(0.0, 1.0);
                let shaped = if a.curve.abs() <= f64::EPSILON {
                    u
                } else {
                    let exponent = 2.0_f64.powf(a.curve * 2.0);
                    u.powf(exponent)
                };
                return (a.value_norm + (b.value_norm - a.value_norm) * shaped).clamp(0.0, 1.0);
            }
        }

        last.value_norm
    }

    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        self.pre_delay_ms = ensure_finite(self.pre_delay_ms, &format!("{prefix}.pre_delay_ms"))?
            .clamp(MIN_PRE_DELAY_MS, MAX_PRE_DELAY_MS);
        self.time_stretch_ratio = ensure_finite(
            self.time_stretch_ratio,
            &format!("{prefix}.time_stretch_ratio"),
        )?
        .clamp(MIN_TIME_STRETCH_RATIO, MAX_TIME_STRETCH_RATIO);
        self.early_late_split_ms = ensure_finite(
            self.early_late_split_ms,
            &format!("{prefix}.early_late_split_ms"),
        )?
        .clamp(MIN_EARLY_LATE_SPLIT_MS, MAX_EARLY_LATE_SPLIT_MS);
        self.early_gain_db = ensure_finite(self.early_gain_db, &format!("{prefix}.early_gain_db"))?
            .clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        self.late_gain_db = ensure_finite(self.late_gain_db, &format!("{prefix}.late_gain_db"))?
            .clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        self.stereo_width_pct =
            ensure_finite(self.stereo_width_pct, &format!("{prefix}.stereo_width_pct"))?
                .clamp(MIN_STEREO_WIDTH_PCT, MAX_STEREO_WIDTH_PCT);
        self.high_cut_hz = ensure_finite(self.high_cut_hz, &format!("{prefix}.high_cut_hz"))?
            .clamp(MIN_HIGH_CUT_HZ, MAX_HIGH_CUT_HZ);
        self.low_cut_hz = ensure_finite(self.low_cut_hz, &format!("{prefix}.low_cut_hz"))?
            .clamp(MIN_LOW_CUT_HZ, MAX_LOW_CUT_HZ);
        if self.low_cut_hz > self.high_cut_hz - MIN_CUTOFF_GAP_HZ {
            self.low_cut_hz = (self.high_cut_hz - MIN_CUTOFF_GAP_HZ).max(MIN_LOW_CUT_HZ);
        }

        for (idx, node) in self.amp_envelope.iter_mut().enumerate() {
            node.validate_and_clamp(&format!("{prefix}.amp_envelope[{idx}]"))?;
        }
        self.amp_envelope
            .sort_by(|a, b| a.time_norm.total_cmp(&b.time_norm));

        for (idx, node) in self.filter_envelope.iter_mut().enumerate() {
            node.validate_and_clamp(&format!("{prefix}.filter_envelope[{idx}]"))?;
        }
        self.filter_envelope
            .sort_by(|a, b| a.time_norm.total_cmp(&b.time_norm));

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SurfaceAbsorption6Band {
    pub bands_hz: [f64; 6],
    pub alpha: [f64; 6],
}

impl Default for SurfaceAbsorption6Band {
    fn default() -> Self {
        Self::wood_paneling()
    }
}

impl SurfaceAbsorption6Band {
    pub const fn new(alpha: [f64; 6]) -> Self {
        Self {
            bands_hz: SURFACE_ABSORPTION_BANDS_HZ,
            alpha,
        }
    }

    pub const fn wood_paneling() -> Self {
        Self::new([0.18, 0.14, 0.10, 0.08, 0.08, 0.09])
    }

    pub const fn acoustic_foam() -> Self {
        Self::new([0.22, 0.52, 0.80, 0.90, 0.94, 0.95])
    }

    pub const fn concrete() -> Self {
        Self::new([0.02, 0.02, 0.03, 0.04, 0.05, 0.06])
    }

    pub const fn velvet_curtain() -> Self {
        Self::new([0.14, 0.35, 0.55, 0.72, 0.70, 0.65])
    }

    pub const fn glass() -> Self {
        Self::new([0.18, 0.06, 0.04, 0.03, 0.02, 0.02])
    }

    pub const fn plaster_gypsum() -> Self {
        Self::new([0.14, 0.10, 0.06, 0.05, 0.04, 0.04])
    }

    pub const fn stone_marble() -> Self {
        Self::new([0.01, 0.01, 0.02, 0.02, 0.03, 0.04])
    }

    pub const fn carpet_floor() -> Self {
        Self::new([0.08, 0.24, 0.57, 0.69, 0.71, 0.73])
    }

    pub const fn hardwood_floor() -> Self {
        Self::new([0.15, 0.11, 0.10, 0.07, 0.06, 0.07])
    }

    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        let mut prev_hz = 0.0;
        for (idx, hz) in self.bands_hz.iter_mut().enumerate() {
            let val = ensure_finite(*hz, &format!("{prefix}.bands_hz[{idx}]"))?;
            if val <= prev_hz {
                return Err(ConvolutionReverbError::InvalidAbsorptionBands);
            }
            prev_hz = val;
            *hz = val;
        }
        for (idx, a) in self.alpha.iter_mut().enumerate() {
            *a = ensure_finite(*a, &format!("{prefix}.alpha[{idx}]"))?
                .clamp(MIN_SURFACE_ALPHA, MAX_SURFACE_ALPHA);
        }
        Ok(())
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

impl Default for AcousticRoomSpec {
    fn default() -> Self {
        Self {
            length_m: 48.8,
            width_m: 19.1,
            height_m: 17.8,
            source_pos_m: [11.5, 9.55, 2.2],
            listener_pos_m: [29.0, 9.55, 1.7],
            listener_ear_spacing_m: 0.18,
            walls: [
                SurfaceAbsorption6Band::wood_paneling(),
                SurfaceAbsorption6Band::plaster_gypsum(),
                SurfaceAbsorption6Band::plaster_gypsum(),
                SurfaceAbsorption6Band::plaster_gypsum(),
                SurfaceAbsorption6Band::plaster_gypsum(),
                SurfaceAbsorption6Band::hardwood_floor(),
            ],
            air_absorption_scale: 1.0,
            diffusion_pct: 78.0,
            seed: 0x5649_454E_4E41_0001,
        }
    }
}

impl AcousticRoomSpec {
    pub fn volume_m3(&self) -> f64 {
        self.length_m * self.width_m * self.height_m
    }

    pub fn wall_areas_m2(&self) -> [f64; 6] {
        let front_back = self.width_m * self.height_m;
        let left_right = self.length_m * self.height_m;
        let ceiling_floor = self.length_m * self.width_m;
        [
            front_back,
            front_back,
            left_right,
            left_right,
            ceiling_floor,
            ceiling_floor,
        ]
    }

    pub fn surface_area_m2(&self) -> f64 {
        let areas = self.wall_areas_m2();
        areas.iter().sum()
    }

    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        self.length_m = ensure_finite(self.length_m, &format!("{prefix}.length_m"))?
            .clamp(MIN_ROOM_LENGTH_M, MAX_ROOM_LENGTH_M);
        self.width_m = ensure_finite(self.width_m, &format!("{prefix}.width_m"))?
            .clamp(MIN_ROOM_WIDTH_M, MAX_ROOM_WIDTH_M);
        self.height_m = ensure_finite(self.height_m, &format!("{prefix}.height_m"))?
            .clamp(MIN_ROOM_HEIGHT_M, MAX_ROOM_HEIGHT_M);

        let limits = [self.length_m, self.width_m, self.height_m];
        for axis in 0..3 {
            let max_coord = (limits[axis] - ROOM_WALL_MARGIN_M).max(ROOM_WALL_MARGIN_M);
            self.source_pos_m[axis] = ensure_finite(
                self.source_pos_m[axis],
                &format!("{prefix}.source_pos_m[{axis}]"),
            )?
            .clamp(ROOM_WALL_MARGIN_M, max_coord);
            self.listener_pos_m[axis] = ensure_finite(
                self.listener_pos_m[axis],
                &format!("{prefix}.listener_pos_m[{axis}]"),
            )?
            .clamp(ROOM_WALL_MARGIN_M, max_coord);
        }

        self.listener_ear_spacing_m = ensure_finite(
            self.listener_ear_spacing_m,
            &format!("{prefix}.listener_ear_spacing_m"),
        )?
        .clamp(MIN_EAR_SPACING_M, MAX_EAR_SPACING_M);

        for (idx, wall) in self.walls.iter_mut().enumerate() {
            wall.validate_and_clamp(&format!("{prefix}.walls[{idx}]"))?;
        }

        self.air_absorption_scale = ensure_finite(
            self.air_absorption_scale,
            &format!("{prefix}.air_absorption_scale"),
        )?
        .clamp(MIN_AIR_ABSORPTION_SCALE, MAX_AIR_ABSORPTION_SCALE);
        self.diffusion_pct = ensure_finite(self.diffusion_pct, &format!("{prefix}.diffusion_pct"))?
            .clamp(MIN_DIFFUSION_PCT, MAX_DIFFUSION_PCT);

        Ok(())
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

impl Default for ReverbSendModParams {
    fn default() -> Self {
        Self {
            mod_rate_hz: 0.45,
            mod_depth_cents: 4.0,
            shimmer_mix_pct: 0.0,
            shimmer_semitones: 12,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_release_ms: 220.0,
            dry_wet_pct: 32.0,
        }
    }
}

impl ReverbSendModParams {
    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        self.mod_rate_hz = ensure_finite(self.mod_rate_hz, &format!("{prefix}.mod_rate_hz"))?
            .clamp(MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ);
        self.mod_depth_cents =
            ensure_finite(self.mod_depth_cents, &format!("{prefix}.mod_depth_cents"))?
                .clamp(MIN_MOD_DEPTH_CENTS, MAX_MOD_DEPTH_CENTS);
        self.shimmer_mix_pct =
            ensure_finite(self.shimmer_mix_pct, &format!("{prefix}.shimmer_mix_pct"))?
                .clamp(MIN_SHIMMER_MIX_PCT, MAX_SHIMMER_MIX_PCT);
        self.shimmer_semitones = self
            .shimmer_semitones
            .clamp(MIN_SHIMMER_SEMITONES, MAX_SHIMMER_SEMITONES);
        self.ducking_threshold_db = ensure_finite(
            self.ducking_threshold_db,
            &format!("{prefix}.ducking_threshold_db"),
        )?
        .clamp(MIN_DUCKING_THRESHOLD_DB, MAX_DUCKING_THRESHOLD_DB);
        self.ducking_depth_db =
            ensure_finite(self.ducking_depth_db, &format!("{prefix}.ducking_depth_db"))?
                .clamp(MIN_DUCKING_DEPTH_DB, MAX_DUCKING_DEPTH_DB);
        self.ducking_release_ms = ensure_finite(
            self.ducking_release_ms,
            &format!("{prefix}.ducking_release_ms"),
        )?
        .clamp(MIN_DUCKING_RELEASE_MS, MAX_DUCKING_RELEASE_MS);
        self.dry_wet_pct = ensure_finite(self.dry_wet_pct, &format!("{prefix}.dry_wet_pct"))?
            .clamp(MIN_DRY_WET_PCT, MAX_DRY_WET_PCT);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvolutionReverbPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: SpacePresetKind,
    #[serde(default)]
    pub tags: BTreeSet<String>,
    pub topology: IrChannelTopology,
    pub sculpt: IrSculptParams,
    pub room: AcousticRoomSpec,
    pub modulation: ReverbSendModParams,
}

impl ConvolutionReverbPreset {
    pub fn validate_and_clamp(&mut self, prefix: &str) -> Result<(), ConvolutionReverbError> {
        if self.id.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyIdentifier {
                field: format!("{prefix}.id"),
            });
        }
        if self.name.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyIdentifier {
                field: format!("{prefix}.name"),
            });
        }
        self.sculpt
            .validate_and_clamp(&format!("{prefix}.sculpt"))?;
        self.room.validate_and_clamp(&format!("{prefix}.room"))?;
        self.modulation
            .validate_and_clamp(&format!("{prefix}.modulation"))?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvolutionReverbProjectState {
    pub schema_version: u32,
    pub active_preset_id: String,
    pub topology: IrChannelTopology,
    pub sculpt: IrSculptParams,
    pub room: AcousticRoomSpec,
    pub modulation: ReverbSendModParams,
    #[serde(default)]
    pub custom_presets: BTreeMap<String, ConvolutionReverbPreset>,
}

impl Default for ConvolutionReverbProjectState {
    fn default() -> Self {
        Self::default_concert_hall()
    }
}

impl ConvolutionReverbProjectState {
    pub fn default_concert_hall() -> Self {
        let preset = presets::vienna_golden_hall_preset();
        Self {
            schema_version: CONVOLUTION_REVERB_SCHEMA_VERSION,
            active_preset_id: preset.id,
            topology: preset.topology,
            sculpt: preset.sculpt,
            room: preset.room,
            modulation: preset.modulation,
            custom_presets: BTreeMap::new(),
        }
    }

    pub fn builtin_library() -> Vec<ConvolutionReverbPreset> {
        presets::builtin_library()
    }

    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        if self.schema_version == 0 || self.schema_version > CONVOLUTION_REVERB_SCHEMA_VERSION {
            return Err(ConvolutionReverbError::UnsupportedSchemaVersion {
                found: self.schema_version,
                max_supported: CONVOLUTION_REVERB_SCHEMA_VERSION,
            });
        }
        if self.active_preset_id.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyIdentifier {
                field: "active_preset_id".to_string(),
            });
        }
        self.sculpt.validate_and_clamp("sculpt")?;
        self.room.validate_and_clamp("room")?;
        self.modulation.validate_and_clamp("modulation")?;

        for (key, preset) in &mut self.custom_presets {
            if key.trim().is_empty() {
                return Err(ConvolutionReverbError::EmptyIdentifier {
                    field: "custom_presets.key".to_string(),
                });
            }
            if key != &preset.id {
                return Err(ConvolutionReverbError::PresetKeyMismatch {
                    key: key.clone(),
                    preset_id: preset.id.clone(),
                });
            }
            preset.validate_and_clamp(&format!("custom_presets[{key}]"))?;
        }

        Ok(())
    }

    pub fn apply_preset(
        &mut self,
        preset: &ConvolutionReverbPreset,
    ) -> Result<(), ConvolutionReverbError> {
        let mut validated = preset.clone();
        validated.validate_and_clamp("preset")?;
        self.active_preset_id = validated.id;
        self.topology = validated.topology;
        self.sculpt = validated.sculpt;
        self.room = validated.room;
        self.modulation = validated.modulation;
        Ok(())
    }

    pub fn find_preset(&self, preset_id: &str) -> Option<ConvolutionReverbPreset> {
        if let Some(custom) = self.custom_presets.get(preset_id) {
            return Some(custom.clone());
        }
        Self::builtin_library()
            .into_iter()
            .find(|preset| preset.id == preset_id)
    }

    pub fn upsert_custom_preset(
        &mut self,
        mut preset: ConvolutionReverbPreset,
    ) -> Result<(), ConvolutionReverbError> {
        preset.validate_and_clamp("custom_preset")?;
        let id = preset.id.clone();
        self.custom_presets.insert(id, preset);
        Ok(())
    }

    pub fn remove_custom_preset(&mut self, preset_id: &str) -> bool {
        self.custom_presets.remove(preset_id).is_some()
    }
}
