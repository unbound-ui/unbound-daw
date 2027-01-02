use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum WfsError {
    InvalidCoordinate(String),
    InvalidSpeakerCount {
        count: usize,
        minimum: usize,
    },
    InvalidGeometry(String),
    InvalidEnvironment(String),
    InvalidSource(String),
    InvalidTapering(String),
    InvalidAliasingParameter(String),
    SpeakerIndexOutOfRange {
        index: usize,
        count: usize,
    },
    NoActiveSpeakers {
        source_id: usize,
    },
    DelayExceedsLimit {
        speaker_index: usize,
        delay_ms: f64,
        limit_ms: f64,
    },
}

impl fmt::Display for WfsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate(msg) => write!(f, "坐标参数非法：{}", msg),
            Self::InvalidSpeakerCount { count, minimum } => {
                write!(
                    f,
                    "扬声器数量不足：当前 {} 个，至少需要 {} 个",
                    count, minimum
                )
            }
            Self::InvalidGeometry(msg) => write!(f, "阵列几何配置非法：{}", msg),
            Self::InvalidEnvironment(msg) => write!(f, "声学环境参数非法：{}", msg),
            Self::InvalidSource(msg) => write!(f, "虚拟声源参数非法：{}", msg),
            Self::InvalidTapering(msg) => write!(f, "边缘锥形窗参数非法：{}", msg),
            Self::InvalidAliasingParameter(msg) => {
                write!(f, "空间混叠计算参数非法：{}", msg)
            }
            Self::SpeakerIndexOutOfRange { index, count } => {
                write!(f, "扬声器索引越界：{}，阵列总数 {}", index, count)
            }
            Self::NoActiveSpeakers { source_id } => {
                write!(f, "虚拟声源 {} 未激活任何可用二次声源扬声器", source_id)
            }
            Self::DelayExceedsLimit {
                speaker_index,
                delay_ms,
                limit_ms,
            } => write!(
                f,
                "扬声器 {} 延迟 {:.3} ms 超出上限 {:.3} ms",
                speaker_index, delay_ms, limit_ms
            ),
        }
    }
}

impl Error for WfsError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn distance(self, other: Self) -> f64 {
        self.sub(other).norm()
    }

    pub fn normalize(self) -> Option<Self> {
        let len = self.norm();
        if !len.is_finite() || len <= 1e-12 {
            return None;
        }
        Some(self.scale(1.0 / len))
    }

    pub fn angle_between(self, other: Self) -> Option<f64> {
        let a = self.normalize()?;
        let b = other.normalize()?;
        let cos_val = a.dot(b).clamp(-1.0, 1.0);
        Some(cos_val.acos())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticEnvironment {
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: f64,
    pub reference_distance_m: f64,
    pub max_delay_ms: f64,
}

impl AcousticEnvironment {
    pub fn standard(sample_rate_hz: f64) -> Result<Self, WfsError> {
        Self::new(343.0, sample_rate_hz, 2.0, 500.0)
    }

    pub fn new(
        speed_of_sound_mps: f64,
        sample_rate_hz: f64,
        reference_distance_m: f64,
        max_delay_ms: f64,
    ) -> Result<Self, WfsError> {
        if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
            return Err(WfsError::InvalidEnvironment(
                "声速必须为大于 0 的有限数值".to_string(),
            ));
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(WfsError::InvalidEnvironment(
                "采样率必须为大于 0 的有限数值".to_string(),
            ));
        }
        if !reference_distance_m.is_finite() || reference_distance_m <= 0.0 {
            return Err(WfsError::InvalidEnvironment(
                "参考听音距离必须为大于 0 的有限数值".to_string(),
            ));
        }
        if !max_delay_ms.is_finite() || max_delay_ms <= 0.0 {
            return Err(WfsError::InvalidEnvironment(
                "最大允许延迟必须为大于 0 的有限数值".to_string(),
            ));
        }
        Ok(Self {
            speed_of_sound_mps,
            sample_rate_hz,
            reference_distance_m,
            max_delay_ms,
        })
    }

    pub fn nyquist_hz(&self) -> f64 {
        self.sample_rate_hz * 0.5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayGeometryKind {
    Linear,
    Circular,
    Polyline,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SecondarySource {
    pub index: usize,
    pub position: Vec2,
    pub inward_normal: Vec2,
    pub tangent: Vec2,
    pub spacing_m: f64,
    pub arc_position_m: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondarySourceArray {
    kind: ArrayGeometryKind,
    speakers: Vec<SecondarySource>,
    is_closed: bool,
    total_length_m: f64,
    mean_spacing_m: f64,
    max_spacing_m: f64,
    center: Vec2,
    index_map: BTreeMap<usize, usize>,
    tags: BTreeSet<String>,
}

impl SecondarySourceArray {
    pub fn build_linear(
        start: Vec2,
        end: Vec2,
        speaker_count: usize,
        normal_left: bool,
    ) -> Result<Self, WfsError> {
        if !start.is_finite() || !end.is_finite() {
            return Err(WfsError::InvalidCoordinate(
                "线性阵列端点必须为有限坐标".to_string(),
            ));
        }
        if speaker_count < 2 {
            return Err(WfsError::InvalidSpeakerCount {
                count: speaker_count,
                minimum: 2,
            });
        }
        let span = end.sub(start);
        let length = span.norm();
        if !length.is_finite() || length <= 1e-9 {
            return Err(WfsError::InvalidGeometry(
                "线性阵列总长度必须大于 0".to_string(),
            ));
        }
        let tangent = match span.normalize() {
            Some(v) => v,
            None => {
                return Err(WfsError::InvalidGeometry(
                    "无法归一化线性阵列切向量".to_string(),
                ));
            }
        };
        let inward_normal = if normal_left {
            Vec2::new(-tangent.y, tangent.x)
        } else {
            Vec2::new(tangent.y, -tangent.x)
        };
        let spacing = length / (speaker_count - 1) as f64;
        let mut speakers = Vec::with_capacity(speaker_count);
        let mut index_map = BTreeMap::new();
        for idx in 0..speaker_count {
            let arc = idx as f64 * spacing;
            let position = start.add(tangent.scale(arc));
            speakers.push(SecondarySource {
                index: idx,
                position,
                inward_normal,
                tangent,
                spacing_m: spacing,
                arc_position_m: arc,
            });
            index_map.insert(idx, idx);
        }
        let center = start.add(end).scale(0.5);
        let mut tags = BTreeSet::new();
        tags.insert("linear".to_string());
        tags.insert("open".to_string());
        Ok(Self {
            kind: ArrayGeometryKind::Linear,
            speakers,
            is_closed: false,
            total_length_m: length,
            mean_spacing_m: spacing,
            max_spacing_m: spacing,
            center,
            index_map,
            tags,
        })
    }

    pub fn build_circular(
        center: Vec2,
        radius_m: f64,
        speaker_count: usize,
    ) -> Result<Self, WfsError> {
        if !center.is_finite() {
            return Err(WfsError::InvalidCoordinate(
                "环形阵列圆心必须为有限坐标".to_string(),
            ));
        }
        if !radius_m.is_finite() || radius_m <= 0.0 {
            return Err(WfsError::InvalidGeometry(
                "环形阵列半径必须为大于 0 的有限数值".to_string(),
            ));
        }
        if speaker_count < 3 {
            return Err(WfsError::InvalidSpeakerCount {
                count: speaker_count,
                minimum: 3,
            });
        }
        let total_length_m = 2.0 * PI * radius_m;
        let arc_spacing = total_length_m / speaker_count as f64;
        let chord_spacing = 2.0 * radius_m * (PI / speaker_count as f64).sin();
        let mut speakers = Vec::with_capacity(speaker_count);
        let mut index_map = BTreeMap::new();
        for idx in 0..speaker_count {
            let theta = 2.0 * PI * (idx as f64) / (speaker_count as f64);
            let radial = Vec2::new(theta.cos(), theta.sin());
            let position = center.add(radial.scale(radius_m));
            let inward_normal = radial.scale(-1.0);
            let tangent = Vec2::new(-theta.sin(), theta.cos());
            speakers.push(SecondarySource {
                index: idx,
                position,
                inward_normal,
                tangent,
                spacing_m: chord_spacing,
                arc_position_m: idx as f64 * arc_spacing,
            });
            index_map.insert(idx, idx);
        }
        let mut tags = BTreeSet::new();
        tags.insert("circular".to_string());
        tags.insert("closed".to_string());
        Ok(Self {
            kind: ArrayGeometryKind::Circular,
            speakers,
            is_closed: true,
            total_length_m,
            mean_spacing_m: chord_spacing,
            max_spacing_m: chord_spacing,
            center,
            index_map,
            tags,
        })
    }

    pub fn build_polyline(
        vertices: &[Vec2],
        closed: bool,
        speaker_count: usize,
        normal_left: bool,
    ) -> Result<Self, WfsError> {
        let min_vertices = if closed { 3 } else { 2 };
        if vertices.len() < min_vertices {
            return Err(WfsError::InvalidGeometry(format!(
                "折线阵列至少需要 {} 个顶点，当前 {} 个",
                min_vertices,
                vertices.len()
            )));
        }
        if vertices.iter().any(|v| !v.is_finite()) {
            return Err(WfsError::InvalidCoordinate(
                "折线阵列顶点必须全部为有限坐标".to_string(),
            ));
        }
        let min_speakers = if closed { 3 } else { 2 };
        if speaker_count < min_speakers {
            return Err(WfsError::InvalidSpeakerCount {
                count: speaker_count,
                minimum: min_speakers,
            });
        }
        let seg_count = if closed {
            vertices.len()
        } else {
            vertices.len() - 1
        };
        let mut seg_starts = Vec::with_capacity(seg_count);
        let mut seg_tangents = Vec::with_capacity(seg_count);
        let mut seg_lengths = Vec::with_capacity(seg_count);
        let mut seg_cum = Vec::with_capacity(seg_count + 1);
        seg_cum.push(0.0);
        let mut total_length_m = 0.0;
        for seg_idx in 0..seg_count {
            let a = vertices[seg_idx];
            let b = vertices[(seg_idx + 1) % vertices.len()];
            let delta = b.sub(a);
            let seg_len = delta.norm();
            if !seg_len.is_finite() || seg_len <= 1e-9 {
                return Err(WfsError::InvalidGeometry(format!(
                    "折线阵列第 {} 段长度过短或重合",
                    seg_idx
                )));
            }
            let tangent = match delta.normalize() {
                Some(t) => t,
                None => {
                    return Err(WfsError::InvalidGeometry(format!(
                        "折线阵列第 {} 段切向量无法归一化",
                        seg_idx
                    )));
                }
            };
            seg_starts.push(a);
            seg_tangents.push(tangent);
            seg_lengths.push(seg_len);
            total_length_m += seg_len;
            seg_cum.push(total_length_m);
        }
        let spacing = if closed {
            total_length_m / speaker_count as f64
        } else {
            total_length_m / (speaker_count - 1) as f64
        };
        let mut speakers = Vec::with_capacity(speaker_count);
        let mut index_map = BTreeMap::new();
        let mut centroid = Vec2::new(0.0, 0.0);
        for idx in 0..speaker_count {
            let arc = (idx as f64 * spacing).min(total_length_m);
            let mut seg_idx = seg_count - 1;
            for candidate in 0..seg_count {
                if arc <= seg_cum[candidate + 1] + 1e-12 {
                    seg_idx = candidate;
                    break;
                }
            }
            let local_d = (arc - seg_cum[seg_idx]).clamp(0.0, seg_lengths[seg_idx]);
            let tangent = seg_tangents[seg_idx];
            let position = seg_starts[seg_idx].add(tangent.scale(local_d));
            let inward_normal = if normal_left {
                Vec2::new(-tangent.y, tangent.x)
            } else {
                Vec2::new(tangent.y, -tangent.x)
            };
            centroid = centroid.add(position);
            speakers.push(SecondarySource {
                index: idx,
                position,
                inward_normal,
                tangent,
                spacing_m: spacing,
                arc_position_m: arc,
            });
            index_map.insert(idx, idx);
        }
        let center = centroid.scale(1.0 / speaker_count as f64);
        let mut max_spacing_m = spacing;
        if speaker_count >= 2 {
            let pair_count = if closed {
                speaker_count
            } else {
                speaker_count - 1
            };
            let mut sum_dist = 0.0;
            let mut peak_dist = 0.0;
            for idx in 0..pair_count {
                let d = speakers[idx]
                    .position
                    .distance(speakers[(idx + 1) % speaker_count].position);
                sum_dist += d;
                if d > peak_dist {
                    peak_dist = d;
                }
            }
            max_spacing_m = peak_dist.max(spacing * 0.5);
            let mean_spacing_m = sum_dist / pair_count as f64;
            let mut tags = BTreeSet::new();
            tags.insert("polyline".to_string());
            tags.insert(if closed {
                "closed".to_string()
            } else {
                "open".to_string()
            });
            return Ok(Self {
                kind: ArrayGeometryKind::Polyline,
                speakers,
                is_closed: closed,
                total_length_m,
                mean_spacing_m,
                max_spacing_m,
                center,
                index_map,
                tags,
            });
        }
        let mut tags = BTreeSet::new();
        tags.insert("polyline".to_string());
        Ok(Self {
            kind: ArrayGeometryKind::Polyline,
            speakers,
            is_closed: closed,
            total_length_m,
            mean_spacing_m: spacing,
            max_spacing_m,
            center,
            index_map,
            tags,
        })
    }

    pub fn kind(&self) -> ArrayGeometryKind {
        self.kind
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    pub fn speaker_count(&self) -> usize {
        self.speakers.len()
    }

    pub fn speakers(&self) -> &[SecondarySource] {
        &self.speakers
    }

    pub fn speaker(&self, index: usize) -> Result<&SecondarySource, WfsError> {
        match self.index_map.get(&index) {
            Some(&pos) => Ok(&self.speakers[pos]),
            None => Err(WfsError::SpeakerIndexOutOfRange {
                index,
                count: self.speakers.len(),
            }),
        }
    }

    pub fn total_length_m(&self) -> f64 {
        self.total_length_m
    }

    pub fn mean_spacing_m(&self) -> f64 {
        self.mean_spacing_m
    }

    pub fn max_spacing_m(&self) -> f64 {
        self.max_spacing_m
    }

    pub fn center(&self) -> Vec2 {
        self.center
    }

    pub fn tags(&self) -> &BTreeSet<String> {
        &self.tags
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VirtualSourceKind {
    PointSource {
        position: Vec2,
    },
    PlaneWave {
        direction: Vec2,
    },
    FocusedSource {
        position: Vec2,
        focus_direction: Vec2,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VirtualSource {
    pub id: usize,
    pub kind: VirtualSourceKind,
    pub gain: f64,
    pub reference_position: Option<Vec2>,
}

impl VirtualSource {
    pub fn point(id: usize, position: Vec2, gain: f64) -> Result<Self, WfsError> {
        let source = Self {
            id,
            kind: VirtualSourceKind::PointSource { position },
            gain,
            reference_position: None,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn plane_wave(id: usize, direction: Vec2, gain: f64) -> Result<Self, WfsError> {
        let unit = match direction.normalize() {
            Some(v) => v,
            None => {
                return Err(WfsError::InvalidSource(
                    "平面波传播方向向量长度必须大于 0".to_string(),
                ));
            }
        };
        let source = Self {
            id,
            kind: VirtualSourceKind::PlaneWave { direction: unit },
            gain,
            reference_position: None,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn focused(
        id: usize,
        position: Vec2,
        focus_direction: Vec2,
        gain: f64,
    ) -> Result<Self, WfsError> {
        let unit = match focus_direction.normalize() {
            Some(v) => v,
            None => {
                return Err(WfsError::InvalidSource(
                    "聚焦声源主发射方向向量长度必须大于 0".to_string(),
                ));
            }
        };
        let source = Self {
            id,
            kind: VirtualSourceKind::FocusedSource {
                position,
                focus_direction: unit,
            },
            gain,
            reference_position: None,
        };
        source.validate()?;
        Ok(source)
    }

    pub fn with_reference_position(mut self, reference_position: Vec2) -> Result<Self, WfsError> {
        if !reference_position.is_finite() {
            return Err(WfsError::InvalidCoordinate(
                "参考听音位置必须为有限坐标".to_string(),
            ));
        }
        self.reference_position = Some(reference_position);
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), WfsError> {
        if !self.gain.is_finite() || self.gain < 0.0 {
            return Err(WfsError::InvalidSource(
                "虚拟声源增益必须为非负有限数值".to_string(),
            ));
        }
        if let Some(pos) = self.reference_position
            && !pos.is_finite()
        {
            return Err(WfsError::InvalidCoordinate(
                "参考听音位置必须为有限坐标".to_string(),
            ));
        }
        match self.kind {
            VirtualSourceKind::PointSource { position } => {
                if !position.is_finite() {
                    return Err(WfsError::InvalidCoordinate(
                        "点声源坐标必须为有限数值".to_string(),
                    ));
                }
            }
            VirtualSourceKind::PlaneWave { direction } => {
                if !direction.is_finite() || direction.norm() <= 1e-12 {
                    return Err(WfsError::InvalidSource(
                        "平面波方向向量必须为非零有限向量".to_string(),
                    ));
                }
            }
            VirtualSourceKind::FocusedSource {
                position,
                focus_direction,
            } => {
                if !position.is_finite() {
                    return Err(WfsError::InvalidCoordinate(
                        "聚焦声源坐标必须为有限数值".to_string(),
                    ));
                }
                if !focus_direction.is_finite() || focus_direction.norm() <= 1e-12 {
                    return Err(WfsError::InvalidSource(
                        "聚焦声源主方向向量必须为非零有限向量".to_string(),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaperingConfig {
    pub enabled: bool,
    pub edge_fraction: f64,
    pub min_weight: f64,
}

impl TaperingConfig {
    pub fn default_cosine() -> Self {
        Self {
            enabled: true,
            edge_fraction: 0.2,
            min_weight: 0.0,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            edge_fraction: 0.2,
            min_weight: 1.0,
        }
    }

    pub fn new(enabled: bool, edge_fraction: f64, min_weight: f64) -> Result<Self, WfsError> {
        if !edge_fraction.is_finite() || edge_fraction <= 0.0 || edge_fraction > 0.5 {
            return Err(WfsError::InvalidTapering(
                "边缘锥形窗比例必须在 (0.0, 0.5] 范围内".to_string(),
            ));
        }
        if !min_weight.is_finite() || !(0.0..1.0).contains(&min_weight) {
            return Err(WfsError::InvalidTapering(
                "边缘最小权重必须在 [0.0, 1.0) 范围内".to_string(),
            ));
        }
        Ok(Self {
            enabled,
            edge_fraction,
            min_weight,
        })
    }

    pub fn weight_at_normalized_pos(&self, u: f64) -> Result<f64, WfsError> {
        if !u.is_finite() {
            return Err(WfsError::InvalidTapering(
                "归一化位置必须为有限数值".to_string(),
            ));
        }
        if !self.enabled {
            return Ok(1.0);
        }
        let clamped = u.clamp(0.0, 1.0);
        let edge_dist = clamped.min(1.0 - clamped);
        if edge_dist >= self.edge_fraction {
            return Ok(1.0);
        }
        let t = edge_dist / self.edge_fraction;
        let cosine = 0.5 * (1.0 - (PI * t).cos());
        Ok(self.min_weight + (1.0 - self.min_weight) * cosine)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AliasingReport {
    pub nominal_aliasing_hz: f64,
    pub worst_case_aliasing_hz: f64,
    pub per_speaker_aliasing_hz: BTreeMap<usize, f64>,
    pub exceeds_nyquist: bool,
    pub recommended_max_spacing_m: f64,
}

pub fn compute_spatial_aliasing_hz(
    spacing_m: f64,
    speed_of_sound_mps: f64,
    source_incidence_rad: f64,
    listener_incidence_rad: f64,
) -> Result<f64, WfsError> {
    if !spacing_m.is_finite() || spacing_m <= 0.0 {
        return Err(WfsError::InvalidAliasingParameter(
            "扬声器间距必须为大于 0 的有限数值".to_string(),
        ));
    }
    if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
        return Err(WfsError::InvalidAliasingParameter(
            "声速必须为大于 0 的有限数值".to_string(),
        ));
    }
    if !source_incidence_rad.is_finite() || !listener_incidence_rad.is_finite() {
        return Err(WfsError::InvalidAliasingParameter(
            "入射角与听音角必须为有限弧度值".to_string(),
        ));
    }
    let denom_factor =
        (source_incidence_rad.sin().abs() + listener_incidence_rad.sin().abs()).max(1e-6);
    Ok(speed_of_sound_mps / (spacing_m * denom_factor))
}

pub fn recommended_max_spacing_m(
    target_freq_hz: f64,
    speed_of_sound_mps: f64,
) -> Result<f64, WfsError> {
    if !target_freq_hz.is_finite() || target_freq_hz <= 0.0 {
        return Err(WfsError::InvalidAliasingParameter(
            "目标上限频率必须为大于 0 的有限数值".to_string(),
        ));
    }
    if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
        return Err(WfsError::InvalidAliasingParameter(
            "声速必须为大于 0 的有限数值".to_string(),
        ));
    }
    Ok(speed_of_sound_mps / (2.0 * target_freq_hz))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelDriveEntry {
    pub speaker_index: usize,
    pub active: bool,
    pub delay_seconds: f64,
    pub delay_samples: f64,
    pub raw_gain: f64,
    pub taper_weight: f64,
    pub calibrated_gain: f64,
    pub incidence_angle_rad: f64,
    pub aliasing_limit_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrivingTable {
    pub source_id: usize,
    pub causal_offset_seconds: f64,
    pub reference_calibration_gain: f64,
    pub entries: Vec<ChannelDriveEntry>,
    pub active_speaker_indices: BTreeSet<usize>,
    pub by_speaker: BTreeMap<usize, ChannelDriveEntry>,
    pub aliasing_report: AliasingReport,
}

impl DrivingTable {
    pub fn active_count(&self) -> usize {
        self.active_speaker_indices.len()
    }

    pub fn max_delay_seconds(&self) -> f64 {
        self.entries
            .iter()
            .filter(|e| e.active)
            .map(|e| e.delay_seconds)
            .fold(0.0, f64::max)
    }

    pub fn min_aliasing_hz(&self) -> Option<f64> {
        self.aliasing_report
            .per_speaker_aliasing_hz
            .values()
            .copied()
            .reduce(f64::min)
    }

    pub fn validate_delays(&self, max_delay_ms: f64) -> Result<(), WfsError> {
        if !max_delay_ms.is_finite() || max_delay_ms <= 0.0 {
            return Err(WfsError::InvalidEnvironment(
                "最大允许延迟必须为大于 0 的有限数值".to_string(),
            ));
        }
        for entry in &self.entries {
            if entry.active {
                let delay_ms = entry.delay_seconds * 1000.0;
                if delay_ms > max_delay_ms {
                    return Err(WfsError::DelayExceedsLimit {
                        speaker_index: entry.speaker_index,
                        delay_ms,
                        limit_ms: max_delay_ms,
                    });
                }
            }
        }
        Ok(())
    }
}

fn compute_closed_active_taper(
    active_flags: &[bool],
    config: &TaperingConfig,
) -> Result<Vec<f64>, WfsError> {
    let n = active_flags.len();
    if n == 0 || !config.enabled {
        return Ok(vec![1.0; n]);
    }
    let active_indices: Vec<usize> = active_flags
        .iter()
        .enumerate()
        .filter_map(|(i, &flag)| if flag { Some(i) } else { None })
        .collect();
    if active_indices.len() == n || active_indices.is_empty() {
        return Ok(vec![1.0; n]);
    }
    let mut run_order = Vec::with_capacity(active_indices.len());
    let mut start_pos = 0;
    for pos in 0..n {
        if active_flags[pos] && !active_flags[(pos + n - 1) % n] {
            start_pos = pos;
            break;
        }
    }
    for offset in 0..n {
        let idx = (start_pos + offset) % n;
        if active_flags[idx] {
            run_order.push(idx);
        }
    }
    let mut weights = vec![0.0; n];
    let denom = (run_order.len().saturating_sub(1)).max(1) as f64;
    for (rank, idx) in run_order.iter().enumerate() {
        let u = if run_order.len() == 1 {
            0.5
        } else {
            rank as f64 / denom
        };
        weights[*idx] = config.weight_at_normalized_pos(u)?;
    }
    Ok(weights)
}

pub fn synthesize_driving_table(
    array: &SecondarySourceArray,
    source: &VirtualSource,
    env: &AcousticEnvironment,
    tapering: &TaperingConfig,
    target_aliasing_hz: f64,
) -> Result<DrivingTable, WfsError> {
    source.validate()?;
    if !target_aliasing_hz.is_finite() || target_aliasing_hz <= 0.0 {
        return Err(WfsError::InvalidAliasingParameter(
            "目标混叠校验频率必须为大于 0 的有限数值".to_string(),
        ));
    }
    let c = env.speed_of_sound_mps;
    let fs = env.sample_rate_hz;
    let d_ref = env.reference_distance_m;
    let count = array.speaker_count();

    let mut active_flags = vec![false; count];
    let mut raw_delays = vec![0.0; count];
    let mut raw_gains = vec![0.0; count];
    let mut incidence_angles = vec![0.0; count];

    for (idx, spk) in array.speakers().iter().enumerate() {
        match source.kind {
            VirtualSourceKind::PointSource { position } => {
                let vec_to_spk = spk.position.sub(position);
                let dist = vec_to_spk.norm().max(1e-6);
                let dir = vec_to_spk.scale(1.0 / dist);
                let cos_phi = dir.dot(spk.inward_normal);
                if cos_phi > 1e-6 {
                    active_flags[idx] = true;
                    raw_delays[idx] = dist / c;
                    let amp = (d_ref / (dist + d_ref)).sqrt() * cos_phi / dist.sqrt();
                    raw_gains[idx] = amp;
                    incidence_angles[idx] = cos_phi.clamp(-1.0, 1.0).acos();
                }
            }
            VirtualSourceKind::PlaneWave { direction } => {
                let cos_phi = direction.dot(spk.inward_normal);
                if cos_phi > 1e-6 {
                    active_flags[idx] = true;
                    let rel = spk.position.sub(array.center());
                    raw_delays[idx] = rel.dot(direction) / c;
                    raw_gains[idx] = 2.0 * cos_phi;
                    incidence_angles[idx] = cos_phi.clamp(-1.0, 1.0).acos();
                }
            }
            VirtualSourceKind::FocusedSource {
                position,
                focus_direction,
            } => {
                let spk_to_focus = position.sub(spk.position);
                let dist = spk_to_focus.norm().max(1e-6);
                let dir_to_focus = spk_to_focus.scale(1.0 / dist);
                let cos_normal = dir_to_focus.dot(spk.inward_normal);
                let cos_orient = dir_to_focus.dot(focus_direction);
                if cos_normal > 1e-6 && cos_orient > 1e-6 {
                    active_flags[idx] = true;
                    raw_delays[idx] = -dist / c;
                    let amp = (d_ref / (dist + d_ref)).sqrt() * cos_normal / dist.sqrt();
                    raw_gains[idx] = amp;
                    incidence_angles[idx] = cos_normal.clamp(-1.0, 1.0).acos();
                }
            }
        }
    }

    if !active_flags.iter().any(|&a| a) {
        return Err(WfsError::NoActiveSpeakers {
            source_id: source.id,
        });
    }

    let min_raw_delay = active_flags
        .iter()
        .enumerate()
        .filter_map(|(i, &active)| if active { Some(raw_delays[i]) } else { None })
        .fold(f64::INFINITY, f64::min);

    let causal_offset_seconds = if min_raw_delay < 0.0 {
        -min_raw_delay
    } else {
        0.0
    };

    let taper_weights = if array.is_closed() {
        compute_closed_active_taper(&active_flags, tapering)?
    } else {
        let mut weights = Vec::with_capacity(count);
        let denom = (count.saturating_sub(1)).max(1) as f64;
        for idx in 0..count {
            let u = idx as f64 / denom;
            weights.push(tapering.weight_at_normalized_pos(u)?);
        }
        weights
    };

    let calibration_target_gain = match source.reference_position {
        Some(ref_pos) => {
            let mut sum_weighted = 0.0;
            for (idx, spk) in array.speakers().iter().enumerate() {
                if active_flags[idx] {
                    let dist = spk.position.distance(ref_pos).max(1e-3);
                    sum_weighted += (raw_gains[idx] * taper_weights[idx]) / dist.sqrt();
                }
            }
            if sum_weighted > 1e-9 {
                source.gain / sum_weighted
            } else {
                source.gain
            }
        }
        None => {
            let peak_weighted = active_flags
                .iter()
                .enumerate()
                .filter_map(|(i, &active)| {
                    if active {
                        Some(raw_gains[i] * taper_weights[i])
                    } else {
                        None
                    }
                })
                .fold(0.0, f64::max);
            if peak_weighted > 1e-9 {
                source.gain / peak_weighted
            } else {
                source.gain
            }
        }
    };

    let mut entries = Vec::with_capacity(count);
    let mut active_speaker_indices = BTreeSet::new();
    let mut by_speaker = BTreeMap::new();
    let mut per_speaker_aliasing_hz = BTreeMap::new();
    let mut nominal_sum = 0.0;
    let mut nominal_count = 0usize;
    let mut exceeds_nyquist = false;

    for (idx, spk) in array.speakers().iter().enumerate() {
        let active = active_flags[idx];
        let delay_seconds = if active {
            raw_delays[idx] + causal_offset_seconds
        } else {
            0.0
        };
        let delay_samples = delay_seconds * fs;
        let taper_weight = if active { taper_weights[idx] } else { 0.0 };
        let calibrated_gain = if active {
            raw_gains[idx] * taper_weight * calibration_target_gain
        } else {
            0.0
        };
        let aliasing_limit_hz = if active {
            let raw_alias =
                compute_spatial_aliasing_hz(spk.spacing_m, c, incidence_angles[idx], 0.0)?;
            let capped = raw_alias.min(env.nyquist_hz());
            if raw_alias > env.nyquist_hz() {
                exceeds_nyquist = true;
            }
            per_speaker_aliasing_hz.insert(idx, capped);
            nominal_sum += capped;
            nominal_count += 1;
            capped
        } else {
            0.0
        };
        if active {
            active_speaker_indices.insert(idx);
        }
        let entry = ChannelDriveEntry {
            speaker_index: idx,
            active,
            delay_seconds,
            delay_samples,
            raw_gain: if active { raw_gains[idx] } else { 0.0 },
            taper_weight,
            calibrated_gain,
            incidence_angle_rad: incidence_angles[idx],
            aliasing_limit_hz,
        };
        by_speaker.insert(idx, entry);
        entries.push(entry);
    }

    let worst_case_aliasing_hz = (c / (2.0 * array.max_spacing_m())).min(env.nyquist_hz());
    let nominal_aliasing_hz = if nominal_count > 0 {
        nominal_sum / nominal_count as f64
    } else {
        worst_case_aliasing_hz
    };
    let rec_spacing = recommended_max_spacing_m(target_aliasing_hz, c)?;

    let table = DrivingTable {
        source_id: source.id,
        causal_offset_seconds,
        reference_calibration_gain: calibration_target_gain,
        entries,
        active_speaker_indices,
        by_speaker,
        aliasing_report: AliasingReport {
            nominal_aliasing_hz,
            worst_case_aliasing_hz,
            per_speaker_aliasing_hz,
            exceeds_nyquist,
            recommended_max_spacing_m: rec_spacing,
        },
    };
    table.validate_delays(env.max_delay_ms)?;
    Ok(table)
}
