use std::fmt;

const DET_EPSILON: f64 = 1e-9;
const WEIGHT_EPSILON: f64 = 1e-7;
const ACTIVE_EPSILON: f64 = 1e-9;
const MAX_MASK_CHANNELS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbapDimension {
    TwoD,
    ThreeD,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormalizationMode {
    EqualPower,
    EqualAmplitude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbapLayoutPreset {
    Stereo20,
    Surround51,
    Atmos714,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction3 {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl Direction3 {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
        }
    }

    pub fn horizontal(azimuth_deg: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg: 0.0,
        }
    }

    pub fn mirrored_azimuth(self) -> Self {
        Self {
            azimuth_deg: -self.azimuth_deg,
            elevation_deg: self.elevation_deg,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
    fn from_angles_deg(azimuth_deg: f64, elevation_deg: f64) -> Option<Self> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() {
            return None;
        }
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = az.sin() * cos_el;
        let y = az.cos() * cos_el;
        let z = el.sin();
        let norm = (x * x + y * y + z * z).sqrt();
        if !norm.is_finite() || norm <= DET_EPSILON {
            return None;
        }
        Some(Self {
            x: x / norm,
            y: y / norm,
            z: z / norm,
        })
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct UnitVec2 {
    x: f64,
    y: f64,
}

impl UnitVec2 {
    fn from_azimuth_deg(azimuth_deg: f64) -> Option<Self> {
        if !azimuth_deg.is_finite() {
            return None;
        }
        let az = azimuth_deg.to_radians();
        let x = az.sin();
        let y = az.cos();
        let norm = (x * x + y * y).sqrt();
        if !norm.is_finite() || norm <= DET_EPSILON {
            return None;
        }
        Some(Self {
            x: x / norm,
            y: y / norm,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerPosition {
    pub channel_index: usize,
    pub label: &'static str,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SpeakerPosition {
    pub fn new(
        channel_index: usize,
        label: &'static str,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Self {
        Self {
            channel_index,
            label,
            azimuth_deg,
            elevation_deg,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeakerPair {
    pub first: usize,
    pub second: usize,
}

impl SpeakerPair {
    pub fn new(first: usize, second: usize) -> Self {
        Self { first, second }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeakerTriplet {
    pub first: usize,
    pub second: usize,
    pub third: usize,
}

impl SpeakerTriplet {
    pub fn new(first: usize, second: usize, third: usize) -> Self {
        Self {
            first,
            second,
            third,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelGain {
    pub channel_index: usize,
    pub label: &'static str,
    pub gain: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VbapPanResult {
    pub dimension: VbapDimension,
    pub normalization: NormalizationMode,
    pub active_indices: Vec<usize>,
    pub active_mask: u64,
    pub gains: Vec<ChannelGain>,
    pub energy_l2: f64,
    pub amplitude_l1: f64,
}

impl VbapPanResult {
    pub fn gain_for_channel(&self, channel_index: usize) -> Option<f64> {
        self.gains
            .iter()
            .find(|entry| entry.channel_index == channel_index)
            .map(|entry| entry.gain)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum VbapError {
    NonFiniteDirection {
        azimuth_deg: f64,
        elevation_deg: f64,
    },
    NonFiniteSpeakerCoordinate {
        channel_index: usize,
    },
    EmptySpeakers,
    InvalidChannelIndex {
        channel_index: usize,
        speaker_count: usize,
    },
    DuplicateChannelIndex {
        channel_index: usize,
    },
    ChannelMaskOverflow {
        channel_index: usize,
    },
    MissingPairs,
    MissingTriplets,
    SingularMatrix {
        dimension: VbapDimension,
        determinant: f64,
    },
    NoValidBasis {
        dimension: VbapDimension,
    },
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteDirection {
                azimuth_deg,
                elevation_deg,
            } => write!(
                f,
                "目标方向包含非有限坐标：方位角={azimuth_deg}，仰角={elevation_deg}"
            ),
            Self::NonFiniteSpeakerCoordinate { channel_index } => {
                write!(f, "扬声器通道 {channel_index} 的坐标包含非有限数值")
            }
            Self::EmptySpeakers => write!(f, "扬声器布局不能为空"),
            Self::InvalidChannelIndex {
                channel_index,
                speaker_count,
            } => write!(
                f,
                "扬声器通道索引 {channel_index} 超出布局范围（总数={speaker_count}）"
            ),
            Self::DuplicateChannelIndex { channel_index } => {
                write!(f, "扬声器通道索引 {channel_index} 存在重复定义")
            }
            Self::ChannelMaskOverflow { channel_index } => write!(
                f,
                "扬声器通道索引 {channel_index} 超出 64 位活跃通道掩码上限"
            ),
            Self::MissingPairs => write!(f, "当前布局未配置可用的二维扬声器对"),
            Self::MissingTriplets => write!(f, "当前布局未配置可用的三维扬声器三元组"),
            Self::SingularMatrix {
                dimension,
                determinant,
            } => {
                let dim_text = match dimension {
                    VbapDimension::TwoD => "二维",
                    VbapDimension::ThreeD => "三维",
                };
                write!(
                    f,
                    "{dim_text}方向余弦矩阵奇异或共面退化（行列式={determinant:.6e}）"
                )
            }
            Self::NoValidBasis { dimension } => {
                let dim_text = match dimension {
                    VbapDimension::TwoD => "二维扬声器对",
                    VbapDimension::ThreeD => "三维扬声器三元组",
                };
                write!(f, "未找到满足非负权重的活跃{dim_text}")
            }
        }
    }
}

impl std::error::Error for VbapError {}

#[derive(Clone, Debug, PartialEq)]
pub struct VbapLayout {
    preset: Option<VbapLayoutPreset>,
    speakers: Vec<SpeakerPosition>,
    pairs: Vec<SpeakerPair>,
    triplets: Vec<SpeakerTriplet>,
}

impl VbapLayout {
    pub fn from_preset(preset: VbapLayoutPreset) -> Self {
        match preset {
            VbapLayoutPreset::Stereo20 => Self {
                preset: Some(preset),
                speakers: vec![
                    SpeakerPosition::new(0, "L", -30.0, 0.0),
                    SpeakerPosition::new(1, "R", 30.0, 0.0),
                ],
                pairs: vec![SpeakerPair::new(0, 1)],
                triplets: Vec::new(),
            },
            VbapLayoutPreset::Surround51 => Self {
                preset: Some(preset),
                speakers: vec![
                    SpeakerPosition::new(0, "L", -30.0, 0.0),
                    SpeakerPosition::new(1, "R", 30.0, 0.0),
                    SpeakerPosition::new(2, "C", 0.0, 0.0),
                    SpeakerPosition::new(3, "Ls", -110.0, 0.0),
                    SpeakerPosition::new(4, "Rs", 110.0, 0.0),
                ],
                pairs: vec![
                    SpeakerPair::new(0, 2),
                    SpeakerPair::new(2, 1),
                    SpeakerPair::new(1, 4),
                    SpeakerPair::new(4, 3),
                    SpeakerPair::new(3, 0),
                ],
                triplets: Vec::new(),
            },
            VbapLayoutPreset::Atmos714 => Self {
                preset: Some(preset),
                speakers: vec![
                    SpeakerPosition::new(0, "L", -30.0, 0.0),
                    SpeakerPosition::new(1, "R", 30.0, 0.0),
                    SpeakerPosition::new(2, "C", 0.0, 0.0),
                    SpeakerPosition::new(3, "Ls", -90.0, 0.0),
                    SpeakerPosition::new(4, "Rs", 90.0, 0.0),
                    SpeakerPosition::new(5, "Lrs", -135.0, 0.0),
                    SpeakerPosition::new(6, "Rrs", 135.0, 0.0),
                    SpeakerPosition::new(7, "Ltf", -45.0, 45.0),
                    SpeakerPosition::new(8, "Rtf", 45.0, 45.0),
                    SpeakerPosition::new(9, "Ltr", -135.0, 45.0),
                    SpeakerPosition::new(10, "Rtr", 135.0, 45.0),
                ],
                pairs: vec![
                    SpeakerPair::new(0, 2),
                    SpeakerPair::new(2, 1),
                    SpeakerPair::new(1, 4),
                    SpeakerPair::new(4, 6),
                    SpeakerPair::new(6, 5),
                    SpeakerPair::new(5, 3),
                    SpeakerPair::new(3, 0),
                ],
                triplets: vec![
                    SpeakerTriplet::new(2, 1, 8),
                    SpeakerTriplet::new(2, 0, 7),
                    SpeakerTriplet::new(2, 8, 7),
                    SpeakerTriplet::new(1, 4, 8),
                    SpeakerTriplet::new(4, 10, 8),
                    SpeakerTriplet::new(4, 6, 10),
                    SpeakerTriplet::new(6, 9, 10),
                    SpeakerTriplet::new(6, 5, 9),
                    SpeakerTriplet::new(5, 3, 9),
                    SpeakerTriplet::new(3, 7, 9),
                    SpeakerTriplet::new(3, 0, 7),
                    SpeakerTriplet::new(7, 8, 10),
                    SpeakerTriplet::new(7, 10, 9),
                ],
            },
        }
    }

    pub fn custom(
        mut speakers: Vec<SpeakerPosition>,
        pairs: Vec<SpeakerPair>,
        triplets: Vec<SpeakerTriplet>,
    ) -> Result<Self, VbapError> {
        if speakers.is_empty() {
            return Err(VbapError::EmptySpeakers);
        }
        speakers.sort_by_key(|item| item.channel_index);
        for (idx, speaker) in speakers.iter().enumerate() {
            if !speaker.azimuth_deg.is_finite() || !speaker.elevation_deg.is_finite() {
                return Err(VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: speaker.channel_index,
                });
            }
            if speaker.channel_index >= MAX_MASK_CHANNELS {
                return Err(VbapError::ChannelMaskOverflow {
                    channel_index: speaker.channel_index,
                });
            }
            if idx > 0 && speakers[idx - 1].channel_index == speaker.channel_index {
                return Err(VbapError::DuplicateChannelIndex {
                    channel_index: speaker.channel_index,
                });
            }
        }
        for pair in &pairs {
            if find_speaker_slot(&speakers, pair.first).is_none() {
                return Err(VbapError::InvalidChannelIndex {
                    channel_index: pair.first,
                    speaker_count: speakers.len(),
                });
            }
            if find_speaker_slot(&speakers, pair.second).is_none() {
                return Err(VbapError::InvalidChannelIndex {
                    channel_index: pair.second,
                    speaker_count: speakers.len(),
                });
            }
        }
        for triplet in &triplets {
            for channel_index in [triplet.first, triplet.second, triplet.third] {
                if find_speaker_slot(&speakers, channel_index).is_none() {
                    return Err(VbapError::InvalidChannelIndex {
                        channel_index,
                        speaker_count: speakers.len(),
                    });
                }
            }
        }
        Ok(Self {
            preset: None,
            speakers,
            pairs,
            triplets,
        })
    }

    pub fn preset(&self) -> Option<VbapLayoutPreset> {
        self.preset
    }

    pub fn speakers(&self) -> &[SpeakerPosition] {
        &self.speakers
    }

    pub fn pairs(&self) -> &[SpeakerPair] {
        &self.pairs
    }

    pub fn triplets(&self) -> &[SpeakerTriplet] {
        &self.triplets
    }

    pub fn pan_2d(
        &self,
        direction: Direction3,
        normalization: NormalizationMode,
    ) -> Result<VbapPanResult, VbapError> {
        if !direction.azimuth_deg.is_finite() || !direction.elevation_deg.is_finite() {
            return Err(VbapError::NonFiniteDirection {
                azimuth_deg: direction.azimuth_deg,
                elevation_deg: direction.elevation_deg,
            });
        }
        if self.pairs.is_empty() {
            return Err(VbapError::MissingPairs);
        }
        let target = UnitVec2::from_azimuth_deg(direction.azimuth_deg).ok_or(
            VbapError::NonFiniteDirection {
                azimuth_deg: direction.azimuth_deg,
                elevation_deg: direction.elevation_deg,
            },
        )?;
        let mut saw_nonsingular = false;
        let mut last_det = 0.0;
        let mut best: Option<(f64, [(usize, f64); 2])> = None;

        for pair in &self.pairs {
            let slot_a = find_speaker_slot(&self.speakers, pair.first).ok_or(
                VbapError::InvalidChannelIndex {
                    channel_index: pair.first,
                    speaker_count: self.speakers.len(),
                },
            )?;
            let slot_b = find_speaker_slot(&self.speakers, pair.second).ok_or(
                VbapError::InvalidChannelIndex {
                    channel_index: pair.second,
                    speaker_count: self.speakers.len(),
                },
            )?;
            let va = UnitVec2::from_azimuth_deg(self.speakers[slot_a].azimuth_deg).ok_or(
                VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: pair.first,
                },
            )?;
            let vb = UnitVec2::from_azimuth_deg(self.speakers[slot_b].azimuth_deg).ok_or(
                VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: pair.second,
                },
            )?;
            let det = va.x * vb.y - vb.x * va.y;
            last_det = det;
            if det.abs() <= DET_EPSILON {
                continue;
            }
            saw_nonsingular = true;
            let raw_a = (vb.y * target.x - vb.x * target.y) / det;
            let raw_b = (-va.y * target.x + va.x * target.y) / det;
            if raw_a >= -WEIGHT_EPSILON && raw_b >= -WEIGHT_EPSILON {
                let wa = raw_a.max(0.0);
                let wb = raw_b.max(0.0);
                let min_w = wa.min(wb);
                let replace = match best {
                    None => true,
                    Some((best_min, _)) => min_w > best_min + WEIGHT_EPSILON,
                };
                if replace {
                    best = Some((min_w, [(slot_a, wa), (slot_b, wb)]));
                }
            }
        }

        if !saw_nonsingular {
            return Err(VbapError::SingularMatrix {
                dimension: VbapDimension::TwoD,
                determinant: last_det,
            });
        }

        let (_, chosen) = best.ok_or(VbapError::NoValidBasis {
            dimension: VbapDimension::TwoD,
        })?;
        self.build_result(VbapDimension::TwoD, normalization, &chosen)
    }

    pub fn pan_3d(
        &self,
        direction: Direction3,
        normalization: NormalizationMode,
    ) -> Result<VbapPanResult, VbapError> {
        let target = UnitVec3::from_angles_deg(direction.azimuth_deg, direction.elevation_deg)
            .ok_or(VbapError::NonFiniteDirection {
                azimuth_deg: direction.azimuth_deg,
                elevation_deg: direction.elevation_deg,
            })?;
        if self.triplets.is_empty() {
            return Err(VbapError::MissingTriplets);
        }
        let mut saw_nonsingular = false;
        let mut last_det = 0.0;
        let mut best: Option<(f64, [(usize, f64); 3])> = None;

        for triplet in &self.triplets {
            let slot_a = find_speaker_slot(&self.speakers, triplet.first).ok_or(
                VbapError::InvalidChannelIndex {
                    channel_index: triplet.first,
                    speaker_count: self.speakers.len(),
                },
            )?;
            let slot_b = find_speaker_slot(&self.speakers, triplet.second).ok_or(
                VbapError::InvalidChannelIndex {
                    channel_index: triplet.second,
                    speaker_count: self.speakers.len(),
                },
            )?;
            let slot_c = find_speaker_slot(&self.speakers, triplet.third).ok_or(
                VbapError::InvalidChannelIndex {
                    channel_index: triplet.third,
                    speaker_count: self.speakers.len(),
                },
            )?;
            let sa = &self.speakers[slot_a];
            let sb = &self.speakers[slot_b];
            let sc = &self.speakers[slot_c];
            let va = UnitVec3::from_angles_deg(sa.azimuth_deg, sa.elevation_deg).ok_or(
                VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: triplet.first,
                },
            )?;
            let vb = UnitVec3::from_angles_deg(sb.azimuth_deg, sb.elevation_deg).ok_or(
                VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: triplet.second,
                },
            )?;
            let vc = UnitVec3::from_angles_deg(sc.azimuth_deg, sc.elevation_deg).ok_or(
                VbapError::NonFiniteSpeakerCoordinate {
                    channel_index: triplet.third,
                },
            )?;
            let vbc = vb.cross(vc);
            let det = va.dot(vbc);
            last_det = det;
            if det.abs() <= DET_EPSILON {
                continue;
            }
            saw_nonsingular = true;
            let raw_a = target.dot(vbc) / det;
            let raw_b = va.dot(target.cross(vc)) / det;
            let raw_c = va.dot(vb.cross(target)) / det;
            if raw_a >= -WEIGHT_EPSILON && raw_b >= -WEIGHT_EPSILON && raw_c >= -WEIGHT_EPSILON {
                let wa = raw_a.max(0.0);
                let wb = raw_b.max(0.0);
                let wc = raw_c.max(0.0);
                let min_w = wa.min(wb).min(wc);
                let replace = match best {
                    None => true,
                    Some((best_min, _)) => min_w > best_min + WEIGHT_EPSILON,
                };
                if replace {
                    best = Some((min_w, [(slot_a, wa), (slot_b, wb), (slot_c, wc)]));
                }
            }
        }

        if !saw_nonsingular {
            return Err(VbapError::SingularMatrix {
                dimension: VbapDimension::ThreeD,
                determinant: last_det,
            });
        }

        let (_, chosen) = best.ok_or(VbapError::NoValidBasis {
            dimension: VbapDimension::ThreeD,
        })?;
        self.build_result(VbapDimension::ThreeD, normalization, &chosen)
    }

    fn build_result(
        &self,
        dimension: VbapDimension,
        normalization: NormalizationMode,
        weights: &[(usize, f64)],
    ) -> Result<VbapPanResult, VbapError> {
        let mut raw_gains = vec![0.0; self.speakers.len()];
        for &(slot, weight) in weights {
            if slot < raw_gains.len() {
                raw_gains[slot] += weight;
            }
        }

        let norm = match normalization {
            NormalizationMode::EqualPower => raw_gains.iter().map(|g| g * g).sum::<f64>().sqrt(),
            NormalizationMode::EqualAmplitude => raw_gains.iter().sum::<f64>(),
        };

        if !norm.is_finite() || norm <= DET_EPSILON {
            return Err(VbapError::NoValidBasis { dimension });
        }

        let mut gains = Vec::with_capacity(self.speakers.len());
        let mut active_indices = Vec::new();
        let mut active_mask = 0u64;
        let mut energy_l2 = 0.0;
        let mut amplitude_l1 = 0.0;

        for (slot, speaker) in self.speakers.iter().enumerate() {
            let value = raw_gains[slot] / norm;
            let cleaned = if value.abs() <= ACTIVE_EPSILON {
                0.0
            } else {
                value
            };
            if cleaned > ACTIVE_EPSILON {
                active_indices.push(speaker.channel_index);
                active_mask |= 1u64 << speaker.channel_index;
            }
            energy_l2 += cleaned * cleaned;
            amplitude_l1 += cleaned;
            gains.push(ChannelGain {
                channel_index: speaker.channel_index,
                label: speaker.label,
                gain: cleaned,
            });
        }

        gains.sort_by_key(|entry| entry.channel_index);
        active_indices.sort_unstable();

        Ok(VbapPanResult {
            dimension,
            normalization,
            active_indices,
            active_mask,
            gains,
            energy_l2,
            amplitude_l1,
        })
    }
}

fn find_speaker_slot(speakers: &[SpeakerPosition], channel_index: usize) -> Option<usize> {
    speakers
        .iter()
        .position(|speaker| speaker.channel_index == channel_index)
}

#[cfg(test)]
mod tests;
