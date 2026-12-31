use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const FULL_CIRCLE_DEG: f64 = 360.0;
const HALF_CIRCLE_DEG: f64 = 180.0;
const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const QUANTIZE_SCALE: f64 = 1_000_000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum HrtfGridError {
    NonFiniteAngle {
        field: &'static str,
    },
    ElevationOutOfRange {
        elevation_deg: f64,
    },
    EmptyElevationRing,
    EmptyAzimuthRing {
        elevation_deg: f64,
    },
    DuplicateElevation {
        elevation_deg: f64,
    },
    DuplicateAzimuth {
        elevation_deg: f64,
        azimuth_deg: f64,
    },
    TapCountMismatch {
        expected: usize,
        actual: usize,
    },
    ZeroTapCount,
    NonFiniteTapValue {
        index: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidHeadRadius {
        radius_m: f64,
    },
    InvalidSpeedOfSound {
        speed_mps: f64,
    },
    InvalidGridSpacing {
        step_deg: f64,
    },
}

impl HrtfGridError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteAngle { .. } => "方位角或仰角包含非法数值（NaN 或无穷大）",
            Self::ElevationOutOfRange { .. } => "仰角超出合法范围（-90.0 到 90.0 度）",
            Self::EmptyElevationRing => "HRTF 网格不包含任何仰角环",
            Self::EmptyAzimuthRing { .. } => "指定仰角环不包含任何方位角采样点",
            Self::DuplicateElevation { .. } => "HRTF 网格存在重复仰角环",
            Self::DuplicateAzimuth { .. } => "同一仰角环存在重复方位角采样点",
            Self::TapCountMismatch { .. } => "HRTF 滤波器抽头长度与网格规范不一致",
            Self::ZeroTapCount => "HRTF 滤波器抽头长度必须大于零",
            Self::NonFiniteTapValue { .. } => {
                "HRTF 滤波器系数或延迟参数包含非法数值（NaN 或无穷大）"
            }
            Self::InvalidSampleRate { .. } => "采样率必须为正有限数值",
            Self::InvalidHeadRadius { .. } => "球头半径必须为正有限数值",
            Self::InvalidSpeedOfSound { .. } => "声速必须为正有限数值",
            Self::InvalidGridSpacing { .. } => "网格步长必须为正有限数值且能覆盖圆周",
        }
    }
}

impl fmt::Display for HrtfGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteAngle { field } => {
                write!(f, "{}（字段：{}）", self.message_zh(), field)
            }
            Self::ElevationOutOfRange { elevation_deg } => {
                write!(f, "{}（当前值：{:.3}°）", self.message_zh(), elevation_deg)
            }
            Self::EmptyElevationRing => write!(f, "{}", self.message_zh()),
            Self::EmptyAzimuthRing { elevation_deg } => {
                write!(f, "{}（仰角：{:.3}°）", self.message_zh(), elevation_deg)
            }
            Self::DuplicateElevation { elevation_deg } => {
                write!(f, "{}（仰角：{:.3}°）", self.message_zh(), elevation_deg)
            }
            Self::DuplicateAzimuth {
                elevation_deg,
                azimuth_deg,
            } => write!(
                f,
                "{}（仰角：{:.3}°，方位角：{:.3}°）",
                self.message_zh(),
                elevation_deg,
                azimuth_deg
            ),
            Self::TapCountMismatch { expected, actual } => write!(
                f,
                "{}（期望：{}，实际：{}）",
                self.message_zh(),
                expected,
                actual
            ),
            Self::ZeroTapCount => write!(f, "{}", self.message_zh()),
            Self::NonFiniteTapValue { index } => {
                write!(f, "{}（索引：{}）", self.message_zh(), index)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "{}（当前值：{:.3} Hz）",
                    self.message_zh(),
                    sample_rate_hz
                )
            }
            Self::InvalidHeadRadius { radius_m } => {
                write!(f, "{}（当前值：{:.6} m）", self.message_zh(), radius_m)
            }
            Self::InvalidSpeedOfSound { speed_mps } => {
                write!(f, "{}（当前值：{:.3} m/s）", self.message_zh(), speed_mps)
            }
            Self::InvalidGridSpacing { step_deg } => {
                write!(f, "{}（当前值：{:.3}°）", self.message_zh(), step_deg)
            }
        }
    }
}

impl Error for HrtfGridError {}

pub fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Result<f64, HrtfGridError> {
    if !azimuth_deg.is_finite() {
        return Err(HrtfGridError::NonFiniteAngle {
            field: "azimuth_deg",
        });
    }
    let mut wrapped = azimuth_deg.rem_euclid(FULL_CIRCLE_DEG);
    if wrapped >= FULL_CIRCLE_DEG || wrapped.abs() < DENORMAL_THRESHOLD {
        wrapped = 0.0;
    }
    Ok(wrapped)
}

pub fn validate_elevation_deg(elevation_deg: f64) -> Result<f64, HrtfGridError> {
    if !elevation_deg.is_finite() {
        return Err(HrtfGridError::NonFiniteAngle {
            field: "elevation_deg",
        });
    }
    if !(MIN_ELEVATION_DEG..=MAX_ELEVATION_DEG).contains(&elevation_deg) {
        return Err(HrtfGridError::ElevationOutOfRange { elevation_deg });
    }
    Ok(flush_denormal(elevation_deg))
}

pub fn angular_distance_deg(a_deg: f64, b_deg: f64) -> f64 {
    let diff = (a_deg - b_deg).rem_euclid(FULL_CIRCLE_DEG);
    if diff > HALF_CIRCLE_DEG {
        FULL_CIRCLE_DEG - diff
    } else {
        diff
    }
}

pub fn standard_ring_azimuths(step_deg: f64) -> Result<Vec<f64>, HrtfGridError> {
    if !step_deg.is_finite() || step_deg <= 0.0 || step_deg > FULL_CIRCLE_DEG {
        return Err(HrtfGridError::InvalidGridSpacing { step_deg });
    }
    let count = (FULL_CIRCLE_DEG / step_deg).floor() as usize;
    if count == 0 {
        return Err(HrtfGridError::InvalidGridSpacing { step_deg });
    }
    let mut azimuths = Vec::with_capacity(count);
    for idx in 0..count {
        let angle = (idx as f64) * step_deg;
        if angle < FULL_CIRCLE_DEG - DENORMAL_THRESHOLD {
            azimuths.push(flush_denormal(angle));
        }
    }
    Ok(azimuths)
}

fn quantize_angle(deg: f64) -> i64 {
    (deg * QUANTIZE_SCALE).round() as i64
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let cleaned = flush_denormal(value);
    fnv1a_update_u64(hash, cleaned.to_bits());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfDirection {
    azimuth_deg: f64,
    elevation_deg: f64,
}

impl HrtfDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, HrtfGridError> {
        let azimuth_deg = normalize_azimuth_deg(azimuth_deg)?;
        let elevation_deg = validate_elevation_deg(elevation_deg)?;
        Ok(Self {
            azimuth_deg,
            elevation_deg,
        })
    }

    pub fn azimuth_deg(&self) -> f64 {
        self.azimuth_deg
    }

    pub fn elevation_deg(&self) -> f64 {
        self.elevation_deg
    }

    pub fn to_unit_vector(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [
            flush_denormal(cos_el * az.sin()),
            flush_denormal(cos_el * az.cos()),
            flush_denormal(el.sin()),
        ]
    }

    pub fn great_circle_distance_deg(&self, other: &Self) -> f64 {
        let v1 = self.to_unit_vector();
        let v2 = other.to_unit_vector();
        let dot = (v1[0] * v2[0] + v1[1] * v2[1] + v1[2] * v2[2]).clamp(-1.0, 1.0);
        flush_denormal(dot.acos().to_degrees())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrtfAcousticParams {
    head_radius_m: f64,
    speed_of_sound_mps: f64,
    sample_rate_hz: f64,
}

impl HrtfAcousticParams {
    pub fn default_for_rate(sample_rate_hz: f64) -> Result<Self, HrtfGridError> {
        Self::new(
            DEFAULT_HEAD_RADIUS_M,
            DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz,
        )
    }

    pub fn new(
        head_radius_m: f64,
        speed_of_sound_mps: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, HrtfGridError> {
        if !head_radius_m.is_finite() || head_radius_m <= 0.0 {
            return Err(HrtfGridError::InvalidHeadRadius {
                radius_m: head_radius_m,
            });
        }
        if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
            return Err(HrtfGridError::InvalidSpeedOfSound {
                speed_mps: speed_of_sound_mps,
            });
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(HrtfGridError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            head_radius_m,
            speed_of_sound_mps,
            sample_rate_hz,
        })
    }

    pub fn head_radius_m(&self) -> f64 {
        self.head_radius_m
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        self.speed_of_sound_mps
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn woodworth_itd_seconds(&self, direction: HrtfDirection) -> f64 {
        let vec = direction.to_unit_vector();
        let lateral = vec[0].clamp(-1.0, 1.0);
        let theta = lateral.abs().asin();
        let sign = if lateral < 0.0 { -1.0 } else { 1.0 };
        let itd = sign * (self.head_radius_m / self.speed_of_sound_mps) * (theta + theta.sin());
        flush_denormal(itd)
    }

    pub fn woodworth_itd_samples(&self, direction: HrtfDirection) -> f64 {
        flush_denormal(self.woodworth_itd_seconds(direction) * self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfSamplePoint {
    pub direction: HrtfDirection,
    pub itd_samples: f64,
    pub ild_db: f64,
    pub left_taps: Vec<f64>,
    pub right_taps: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfElevationRing {
    pub elevation_deg: f64,
    pub points: Vec<HrtfSamplePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BilinearWeights {
    pub lower_ring_index: usize,
    pub upper_ring_index: usize,
    pub lower_az_left: usize,
    pub lower_az_right: usize,
    pub upper_az_left: usize,
    pub upper_az_right: usize,
    pub elevation_t: f64,
    pub lower_az_t: f64,
    pub upper_az_t: f64,
}

impl BilinearWeights {
    pub fn corner_weights(&self) -> [f64; 4] {
        let el_l = 1.0 - self.elevation_t;
        let el_u = self.elevation_t;
        let ll = el_l * (1.0 - self.lower_az_t);
        let lr = el_l * self.lower_az_t;
        let ul = el_u * (1.0 - self.upper_az_t);
        let ur = el_u * self.upper_az_t;
        [
            flush_denormal(ll),
            flush_denormal(lr),
            flush_denormal(ul),
            flush_denormal(ur),
        ]
    }

    pub fn is_normalized(&self, tolerance: f64) -> bool {
        let sum: f64 = self.corner_weights().iter().sum();
        (sum - 1.0).abs() <= tolerance
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedHrtf {
    pub query: HrtfDirection,
    pub itd_samples: f64,
    pub ild_db: f64,
    pub left_taps: Vec<f64>,
    pub right_taps: Vec<f64>,
    pub weights: BilinearWeights,
}

impl InterpolatedHrtf {
    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_f64(&mut hash, self.query.azimuth_deg());
        fnv1a_update_f64(&mut hash, self.query.elevation_deg());
        fnv1a_update_f64(&mut hash, self.itd_samples);
        fnv1a_update_f64(&mut hash, self.ild_db);
        fnv1a_update_u64(&mut hash, self.left_taps.len() as u64);
        for &tap in &self.left_taps {
            fnv1a_update_f64(&mut hash, tap);
        }
        fnv1a_update_u64(&mut hash, self.right_taps.len() as u64);
        for &tap in &self.right_taps {
            fnv1a_update_f64(&mut hash, tap);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HrtfGridSpec {
    sample_rate_hz: f64,
    tap_count: usize,
    rings: Vec<HrtfElevationRing>,
}

impl HrtfGridSpec {
    pub fn new(
        sample_rate_hz: f64,
        tap_count: usize,
        samples: Vec<HrtfSamplePoint>,
    ) -> Result<Self, HrtfGridError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(HrtfGridError::InvalidSampleRate { sample_rate_hz });
        }
        if tap_count == 0 {
            return Err(HrtfGridError::ZeroTapCount);
        }
        if samples.is_empty() {
            return Err(HrtfGridError::EmptyElevationRing);
        }

        let mut grouped: BTreeMap<i64, (f64, BTreeMap<i64, HrtfSamplePoint>)> = BTreeMap::new();
        for sample in samples {
            if !sample.itd_samples.is_finite() {
                return Err(HrtfGridError::NonFiniteTapValue { index: 0 });
            }
            if !sample.ild_db.is_finite() {
                return Err(HrtfGridError::NonFiniteTapValue { index: 1 });
            }
            if sample.left_taps.len() != tap_count {
                return Err(HrtfGridError::TapCountMismatch {
                    expected: tap_count,
                    actual: sample.left_taps.len(),
                });
            }
            if sample.right_taps.len() != tap_count {
                return Err(HrtfGridError::TapCountMismatch {
                    expected: tap_count,
                    actual: sample.right_taps.len(),
                });
            }
            for (idx, &tap) in sample.left_taps.iter().enumerate() {
                if !tap.is_finite() {
                    return Err(HrtfGridError::NonFiniteTapValue { index: idx });
                }
            }
            for (idx, &tap) in sample.right_taps.iter().enumerate() {
                if !tap.is_finite() {
                    return Err(HrtfGridError::NonFiniteTapValue {
                        index: tap_count + idx,
                    });
                }
            }

            let el_key = quantize_angle(sample.direction.elevation_deg());
            let az_key = quantize_angle(sample.direction.azimuth_deg());
            let entry = grouped
                .entry(el_key)
                .or_insert_with(|| (sample.direction.elevation_deg(), BTreeMap::new()));
            if entry.1.contains_key(&az_key) {
                return Err(HrtfGridError::DuplicateAzimuth {
                    elevation_deg: sample.direction.elevation_deg(),
                    azimuth_deg: sample.direction.azimuth_deg(),
                });
            }
            entry.1.insert(az_key, sample);
        }

        let mut rings = Vec::with_capacity(grouped.len());
        for (_, (elevation_deg, az_map)) in grouped {
            if az_map.is_empty() {
                return Err(HrtfGridError::EmptyAzimuthRing { elevation_deg });
            }
            let points: Vec<HrtfSamplePoint> = az_map.into_values().collect();
            rings.push(HrtfElevationRing {
                elevation_deg,
                points,
            });
        }

        Ok(Self {
            sample_rate_hz,
            tap_count,
            rings,
        })
    }

    pub fn from_rings(
        sample_rate_hz: f64,
        tap_count: usize,
        rings: Vec<HrtfElevationRing>,
    ) -> Result<Self, HrtfGridError> {
        if rings.is_empty() {
            return Err(HrtfGridError::EmptyElevationRing);
        }
        let mut seen_elevations: BTreeMap<i64, f64> = BTreeMap::new();
        let mut flat = Vec::new();
        for ring in rings {
            let el_norm = validate_elevation_deg(ring.elevation_deg)?;
            let el_key = quantize_angle(el_norm);
            if seen_elevations.contains_key(&el_key) {
                return Err(HrtfGridError::DuplicateElevation {
                    elevation_deg: el_norm,
                });
            }
            seen_elevations.insert(el_key, el_norm);
            if ring.points.is_empty() {
                return Err(HrtfGridError::EmptyAzimuthRing {
                    elevation_deg: el_norm,
                });
            }
            flat.extend(ring.points);
        }
        Self::new(sample_rate_hz, tap_count, flat)
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn ring_count(&self) -> usize {
        self.rings.len()
    }

    pub fn total_points(&self) -> usize {
        self.rings.iter().map(|r| r.points.len()).sum()
    }

    pub fn rings(&self) -> &[HrtfElevationRing] {
        &self.rings
    }

    pub fn locate_bilinear(&self, query: HrtfDirection) -> Result<BilinearWeights, HrtfGridError> {
        if self.rings.is_empty() {
            return Err(HrtfGridError::EmptyElevationRing);
        }

        let (lower_ring_index, upper_ring_index, elevation_t) =
            locate_elevation_bracket(&self.rings, query.elevation_deg());

        let (lower_az_left, lower_az_right, lower_az_t) =
            locate_azimuth_bracket(&self.rings[lower_ring_index], query.azimuth_deg())?;
        let (upper_az_left, upper_az_right, upper_az_t) =
            locate_azimuth_bracket(&self.rings[upper_ring_index], query.azimuth_deg())?;

        Ok(BilinearWeights {
            lower_ring_index,
            upper_ring_index,
            lower_az_left,
            lower_az_right,
            upper_az_left,
            upper_az_right,
            elevation_t,
            lower_az_t,
            upper_az_t,
        })
    }

    pub fn interpolate(&self, query: HrtfDirection) -> Result<InterpolatedHrtf, HrtfGridError> {
        let weights = self.locate_bilinear(query)?;
        let c = weights.corner_weights();

        let p_ll = &self.rings[weights.lower_ring_index].points[weights.lower_az_left];
        let p_lr = &self.rings[weights.lower_ring_index].points[weights.lower_az_right];
        let p_ul = &self.rings[weights.upper_ring_index].points[weights.upper_az_left];
        let p_ur = &self.rings[weights.upper_ring_index].points[weights.upper_az_right];

        let itd_samples = flush_denormal(
            c[0] * p_ll.itd_samples
                + c[1] * p_lr.itd_samples
                + c[2] * p_ul.itd_samples
                + c[3] * p_ur.itd_samples,
        );
        let ild_db = flush_denormal(
            c[0] * p_ll.ild_db + c[1] * p_lr.ild_db + c[2] * p_ul.ild_db + c[3] * p_ur.ild_db,
        );

        let mut left_taps = vec![0.0; self.tap_count];
        let mut right_taps = vec![0.0; self.tap_count];
        for idx in 0..self.tap_count {
            left_taps[idx] = flush_denormal(
                c[0] * p_ll.left_taps[idx]
                    + c[1] * p_lr.left_taps[idx]
                    + c[2] * p_ul.left_taps[idx]
                    + c[3] * p_ur.left_taps[idx],
            );
            right_taps[idx] = flush_denormal(
                c[0] * p_ll.right_taps[idx]
                    + c[1] * p_lr.right_taps[idx]
                    + c[2] * p_ul.right_taps[idx]
                    + c[3] * p_ur.right_taps[idx],
            );
        }

        Ok(InterpolatedHrtf {
            query,
            itd_samples,
            ild_db,
            left_taps,
            right_taps,
            weights,
        })
    }
}

fn locate_elevation_bracket(
    rings: &[HrtfElevationRing],
    elevation_deg: f64,
) -> (usize, usize, f64) {
    let last = rings.len() - 1;
    if elevation_deg <= rings[0].elevation_deg || rings.len() == 1 {
        return (0, 0, 0.0);
    }
    if elevation_deg >= rings[last].elevation_deg {
        return (last, last, 0.0);
    }
    for idx in 0..last {
        let e0 = rings[idx].elevation_deg;
        let e1 = rings[idx + 1].elevation_deg;
        if elevation_deg >= e0 && elevation_deg <= e1 {
            let span = e1 - e0;
            let t = if span <= DENORMAL_THRESHOLD {
                0.0
            } else {
                ((elevation_deg - e0) / span).clamp(0.0, 1.0)
            };
            return (idx, idx + 1, flush_denormal(t));
        }
    }
    (last, last, 0.0)
}

fn locate_azimuth_bracket(
    ring: &HrtfElevationRing,
    azimuth_deg: f64,
) -> Result<(usize, usize, f64), HrtfGridError> {
    let len = ring.points.len();
    if len == 0 {
        return Err(HrtfGridError::EmptyAzimuthRing {
            elevation_deg: ring.elevation_deg,
        });
    }
    if len == 1 {
        return Ok((0, 0, 0.0));
    }

    let first_az = ring.points[0].direction.azimuth_deg();
    let last_az = ring.points[len - 1].direction.azimuth_deg();

    if azimuth_deg < first_az || azimuth_deg > last_az {
        let span = (FULL_CIRCLE_DEG - last_az) + first_az;
        let offset = if azimuth_deg > last_az {
            azimuth_deg - last_az
        } else {
            (FULL_CIRCLE_DEG - last_az) + azimuth_deg
        };
        let t = if span <= DENORMAL_THRESHOLD {
            0.0
        } else {
            (offset / span).clamp(0.0, 1.0)
        };
        return Ok((len - 1, 0, flush_denormal(t)));
    }

    for idx in 0..(len - 1) {
        let a0 = ring.points[idx].direction.azimuth_deg();
        let a1 = ring.points[idx + 1].direction.azimuth_deg();
        if azimuth_deg >= a0 && azimuth_deg <= a1 {
            let span = a1 - a0;
            let t = if span <= DENORMAL_THRESHOLD {
                0.0
            } else {
                ((azimuth_deg - a0) / span).clamp(0.0, 1.0)
            };
            return Ok((idx, idx + 1, flush_denormal(t)));
        }
    }

    Ok((len - 1, 0, 0.0))
}

#[cfg(test)]
mod tests;
