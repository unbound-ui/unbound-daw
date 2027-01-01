use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const COORD_EPSILON: f64 = 1e-9;
const UNIT_SPHERE_TOLERANCE: f64 = 1e-6;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_DISTANCE: f64 = 0.0;
const MAX_DISTANCE: f64 = 1.0;
const MIN_CARTESIAN_AXIS: f64 = -1.0;
const MAX_CARTESIAN_AXIS: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdmTypeDefinition {
    DirectSpeakers,
    Matrix,
    Objects,
    Hoa,
    Binaural,
}

impl AdmTypeDefinition {
    pub fn type_code(self) -> &'static str {
        match self {
            Self::DirectSpeakers => "0001",
            Self::Matrix => "0002",
            Self::Objects => "0003",
            Self::Hoa => "0004",
            Self::Binaural => "0005",
        }
    }

    pub fn from_type_code(code: &str) -> Result<Self, AdmBw64Error> {
        match code {
            "0001" => Ok(Self::DirectSpeakers),
            "0002" => Ok(Self::Matrix),
            "0003" => Ok(Self::Objects),
            "0004" => Ok(Self::Hoa),
            "0005" => Ok(Self::Binaural),
            _ => Err(AdmBw64Error::InvalidTypeDefinition {
                value: code.to_string(),
            }),
        }
    }

    pub fn is_object_or_bed(self) -> bool {
        matches!(self, Self::DirectSpeakers | Self::Objects)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdmCoordinateMode {
    Polar,
    Cartesian,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmPolarPosition {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

impl AdmPolarPosition {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, distance: f64) -> Result<Self, AdmBw64Error> {
        let pos = Self {
            azimuth_deg,
            elevation_deg,
            distance,
        };
        pos.validate()?;
        Ok(pos)
    }

    pub fn validate(&self) -> Result<(), AdmBw64Error> {
        if !self.azimuth_deg.is_finite()
            || self.azimuth_deg < MIN_AZIMUTH_DEG
            || self.azimuth_deg > MAX_AZIMUTH_DEG
        {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "方位角",
                value: self.azimuth_deg,
                min: MIN_AZIMUTH_DEG,
                max: MAX_AZIMUTH_DEG,
            });
        }
        if !self.elevation_deg.is_finite()
            || self.elevation_deg < MIN_ELEVATION_DEG
            || self.elevation_deg > MAX_ELEVATION_DEG
        {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "俯仰角",
                value: self.elevation_deg,
                min: MIN_ELEVATION_DEG,
                max: MAX_ELEVATION_DEG,
            });
        }
        if !self.distance.is_finite()
            || self.distance < MIN_DISTANCE
            || self.distance > MAX_DISTANCE
        {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "极坐标距离",
                value: self.distance,
                min: MIN_DISTANCE,
                max: MAX_DISTANCE,
            });
        }
        Ok(())
    }

    pub fn to_cartesian(&self) -> Result<AdmCartesianPosition, AdmBw64Error> {
        self.validate()?;
        let az_rad = self.azimuth_deg.to_radians();
        let el_rad = self.elevation_deg.to_radians();
        let cos_el = el_rad.cos();
        let x = normalize_zero(-self.distance * az_rad.sin() * cos_el);
        let y = normalize_zero(self.distance * az_rad.cos() * cos_el);
        let z = normalize_zero(self.distance * el_rad.sin());
        Ok(AdmCartesianPosition {
            x: x.clamp(MIN_CARTESIAN_AXIS, MAX_CARTESIAN_AXIS),
            y: y.clamp(MIN_CARTESIAN_AXIS, MAX_CARTESIAN_AXIS),
            z: z.clamp(MIN_CARTESIAN_AXIS, MAX_CARTESIAN_AXIS),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmCartesianPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl AdmCartesianPosition {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, AdmBw64Error> {
        let pos = Self { x, y, z };
        pos.validate()?;
        Ok(pos)
    }

    pub fn validate(&self) -> Result<(), AdmBw64Error> {
        if !self.x.is_finite() || self.x < MIN_CARTESIAN_AXIS || self.x > MAX_CARTESIAN_AXIS {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "笛卡尔X轴",
                value: self.x,
                min: MIN_CARTESIAN_AXIS,
                max: MAX_CARTESIAN_AXIS,
            });
        }
        if !self.y.is_finite() || self.y < MIN_CARTESIAN_AXIS || self.y > MAX_CARTESIAN_AXIS {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "笛卡尔Y轴",
                value: self.y,
                min: MIN_CARTESIAN_AXIS,
                max: MAX_CARTESIAN_AXIS,
            });
        }
        if !self.z.is_finite() || self.z < MIN_CARTESIAN_AXIS || self.z > MAX_CARTESIAN_AXIS {
            return Err(AdmBw64Error::CoordinateOutOfRange {
                axis: "笛卡尔Z轴",
                value: self.z,
                min: MIN_CARTESIAN_AXIS,
                max: MAX_CARTESIAN_AXIS,
            });
        }
        Ok(())
    }

    pub fn radius(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn to_polar_unit_sphere(&self) -> Result<AdmPolarPosition, AdmBw64Error> {
        self.validate()?;
        let r = self.radius();
        if r > MAX_DISTANCE + UNIT_SPHERE_TOLERANCE {
            return Err(AdmBw64Error::CartesianOutsideUnitSphere { radius: r });
        }
        let clamped_r = r.min(MAX_DISTANCE);
        if clamped_r <= COORD_EPSILON {
            return Ok(AdmPolarPosition {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance: 0.0,
            });
        }
        let elevation_deg =
            normalize_zero((self.z / clamped_r).clamp(-1.0, 1.0).asin().to_degrees());
        let horiz = (self.x * self.x + self.y * self.y).sqrt();
        let azimuth_deg = if horiz <= COORD_EPSILON {
            0.0
        } else {
            normalize_azimuth_deg((-self.x).atan2(self.y).to_degrees())
        };
        Ok(AdmPolarPosition {
            azimuth_deg,
            elevation_deg,
            distance: clamped_r,
        })
    }

    pub fn to_polar_clamped(&self) -> Result<AdmPolarPosition, AdmBw64Error> {
        self.validate()?;
        let r = self.radius();
        if r <= COORD_EPSILON {
            return Ok(AdmPolarPosition {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance: 0.0,
            });
        }
        let elevation_deg = normalize_zero((self.z / r).clamp(-1.0, 1.0).asin().to_degrees());
        let horiz = (self.x * self.x + self.y * self.y).sqrt();
        let azimuth_deg = if horiz <= COORD_EPSILON {
            0.0
        } else {
            normalize_azimuth_deg((-self.x).atan2(self.y).to_degrees())
        };
        Ok(AdmPolarPosition {
            azimuth_deg,
            elevation_deg,
            distance: r.min(MAX_DISTANCE),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedSpeakerLabel {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
}

impl BedSpeakerLabel {
    pub fn canonical_label(self) -> &'static str {
        match self {
            Self::L => "M+030",
            Self::R => "M-030",
            Self::C => "M+000",
            Self::Lfe => "LFE1",
            Self::Ls => "M+110",
            Self::Rs => "M-110",
            Self::Lrs => "M+135",
            Self::Rrs => "M-135",
            Self::Ltf => "U+030",
            Self::Rtf => "U-030",
            Self::Ltr => "U+135",
            Self::Rtr => "U-135",
        }
    }

    pub fn nominal_polar(self) -> AdmPolarPosition {
        match self {
            Self::L => AdmPolarPosition {
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::R => AdmPolarPosition {
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::C => AdmPolarPosition {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::Lfe => AdmPolarPosition {
                azimuth_deg: 0.0,
                elevation_deg: -15.0,
                distance: 1.0,
            },
            Self::Ls => AdmPolarPosition {
                azimuth_deg: 110.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::Rs => AdmPolarPosition {
                azimuth_deg: -110.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::Lrs => AdmPolarPosition {
                azimuth_deg: 135.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::Rrs => AdmPolarPosition {
                azimuth_deg: -135.0,
                elevation_deg: 0.0,
                distance: 1.0,
            },
            Self::Ltf => AdmPolarPosition {
                azimuth_deg: 30.0,
                elevation_deg: 30.0,
                distance: 1.0,
            },
            Self::Rtf => AdmPolarPosition {
                azimuth_deg: -30.0,
                elevation_deg: 30.0,
                distance: 1.0,
            },
            Self::Ltr => AdmPolarPosition {
                azimuth_deg: 135.0,
                elevation_deg: 30.0,
                distance: 1.0,
            },
            Self::Rtr => AdmPolarPosition {
                azimuth_deg: -135.0,
                elevation_deg: 30.0,
                distance: 1.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayout {
    Stereo20,
    Surround51,
    Surround71,
    Atmos712,
    Atmos714,
}

impl BedLayout {
    pub fn required_speakers(self) -> Vec<BedSpeakerLabel> {
        match self {
            Self::Stereo20 => vec![BedSpeakerLabel::L, BedSpeakerLabel::R],
            Self::Surround51 => vec![
                BedSpeakerLabel::L,
                BedSpeakerLabel::R,
                BedSpeakerLabel::C,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::Ls,
                BedSpeakerLabel::Rs,
            ],
            Self::Surround71 => vec![
                BedSpeakerLabel::L,
                BedSpeakerLabel::R,
                BedSpeakerLabel::C,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::Ls,
                BedSpeakerLabel::Rs,
                BedSpeakerLabel::Lrs,
                BedSpeakerLabel::Rrs,
            ],
            Self::Atmos712 => vec![
                BedSpeakerLabel::L,
                BedSpeakerLabel::R,
                BedSpeakerLabel::C,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::Ls,
                BedSpeakerLabel::Rs,
                BedSpeakerLabel::Lrs,
                BedSpeakerLabel::Rrs,
                BedSpeakerLabel::Ltf,
                BedSpeakerLabel::Rtf,
            ],
            Self::Atmos714 => vec![
                BedSpeakerLabel::L,
                BedSpeakerLabel::R,
                BedSpeakerLabel::C,
                BedSpeakerLabel::Lfe,
                BedSpeakerLabel::Ls,
                BedSpeakerLabel::Rs,
                BedSpeakerLabel::Lrs,
                BedSpeakerLabel::Rrs,
                BedSpeakerLabel::Ltf,
                BedSpeakerLabel::Rtf,
                BedSpeakerLabel::Ltr,
                BedSpeakerLabel::Rtr,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmAudioBlockFormat {
    pub id: String,
    pub rtime_ns: u64,
    pub duration_ns: u64,
    pub coordinate_mode: AdmCoordinateMode,
    pub polar_position: Option<AdmPolarPosition>,
    pub cartesian_position: Option<AdmCartesianPosition>,
    pub gain_linear: f64,
    pub jump_position: bool,
    pub interpolation_length_ns: Option<u64>,
    pub speaker_label: Option<BedSpeakerLabel>,
}

impl AdmAudioBlockFormat {
    pub fn end_ns(&self) -> Result<u64, AdmBw64Error> {
        self.rtime_ns
            .checked_add(self.duration_ns)
            .ok_or_else(|| AdmBw64Error::TimeOverflow {
                entity_id: self.id.clone(),
            })
    }

    pub fn validate(&self, channel_type: AdmTypeDefinition) -> Result<(), AdmBw64Error> {
        if self.id.trim().is_empty() {
            return Err(AdmBw64Error::EmptyIdentifier {
                entity_kind: "音频块格式",
            });
        }
        if self.duration_ns == 0 {
            return Err(AdmBw64Error::ZeroDurationBlock {
                block_id: self.id.clone(),
            });
        }
        let _ = self.end_ns()?;
        if !self.gain_linear.is_finite() || self.gain_linear < 0.0 {
            return Err(AdmBw64Error::InvalidGain {
                entity_id: self.id.clone(),
                gain: self.gain_linear,
            });
        }
        match self.coordinate_mode {
            AdmCoordinateMode::Polar => {
                let Some(polar) = self.polar_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "极坐标",
                    });
                };
                polar.validate()?;
            }
            AdmCoordinateMode::Cartesian => {
                let Some(cart) = self.cartesian_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "笛卡尔坐标",
                    });
                };
                cart.validate()?;
            }
        }
        if let Some(interp_len) = self.interpolation_length_ns {
            if !self.jump_position {
                return Err(AdmBw64Error::InvalidInterpolationLength {
                    block_id: self.id.clone(),
                    reason: "未启用跳变位置标记时不得指定跳变插值时长",
                });
            }
            if interp_len > self.duration_ns {
                return Err(AdmBw64Error::InvalidInterpolationLength {
                    block_id: self.id.clone(),
                    reason: "跳变插值时长不得超过当前时间块持续时长",
                });
            }
        }
        if channel_type == AdmTypeDefinition::DirectSpeakers && self.speaker_label.is_none() {
            return Err(AdmBw64Error::MissingBedSpeakerLabel {
                block_id: self.id.clone(),
            });
        }
        if channel_type == AdmTypeDefinition::Objects && self.speaker_label.is_some() {
            return Err(AdmBw64Error::DisallowedSpeakerLabelOnObject {
                block_id: self.id.clone(),
            });
        }
        Ok(())
    }

    pub fn resolved_cartesian(&self) -> Result<AdmCartesianPosition, AdmBw64Error> {
        match self.coordinate_mode {
            AdmCoordinateMode::Cartesian => {
                let Some(cart) = self.cartesian_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "笛卡尔坐标",
                    });
                };
                cart.validate()?;
                Ok(cart)
            }
            AdmCoordinateMode::Polar => {
                let Some(polar) = self.polar_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "极坐标",
                    });
                };
                polar.to_cartesian()
            }
        }
    }

    pub fn resolved_polar(&self) -> Result<AdmPolarPosition, AdmBw64Error> {
        match self.coordinate_mode {
            AdmCoordinateMode::Polar => {
                let Some(polar) = self.polar_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "极坐标",
                    });
                };
                polar.validate()?;
                Ok(polar)
            }
            AdmCoordinateMode::Cartesian => {
                let Some(cart) = self.cartesian_position else {
                    return Err(AdmBw64Error::MissingCoordinatePayload {
                        block_id: self.id.clone(),
                        mode: "笛卡尔坐标",
                    });
                };
                cart.to_polar_clamped()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineGap {
    pub channel_format_id: String,
    pub previous_block_id: String,
    pub next_block_id: String,
    pub gap_start_ns: u64,
    pub gap_end_ns: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedSpatialSample {
    pub time_ns: u64,
    pub active_block_id: String,
    pub polar: AdmPolarPosition,
    pub cartesian: AdmCartesianPosition,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmAudioChannelFormat {
    pub id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub blocks: Vec<AdmAudioBlockFormat>,
}

impl AdmAudioChannelFormat {
    pub fn validate_timeline(
        &self,
        require_contiguous: bool,
    ) -> Result<Vec<TimelineGap>, AdmBw64Error> {
        if self.id.trim().is_empty() {
            return Err(AdmBw64Error::EmptyIdentifier {
                entity_kind: "音频声道格式",
            });
        }
        if self.blocks.is_empty() {
            return Err(AdmBw64Error::EmptyBlockList {
                channel_format_id: self.id.clone(),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut gaps = Vec::new();
        let mut prev_end_ns: Option<u64> = None;
        let mut prev_block_id: Option<String> = None;

        for block in &self.blocks {
            if !seen_ids.insert(block.id.clone()) {
                return Err(AdmBw64Error::DuplicateIdentifier {
                    entity_kind: "音频块格式",
                    id: block.id.clone(),
                });
            }
            block.validate(self.type_definition)?;
            let end_ns = block.end_ns()?;
            if let (Some(p_end), Some(p_id)) = (prev_end_ns, prev_block_id.as_ref()) {
                if block.rtime_ns < p_end {
                    return Err(AdmBw64Error::OverlappingBlocks {
                        channel_format_id: self.id.clone(),
                        previous_block_id: p_id.clone(),
                        next_block_id: block.id.clone(),
                        previous_end_ns: p_end,
                        next_start_ns: block.rtime_ns,
                    });
                }
                if block.rtime_ns > p_end {
                    if require_contiguous {
                        return Err(AdmBw64Error::NonContiguousBlocks {
                            channel_format_id: self.id.clone(),
                            previous_block_id: p_id.clone(),
                            next_block_id: block.id.clone(),
                            gap_start_ns: p_end,
                            gap_end_ns: block.rtime_ns,
                        });
                    }
                    gaps.push(TimelineGap {
                        channel_format_id: self.id.clone(),
                        previous_block_id: p_id.clone(),
                        next_block_id: block.id.clone(),
                        gap_start_ns: p_end,
                        gap_end_ns: block.rtime_ns,
                    });
                }
            }
            prev_end_ns = Some(end_ns);
            prev_block_id = Some(block.id.clone());
        }
        Ok(gaps)
    }

    pub fn evaluate_at(&self, time_ns: u64) -> Result<EvaluatedSpatialSample, AdmBw64Error> {
        let _ = self.validate_timeline(false)?;
        for (idx, block) in self.blocks.iter().enumerate() {
            let end_ns = block.end_ns()?;
            let is_last = idx + 1 == self.blocks.len();
            let in_range = if is_last {
                time_ns >= block.rtime_ns && time_ns <= end_ns
            } else {
                time_ns >= block.rtime_ns && time_ns < end_ns
            };
            if !in_range {
                continue;
            }
            let target_cart = block.resolved_cartesian()?;
            let target_polar = block.resolved_polar()?;
            if idx == 0 {
                return Ok(EvaluatedSpatialSample {
                    time_ns,
                    active_block_id: block.id.clone(),
                    polar: target_polar,
                    cartesian: target_cart,
                    gain_linear: block.gain_linear,
                });
            }
            let prev = &self.blocks[idx - 1];
            let alpha = compute_interpolation_alpha(block, time_ns);
            if alpha >= 1.0 - COORD_EPSILON {
                return Ok(EvaluatedSpatialSample {
                    time_ns,
                    active_block_id: block.id.clone(),
                    polar: target_polar,
                    cartesian: target_cart,
                    gain_linear: block.gain_linear,
                });
            }
            let gain_linear = lerp_f64(prev.gain_linear, block.gain_linear, alpha);
            match block.coordinate_mode {
                AdmCoordinateMode::Cartesian => {
                    let prev_cart = prev.resolved_cartesian()?;
                    let cartesian = AdmCartesianPosition {
                        x: lerp_f64(prev_cart.x, target_cart.x, alpha),
                        y: lerp_f64(prev_cart.y, target_cart.y, alpha),
                        z: lerp_f64(prev_cart.z, target_cart.z, alpha),
                    };
                    let polar = cartesian.to_polar_clamped()?;
                    return Ok(EvaluatedSpatialSample {
                        time_ns,
                        active_block_id: block.id.clone(),
                        polar,
                        cartesian,
                        gain_linear,
                    });
                }
                AdmCoordinateMode::Polar => {
                    let prev_polar = prev.resolved_polar()?;
                    let polar = interpolate_polar(prev_polar, target_polar, alpha);
                    let cartesian = polar.to_cartesian()?;
                    return Ok(EvaluatedSpatialSample {
                        time_ns,
                        active_block_id: block.id.clone(),
                        polar,
                        cartesian,
                        gain_linear,
                    });
                }
            }
        }
        Err(AdmBw64Error::TimestampOutOfTimeline {
            channel_format_id: self.id.clone(),
            time_ns,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmAudioPackFormat {
    pub id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub channel_format_ids: Vec<String>,
    pub bed_layout: Option<BedLayout>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmAudioTrackUid {
    pub id: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_format_id: String,
    pub pack_format_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmAudioObject {
    pub id: String,
    pub name: String,
    pub start_ns: u64,
    pub duration_ns: u64,
    pub pack_format_ids: Vec<String>,
    pub track_uid_ids: Vec<String>,
    pub gain_linear: f64,
    pub mute: bool,
}

impl AdmAudioObject {
    pub fn end_ns(&self) -> Result<u64, AdmBw64Error> {
        self.start_ns
            .checked_add(self.duration_ns)
            .ok_or_else(|| AdmBw64Error::TimeOverflow {
                entity_id: self.id.clone(),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmAudioContent {
    pub id: String,
    pub name: String,
    pub object_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmAudioProgramme {
    pub id: String,
    pub name: String,
    pub start_ns: u64,
    pub end_ns: u64,
    pub content_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bw64ChnaEntry {
    pub track_index: u16,
    pub track_uid_id: String,
    pub track_format_id: String,
    pub pack_format_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bw64ChnaChunk {
    pub num_tracks: u16,
    pub num_uids: u16,
    pub entries: Vec<Bw64ChnaEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackRole {
    Bed,
    Object,
    Other(AdmTypeDefinition),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaTrackBinding {
    pub track_index: u16,
    pub track_uid_id: String,
    pub pack_format_id: String,
    pub channel_format_id: String,
    pub role: TrackRole,
    pub object_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationOptions {
    pub require_contiguous_blocks: bool,
    pub require_object_within_programme: bool,
    pub restrict_to_bed_and_objects: bool,
}

impl Default for ValidationOptions {
    fn default() -> Self {
        Self {
            require_contiguous_blocks: true,
            require_object_within_programme: true,
            restrict_to_bed_and_objects: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBw64ValidationReport {
    pub programme_count: usize,
    pub content_count: usize,
    pub object_count: usize,
    pub pack_format_count: usize,
    pub channel_format_count: usize,
    pub total_block_count: usize,
    pub bed_track_count: usize,
    pub object_track_count: usize,
    pub detected_gaps: Vec<TimelineGap>,
    pub track_bindings: BTreeMap<u16, Vec<ChnaTrackBinding>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmBw64Document {
    pub programmes: BTreeMap<String, AdmAudioProgramme>,
    pub contents: BTreeMap<String, AdmAudioContent>,
    pub objects: BTreeMap<String, AdmAudioObject>,
    pub pack_formats: BTreeMap<String, AdmAudioPackFormat>,
    pub channel_formats: BTreeMap<String, AdmAudioChannelFormat>,
    pub track_uids: BTreeMap<String, AdmAudioTrackUid>,
    pub chna: Bw64ChnaChunk,
}

impl AdmBw64Document {
    pub fn validate(
        &self,
        options: ValidationOptions,
    ) -> Result<AdmBw64ValidationReport, AdmBw64Error> {
        if self.programmes.is_empty() {
            return Err(AdmBw64Error::EmptyDocumentSection {
                section: "音频节目表",
            });
        }

        let mut total_block_count = 0usize;
        let mut detected_gaps = Vec::new();
        for (key, cf) in &self.channel_formats {
            if key != &cf.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "音频声道格式",
                    map_key: key.clone(),
                    entity_id: cf.id.clone(),
                });
            }
            if options.restrict_to_bed_and_objects && !cf.type_definition.is_object_or_bed() {
                return Err(AdmBw64Error::UnsupportedTypeDefinition {
                    entity_id: cf.id.clone(),
                    type_code: cf.type_definition.type_code().to_string(),
                });
            }
            let gaps = cf.validate_timeline(options.require_contiguous_blocks)?;
            total_block_count += cf.blocks.len();
            detected_gaps.extend(gaps);
        }

        for (key, pf) in &self.pack_formats {
            if key != &pf.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "音频包格式",
                    map_key: key.clone(),
                    entity_id: pf.id.clone(),
                });
            }
            if pf.channel_format_ids.is_empty() {
                return Err(AdmBw64Error::EmptyReferenceList {
                    entity_kind: "音频包格式",
                    entity_id: pf.id.clone(),
                    ref_kind: "音频声道格式",
                });
            }
            if options.restrict_to_bed_and_objects && !pf.type_definition.is_object_or_bed() {
                return Err(AdmBw64Error::UnsupportedTypeDefinition {
                    entity_id: pf.id.clone(),
                    type_code: pf.type_definition.type_code().to_string(),
                });
            }
            let mut seen_cf = BTreeSet::new();
            let mut bed_speakers = BTreeSet::new();
            for cf_id in &pf.channel_format_ids {
                if !seen_cf.insert(cf_id.clone()) {
                    return Err(AdmBw64Error::DuplicateReference {
                        parent_id: pf.id.clone(),
                        child_id: cf_id.clone(),
                    });
                }
                let Some(cf) = self.channel_formats.get(cf_id) else {
                    return Err(AdmBw64Error::MissingReference {
                        parent_kind: "音频包格式",
                        parent_id: pf.id.clone(),
                        target_kind: "音频声道格式",
                        target_id: cf_id.clone(),
                    });
                };
                if cf.type_definition != pf.type_definition {
                    return Err(AdmBw64Error::TypeDefinitionMismatch {
                        parent_id: pf.id.clone(),
                        child_id: cf.id.clone(),
                    });
                }
                if pf.type_definition == AdmTypeDefinition::DirectSpeakers {
                    if let Some(first_block) = cf.blocks.first() {
                        if let Some(label) = first_block.speaker_label {
                            if !bed_speakers.insert(label) {
                                return Err(AdmBw64Error::DuplicateBedSpeakerInPack {
                                    pack_format_id: pf.id.clone(),
                                    speaker_code: label.canonical_label().to_string(),
                                });
                            }
                        }
                    }
                }
            }
            if let Some(layout) = pf.bed_layout {
                if pf.type_definition != AdmTypeDefinition::DirectSpeakers {
                    return Err(AdmBw64Error::BedLayoutOnNonBedPack {
                        pack_format_id: pf.id.clone(),
                    });
                }
                let required: BTreeSet<BedSpeakerLabel> =
                    layout.required_speakers().into_iter().collect();
                if bed_speakers != required {
                    return Err(AdmBw64Error::BedLayoutSpeakerMismatch {
                        pack_format_id: pf.id.clone(),
                        required_count: required.len(),
                        actual_count: bed_speakers.len(),
                    });
                }
            }
        }

        for (key, uid) in &self.track_uids {
            if key != &uid.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "轨道唯一标识",
                    map_key: key.clone(),
                    entity_id: uid.id.clone(),
                });
            }
            if uid.sample_rate_hz == 0 || uid.bit_depth == 0 {
                return Err(AdmBw64Error::InvalidTrackFormatParam {
                    track_uid_id: uid.id.clone(),
                });
            }
            let Some(pf) = self.pack_formats.get(&uid.pack_format_id) else {
                return Err(AdmBw64Error::MissingReference {
                    parent_kind: "轨道唯一标识",
                    parent_id: uid.id.clone(),
                    target_kind: "音频包格式",
                    target_id: uid.pack_format_id.clone(),
                });
            };
            if !self.channel_formats.contains_key(&uid.channel_format_id) {
                return Err(AdmBw64Error::MissingReference {
                    parent_kind: "轨道唯一标识",
                    parent_id: uid.id.clone(),
                    target_kind: "音频声道格式",
                    target_id: uid.channel_format_id.clone(),
                });
            }
            if !pf.channel_format_ids.contains(&uid.channel_format_id) {
                return Err(AdmBw64Error::TrackUidChannelNotInPack {
                    track_uid_id: uid.id.clone(),
                    pack_format_id: pf.id.clone(),
                    channel_format_id: uid.channel_format_id.clone(),
                });
            }
        }

        let mut uid_to_objects: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, obj) in &self.objects {
            if key != &obj.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "音频对象",
                    map_key: key.clone(),
                    entity_id: obj.id.clone(),
                });
            }
            if obj.duration_ns == 0 {
                return Err(AdmBw64Error::ZeroDurationObject {
                    object_id: obj.id.clone(),
                });
            }
            let _ = obj.end_ns()?;
            if !obj.gain_linear.is_finite() || obj.gain_linear < 0.0 {
                return Err(AdmBw64Error::InvalidGain {
                    entity_id: obj.id.clone(),
                    gain: obj.gain_linear,
                });
            }
            if obj.pack_format_ids.is_empty() {
                return Err(AdmBw64Error::EmptyReferenceList {
                    entity_kind: "音频对象",
                    entity_id: obj.id.clone(),
                    ref_kind: "音频包格式",
                });
            }
            for pf_id in &obj.pack_format_ids {
                if !self.pack_formats.contains_key(pf_id) {
                    return Err(AdmBw64Error::MissingReference {
                        parent_kind: "音频对象",
                        parent_id: obj.id.clone(),
                        target_kind: "音频包格式",
                        target_id: pf_id.clone(),
                    });
                }
            }
            for uid_id in &obj.track_uid_ids {
                let Some(uid) = self.track_uids.get(uid_id) else {
                    return Err(AdmBw64Error::MissingReference {
                        parent_kind: "音频对象",
                        parent_id: obj.id.clone(),
                        target_kind: "轨道唯一标识",
                        target_id: uid_id.clone(),
                    });
                };
                if !obj.pack_format_ids.contains(&uid.pack_format_id) {
                    return Err(AdmBw64Error::ObjectTrackPackMismatch {
                        object_id: obj.id.clone(),
                        track_uid_id: uid.id.clone(),
                        pack_format_id: uid.pack_format_id.clone(),
                    });
                }
                uid_to_objects
                    .entry(uid_id.clone())
                    .or_default()
                    .push(obj.id.clone());
            }
        }

        for (key, content) in &self.contents {
            if key != &content.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "音频内容",
                    map_key: key.clone(),
                    entity_id: content.id.clone(),
                });
            }
            if content.object_ids.is_empty() {
                return Err(AdmBw64Error::EmptyReferenceList {
                    entity_kind: "音频内容",
                    entity_id: content.id.clone(),
                    ref_kind: "音频对象",
                });
            }
            for obj_id in &content.object_ids {
                if !self.objects.contains_key(obj_id) {
                    return Err(AdmBw64Error::MissingReference {
                        parent_kind: "音频内容",
                        parent_id: content.id.clone(),
                        target_kind: "音频对象",
                        target_id: obj_id.clone(),
                    });
                }
            }
        }

        for (key, prog) in &self.programmes {
            if key != &prog.id {
                return Err(AdmBw64Error::MapKeyMismatch {
                    entity_kind: "音频节目",
                    map_key: key.clone(),
                    entity_id: prog.id.clone(),
                });
            }
            if prog.end_ns <= prog.start_ns {
                return Err(AdmBw64Error::InvalidProgrammeRange {
                    programme_id: prog.id.clone(),
                    start_ns: prog.start_ns,
                    end_ns: prog.end_ns,
                });
            }
            if prog.content_ids.is_empty() {
                return Err(AdmBw64Error::EmptyReferenceList {
                    entity_kind: "音频节目",
                    entity_id: prog.id.clone(),
                    ref_kind: "音频内容",
                });
            }
            for content_id in &prog.content_ids {
                let Some(content) = self.contents.get(content_id) else {
                    return Err(AdmBw64Error::MissingReference {
                        parent_kind: "音频节目",
                        parent_id: prog.id.clone(),
                        target_kind: "音频内容",
                        target_id: content_id.clone(),
                    });
                };
                if options.require_object_within_programme {
                    for obj_id in &content.object_ids {
                        if let Some(obj) = self.objects.get(obj_id) {
                            let obj_end = obj.end_ns()?;
                            if obj.start_ns < prog.start_ns || obj_end > prog.end_ns {
                                return Err(AdmBw64Error::ObjectOutsideProgrammeWindow {
                                    programme_id: prog.id.clone(),
                                    object_id: obj.id.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }

        let track_bindings = self.build_and_validate_chna_map(&uid_to_objects)?;
        let mut bed_track_indices = BTreeSet::new();
        let mut object_track_indices = BTreeSet::new();
        for (track_index, bindings) in &track_bindings {
            for binding in bindings {
                match binding.role {
                    TrackRole::Bed => {
                        bed_track_indices.insert(*track_index);
                    }
                    TrackRole::Object => {
                        object_track_indices.insert(*track_index);
                    }
                    TrackRole::Other(_) => {}
                }
            }
        }

        Ok(AdmBw64ValidationReport {
            programme_count: self.programmes.len(),
            content_count: self.contents.len(),
            object_count: self.objects.len(),
            pack_format_count: self.pack_formats.len(),
            channel_format_count: self.channel_formats.len(),
            total_block_count,
            bed_track_count: bed_track_indices.len(),
            object_track_count: object_track_indices.len(),
            detected_gaps,
            track_bindings,
        })
    }

    fn build_and_validate_chna_map(
        &self,
        uid_to_objects: &BTreeMap<String, Vec<String>>,
    ) -> Result<BTreeMap<u16, Vec<ChnaTrackBinding>>, AdmBw64Error> {
        if self.chna.num_tracks == 0 {
            return Err(AdmBw64Error::InvalidChnaHeader {
                reason: "声道分配块声明的轨道总数必须大于零",
            });
        }
        if usize::from(self.chna.num_uids) != self.chna.entries.len() {
            return Err(AdmBw64Error::ChnaUidCountMismatch {
                declared: self.chna.num_uids,
                actual: self.chna.entries.len(),
            });
        }

        let mut bindings: BTreeMap<u16, Vec<ChnaTrackBinding>> = BTreeMap::new();
        let mut seen_pair = BTreeSet::new();
        let mut track_roles: BTreeMap<u16, TrackRole> = BTreeMap::new();

        for entry in &self.chna.entries {
            if entry.track_index == 0 || entry.track_index > self.chna.num_tracks {
                return Err(AdmBw64Error::ChnaTrackIndexOutOfRange {
                    track_index: entry.track_index,
                    num_tracks: self.chna.num_tracks,
                });
            }
            if entry.track_format_id.trim().is_empty() {
                return Err(AdmBw64Error::EmptyIdentifier {
                    entity_kind: "声道分配块轨道格式标识",
                });
            }
            if !seen_pair.insert((entry.track_index, entry.track_uid_id.clone())) {
                return Err(AdmBw64Error::DuplicateChnaBinding {
                    track_index: entry.track_index,
                    track_uid_id: entry.track_uid_id.clone(),
                });
            }
            let Some(uid) = self.track_uids.get(&entry.track_uid_id) else {
                return Err(AdmBw64Error::MissingReference {
                    parent_kind: "声道分配块条目",
                    parent_id: format!("轨道{}", entry.track_index),
                    target_kind: "轨道唯一标识",
                    target_id: entry.track_uid_id.clone(),
                });
            };
            if uid.pack_format_id != entry.pack_format_id {
                return Err(AdmBw64Error::ChnaPackFormatMismatch {
                    track_index: entry.track_index,
                    track_uid_id: entry.track_uid_id.clone(),
                    defined_pack_id: uid.pack_format_id.clone(),
                    actual_pack_id: entry.pack_format_id.clone(),
                });
            }
            let Some(cf) = self.channel_formats.get(&uid.channel_format_id) else {
                return Err(AdmBw64Error::MissingReference {
                    parent_kind: "轨道唯一标识",
                    parent_id: uid.id.clone(),
                    target_kind: "音频声道格式",
                    target_id: uid.channel_format_id.clone(),
                });
            };
            let role = match cf.type_definition {
                AdmTypeDefinition::DirectSpeakers => TrackRole::Bed,
                AdmTypeDefinition::Objects => TrackRole::Object,
                other => TrackRole::Other(other),
            };
            if let Some(existing_role) = track_roles.get(&entry.track_index) {
                if *existing_role != role {
                    return Err(AdmBw64Error::ChnaTrackRoleConflict {
                        track_index: entry.track_index,
                    });
                }
            } else {
                track_roles.insert(entry.track_index, role);
            }
            let object_ids = match uid_to_objects.get(&entry.track_uid_id) {
                Some(v) => v.clone(),
                None => Vec::new(),
            };
            bindings
                .entry(entry.track_index)
                .or_default()
                .push(ChnaTrackBinding {
                    track_index: entry.track_index,
                    track_uid_id: entry.track_uid_id.clone(),
                    pack_format_id: entry.pack_format_id.clone(),
                    channel_format_id: uid.channel_format_id.clone(),
                    role,
                    object_ids,
                });
        }
        Ok(bindings)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdmBw64Error {
    InvalidTypeDefinition {
        value: String,
    },
    UnsupportedTypeDefinition {
        entity_id: String,
        type_code: String,
    },
    CoordinateOutOfRange {
        axis: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    CartesianOutsideUnitSphere {
        radius: f64,
    },
    EmptyIdentifier {
        entity_kind: &'static str,
    },
    DuplicateIdentifier {
        entity_kind: &'static str,
        id: String,
    },
    MapKeyMismatch {
        entity_kind: &'static str,
        map_key: String,
        entity_id: String,
    },
    EmptyDocumentSection {
        section: &'static str,
    },
    EmptyBlockList {
        channel_format_id: String,
    },
    ZeroDurationBlock {
        block_id: String,
    },
    ZeroDurationObject {
        object_id: String,
    },
    TimeOverflow {
        entity_id: String,
    },
    InvalidGain {
        entity_id: String,
        gain: f64,
    },
    MissingCoordinatePayload {
        block_id: String,
        mode: &'static str,
    },
    InvalidInterpolationLength {
        block_id: String,
        reason: &'static str,
    },
    MissingBedSpeakerLabel {
        block_id: String,
    },
    DisallowedSpeakerLabelOnObject {
        block_id: String,
    },
    OverlappingBlocks {
        channel_format_id: String,
        previous_block_id: String,
        next_block_id: String,
        previous_end_ns: u64,
        next_start_ns: u64,
    },
    NonContiguousBlocks {
        channel_format_id: String,
        previous_block_id: String,
        next_block_id: String,
        gap_start_ns: u64,
        gap_end_ns: u64,
    },
    TimestampOutOfTimeline {
        channel_format_id: String,
        time_ns: u64,
    },
    EmptyReferenceList {
        entity_kind: &'static str,
        entity_id: String,
        ref_kind: &'static str,
    },
    DuplicateReference {
        parent_id: String,
        child_id: String,
    },
    MissingReference {
        parent_kind: &'static str,
        parent_id: String,
        target_kind: &'static str,
        target_id: String,
    },
    TypeDefinitionMismatch {
        parent_id: String,
        child_id: String,
    },
    DuplicateBedSpeakerInPack {
        pack_format_id: String,
        speaker_code: String,
    },
    BedLayoutOnNonBedPack {
        pack_format_id: String,
    },
    BedLayoutSpeakerMismatch {
        pack_format_id: String,
        required_count: usize,
        actual_count: usize,
    },
    InvalidTrackFormatParam {
        track_uid_id: String,
    },
    TrackUidChannelNotInPack {
        track_uid_id: String,
        pack_format_id: String,
        channel_format_id: String,
    },
    ObjectTrackPackMismatch {
        object_id: String,
        track_uid_id: String,
        pack_format_id: String,
    },
    InvalidProgrammeRange {
        programme_id: String,
        start_ns: u64,
        end_ns: u64,
    },
    ObjectOutsideProgrammeWindow {
        programme_id: String,
        object_id: String,
    },
    InvalidChnaHeader {
        reason: &'static str,
    },
    ChnaUidCountMismatch {
        declared: u16,
        actual: usize,
    },
    ChnaTrackIndexOutOfRange {
        track_index: u16,
        num_tracks: u16,
    },
    DuplicateChnaBinding {
        track_index: u16,
        track_uid_id: String,
    },
    ChnaPackFormatMismatch {
        track_index: u16,
        track_uid_id: String,
        defined_pack_id: String,
        actual_pack_id: String,
    },
    ChnaTrackRoleConflict {
        track_index: u16,
    },
}

impl fmt::Display for AdmBw64Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTypeDefinition { value } => {
                write!(f, "未知的类型定义编码：{value}")
            }
            Self::UnsupportedTypeDefinition {
                entity_id,
                type_code,
            } => {
                write!(
                    f,
                    "实体 {entity_id} 使用了当前规范未启用的类型定义编码：{type_code}"
                )
            }
            Self::CoordinateOutOfRange {
                axis,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "{axis}数值 {value} 超出合法区间 [{min}, {max}] 或为非有限浮点数"
                )
            }
            Self::CartesianOutsideUnitSphere { radius } => {
                write!(f, "笛卡尔坐标欧氏半径 {radius} 超出单位球上限 1.0")
            }
            Self::EmptyIdentifier { entity_kind } => {
                write!(f, "{entity_kind}标识不得为空")
            }
            Self::DuplicateIdentifier { entity_kind, id } => {
                write!(f, "{entity_kind}存在重复标识：{id}")
            }
            Self::MapKeyMismatch {
                entity_kind,
                map_key,
                entity_id,
            } => {
                write!(
                    f,
                    "{entity_kind}索引键 {map_key} 与实体内部标识 {entity_id} 不一致"
                )
            }
            Self::EmptyDocumentSection { section } => {
                write!(f, "文档缺少必需的{section}定义")
            }
            Self::EmptyBlockList { channel_format_id } => {
                write!(f, "声道格式 {channel_format_id} 的时间块列表为空")
            }
            Self::ZeroDurationBlock { block_id } => {
                write!(f, "音频块 {block_id} 的持续时长必须大于零")
            }
            Self::ZeroDurationObject { object_id } => {
                write!(f, "音频对象 {object_id} 的持续时长必须大于零")
            }
            Self::TimeOverflow { entity_id } => {
                write!(f, "实体 {entity_id} 的起止时间相加发生整数溢出")
            }
            Self::InvalidGain { entity_id, gain } => {
                write!(
                    f,
                    "实体 {entity_id} 的线性增益 {gain} 非法，必须为非负有限值"
                )
            }
            Self::MissingCoordinatePayload { block_id, mode } => {
                write!(f, "音频块 {block_id} 缺少与{mode}模式匹配的坐标数据")
            }
            Self::InvalidInterpolationLength { block_id, reason } => {
                write!(f, "音频块 {block_id} 的跳变插值配置非法：{reason}")
            }
            Self::MissingBedSpeakerLabel { block_id } => {
                write!(f, "直达扬声器声床音频块 {block_id} 缺少标准扬声器标签")
            }
            Self::DisallowedSpeakerLabelOnObject { block_id } => {
                write!(f, "空间对象音频块 {block_id} 不得绑定声床扬声器标签")
            }
            Self::OverlappingBlocks {
                channel_format_id,
                previous_block_id,
                next_block_id,
                previous_end_ns,
                next_start_ns,
            } => {
                write!(
                    f,
                    "声道格式 {channel_format_id} 的音频块 {previous_block_id}（结束 {previous_end_ns} 纳秒）与 {next_block_id}（起始 {next_start_ns} 纳秒）发生时间重叠"
                )
            }
            Self::NonContiguousBlocks {
                channel_format_id,
                previous_block_id,
                next_block_id,
                gap_start_ns,
                gap_end_ns,
            } => {
                write!(
                    f,
                    "声道格式 {channel_format_id} 的音频块 {previous_block_id} 与 {next_block_id} 之间存在时间间隙 [{gap_start_ns}, {gap_end_ns}] 纳秒"
                )
            }
            Self::TimestampOutOfTimeline {
                channel_format_id,
                time_ns,
            } => {
                write!(
                    f,
                    "查询时刻 {time_ns} 纳秒超出声道格式 {channel_format_id} 的有效时间轴范围"
                )
            }
            Self::EmptyReferenceList {
                entity_kind,
                entity_id,
                ref_kind,
            } => {
                write!(f, "{entity_kind} {entity_id} 必须至少引用一个{ref_kind}")
            }
            Self::DuplicateReference {
                parent_id,
                child_id,
            } => {
                write!(f, "实体 {parent_id} 重复引用了子项 {child_id}")
            }
            Self::MissingReference {
                parent_kind,
                parent_id,
                target_kind,
                target_id,
            } => {
                write!(
                    f,
                    "{parent_kind} {parent_id} 引用的{target_kind} {target_id} 不存在"
                )
            }
            Self::TypeDefinitionMismatch {
                parent_id,
                child_id,
            } => {
                write!(
                    f,
                    "音频包 {parent_id} 与声道格式 {child_id} 的类型定义不匹配"
                )
            }
            Self::DuplicateBedSpeakerInPack {
                pack_format_id,
                speaker_code,
            } => {
                write!(
                    f,
                    "声床音频包 {pack_format_id} 存在重复扬声器标签：{speaker_code}"
                )
            }
            Self::BedLayoutOnNonBedPack { pack_format_id } => {
                write!(f, "非声床音频包 {pack_format_id} 不得声明声床扬声器布局")
            }
            Self::BedLayoutSpeakerMismatch {
                pack_format_id,
                required_count,
                actual_count,
            } => {
                write!(
                    f,
                    "声床音频包 {pack_format_id} 扬声器集合与声明布局不一致（期望 {required_count} 个，实际 {actual_count} 个）"
                )
            }
            Self::InvalidTrackFormatParam { track_uid_id } => {
                write!(f, "轨道唯一标识 {track_uid_id} 的采样率或位深必须大于零")
            }
            Self::TrackUidChannelNotInPack {
                track_uid_id,
                pack_format_id,
                channel_format_id,
            } => {
                write!(
                    f,
                    "轨道唯一标识 {track_uid_id} 关联的声道 {channel_format_id} 不属于音频包 {pack_format_id}"
                )
            }
            Self::ObjectTrackPackMismatch {
                object_id,
                track_uid_id,
                pack_format_id,
            } => {
                write!(
                    f,
                    "音频对象 {object_id} 引用的轨道 {track_uid_id} 所属音频包 {pack_format_id} 未在该对象包列表中声明"
                )
            }
            Self::InvalidProgrammeRange {
                programme_id,
                start_ns,
                end_ns,
            } => {
                write!(
                    f,
                    "音频节目 {programme_id} 的结束时刻 {end_ns} 纳秒必须大于起始时刻 {start_ns} 纳秒"
                )
            }
            Self::ObjectOutsideProgrammeWindow {
                programme_id,
                object_id,
            } => {
                write!(
                    f,
                    "音频对象 {object_id} 的时间窗口超出所属节目 {programme_id} 范围"
                )
            }
            Self::InvalidChnaHeader { reason } => {
                write!(f, "声道分配块头部非法：{reason}")
            }
            Self::ChnaUidCountMismatch { declared, actual } => {
                write!(
                    f,
                    "声道分配块声明条目数 {declared} 与实际条目数 {actual} 不一致"
                )
            }
            Self::ChnaTrackIndexOutOfRange {
                track_index,
                num_tracks,
            } => {
                write!(
                    f,
                    "声道分配块轨道索引 {track_index} 超出合法区间 [1, {num_tracks}]"
                )
            }
            Self::DuplicateChnaBinding {
                track_index,
                track_uid_id,
            } => {
                write!(
                    f,
                    "声道分配块重复绑定了轨道 {track_index} 与唯一标识 {track_uid_id}"
                )
            }
            Self::ChnaPackFormatMismatch {
                track_index,
                track_uid_id,
                defined_pack_id,
                actual_pack_id,
            } => {
                write!(
                    f,
                    "声道分配块轨道 {track_index} 的唯一标识 {track_uid_id} 声明音频包 {actual_pack_id} 与定义 {defined_pack_id} 冲突"
                )
            }
            Self::ChnaTrackRoleConflict { track_index } => {
                write!(f, "声道分配块轨道 {track_index} 同时混用了声床与对象角色")
            }
        }
    }
}

impl std::error::Error for AdmBw64Error {}

fn normalize_zero(value: f64) -> f64 {
    if value.abs() <= COORD_EPSILON {
        0.0
    } else {
        value
    }
}

fn normalize_azimuth_deg(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if (wrapped + 180.0).abs() <= COORD_EPSILON {
        wrapped = 180.0;
    }
    normalize_zero(wrapped)
}

fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn shortest_azimuth_lerp(start_deg: f64, end_deg: f64, t: f64) -> f64 {
    let mut delta = end_deg - start_deg;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    normalize_azimuth_deg(start_deg + delta * t)
}

fn interpolate_polar(start: AdmPolarPosition, end: AdmPolarPosition, t: f64) -> AdmPolarPosition {
    AdmPolarPosition {
        azimuth_deg: shortest_azimuth_lerp(start.azimuth_deg, end.azimuth_deg, t),
        elevation_deg: normalize_zero(lerp_f64(start.elevation_deg, end.elevation_deg, t)),
        distance: lerp_f64(start.distance, end.distance, t).clamp(MIN_DISTANCE, MAX_DISTANCE),
    }
}

fn compute_interpolation_alpha(block: &AdmAudioBlockFormat, time_ns: u64) -> f64 {
    let elapsed = time_ns.saturating_sub(block.rtime_ns);
    if block.jump_position {
        let interp_len = match block.interpolation_length_ns {
            Some(v) => v,
            None => 0,
        };
        if interp_len == 0 || elapsed >= interp_len {
            return 1.0;
        }
        return (elapsed as f64 / interp_len as f64).clamp(0.0, 1.0);
    }
    (elapsed as f64 / block.duration_ns as f64).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
