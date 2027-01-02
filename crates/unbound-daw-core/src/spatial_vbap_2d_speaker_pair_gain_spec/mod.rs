use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SPEAKER_COUNT: usize = 3;
const FULL_CIRCLE_DEG: f64 = 360.0;
const MAX_SPAN_DEG: f64 = 180.0;
const MIN_AZIMUTH_GAP_DEG: f64 = 1.0e-6;
const DETERMINANT_EPS: f64 = 1.0e-9;
const NEGATIVE_GAIN_EPS: f64 = 1.0e-9;
const NORM_EPS: f64 = 1.0e-12;
const TARGET_L2_NORM: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speaker2d {
    pub id: u32,
    pub azimuth_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerPair2d {
    pub first: Speaker2d,
    pub second: Speaker2d,
    pub span_deg: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dGainResult {
    pub source_azimuth_deg: f64,
    pub pair: SpeakerPair2d,
    pub raw_gain_a: f64,
    pub raw_gain_b: f64,
    pub gain_a: f64,
    pub gain_b: f64,
    pub determinant: f64,
    pub l2_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Vbap2dError {
    TooFewSpeakers {
        count: usize,
    },
    NonFiniteAzimuth {
        speaker_id: u32,
        azimuth_deg: f64,
    },
    NonFiniteSourceAzimuth {
        azimuth_deg: f64,
    },
    DuplicateSpeakerId {
        speaker_id: u32,
    },
    DuplicateAzimuth {
        first_id: u32,
        second_id: u32,
        azimuth_deg: f64,
    },
    AngularSpanTooWide {
        first_id: u32,
        second_id: u32,
        span_deg: f64,
    },
    SingularSpeakerPair {
        first_id: u32,
        second_id: u32,
        determinant: f64,
    },
    NegativeGain {
        first_id: u32,
        second_id: u32,
        raw_gain_a: f64,
        raw_gain_b: f64,
    },
    ZeroGainNorm {
        first_id: u32,
        second_id: u32,
    },
    InvalidPowerNorm {
        target: f64,
        actual: f64,
    },
    PairNotFound {
        source_azimuth_deg: f64,
    },
    InvalidTolerance {
        tolerance: f64,
    },
}

impl fmt::Display for Vbap2dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewSpeakers { count } => {
                write!(
                    f,
                    "扬声器数量不足：至少需要 {MIN_SPEAKER_COUNT} 只，当前为 {count} 只"
                )
            }
            Self::NonFiniteAzimuth {
                speaker_id,
                azimuth_deg,
            } => {
                write!(f, "扬声器 {speaker_id} 的方位角非有限数值：{azimuth_deg}")
            }
            Self::NonFiniteSourceAzimuth { azimuth_deg } => {
                write!(f, "声源方位角非有限数值：{azimuth_deg}")
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "检测到重复的扬声器编号：{speaker_id}")
            }
            Self::DuplicateAzimuth {
                first_id,
                second_id,
                azimuth_deg,
            } => {
                write!(
                    f,
                    "扬声器 {first_id} 与 {second_id} 方位角重复或过于接近：{azimuth_deg:.6} 度"
                )
            }
            Self::AngularSpanTooWide {
                first_id,
                second_id,
                span_deg,
            } => {
                write!(
                    f,
                    "相邻扬声器 {first_id} 与 {second_id} 跨角过大：{span_deg:.6} 度，必须严格小于 180 度"
                )
            }
            Self::SingularSpeakerPair {
                first_id,
                second_id,
                determinant,
            } => {
                write!(
                    f,
                    "扬声器对 ({first_id}, {second_id}) 方向矩阵奇异，行列式为 {determinant:.9}"
                )
            }
            Self::NegativeGain {
                first_id,
                second_id,
                raw_gain_a,
                raw_gain_b,
            } => {
                write!(
                    f,
                    "扬声器对 ({first_id}, {second_id}) 求解得到负增益：({raw_gain_a:.6}, {raw_gain_b:.6})"
                )
            }
            Self::ZeroGainNorm {
                first_id,
                second_id,
            } => {
                write!(f, "扬声器对 ({first_id}, {second_id}) 增益范数为零")
            }
            Self::InvalidPowerNorm { target, actual } => {
                write!(
                    f,
                    "等功率归一化校验失败：目标 L2 范数 {target:.6}，实际 {actual:.6}"
                )
            }
            Self::PairNotFound { source_azimuth_deg } => {
                write!(
                    f,
                    "未能为声源方位角 {source_azimuth_deg:.6} 度找到相邻扬声器对"
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "归一化容差无效：{tolerance}")
            }
        }
    }
}

impl Error for Vbap2dError {}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap2dLayout {
    speakers: Vec<Speaker2d>,
    pairs: Vec<SpeakerPair2d>,
}

pub fn normalize_azimuth_deg(azimuth_deg: f64) -> Option<f64> {
    if !azimuth_deg.is_finite() {
        return None;
    }
    let wrapped = azimuth_deg.rem_euclid(FULL_CIRCLE_DEG);
    if wrapped >= FULL_CIRCLE_DEG {
        Some(0.0)
    } else {
        Some(wrapped)
    }
}

fn forward_span_deg(from_deg: f64, to_deg: f64) -> f64 {
    let diff = (to_deg - from_deg).rem_euclid(FULL_CIRCLE_DEG);
    if diff == 0.0 { 0.0 } else { diff }
}

fn unit_vector(azimuth_deg: f64) -> (f64, f64) {
    let rad = azimuth_deg.to_radians();
    (rad.cos(), rad.sin())
}

impl Vbap2dLayout {
    pub fn build(speakers: &[Speaker2d]) -> Result<Self, Vbap2dError> {
        if speakers.len() < MIN_SPEAKER_COUNT {
            return Err(Vbap2dError::TooFewSpeakers {
                count: speakers.len(),
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut normalized = Vec::with_capacity(speakers.len());

        for speaker in speakers {
            if !seen_ids.insert(speaker.id) {
                return Err(Vbap2dError::DuplicateSpeakerId {
                    speaker_id: speaker.id,
                });
            }
            let azimuth_deg = normalize_azimuth_deg(speaker.azimuth_deg).ok_or(
                Vbap2dError::NonFiniteAzimuth {
                    speaker_id: speaker.id,
                    azimuth_deg: speaker.azimuth_deg,
                },
            )?;
            normalized.push(Speaker2d {
                id: speaker.id,
                azimuth_deg,
            });
        }

        normalized.sort_by(|a, b| {
            a.azimuth_deg
                .total_cmp(&b.azimuth_deg)
                .then(a.id.cmp(&b.id))
        });

        let mut pairs = Vec::with_capacity(normalized.len());
        let len = normalized.len();
        for idx in 0..len {
            let first = normalized[idx];
            let second = normalized[(idx + 1) % len];
            let span_deg = forward_span_deg(first.azimuth_deg, second.azimuth_deg);

            if span_deg <= MIN_AZIMUTH_GAP_DEG {
                return Err(Vbap2dError::DuplicateAzimuth {
                    first_id: first.id,
                    second_id: second.id,
                    azimuth_deg: first.azimuth_deg,
                });
            }
            if span_deg >= MAX_SPAN_DEG {
                return Err(Vbap2dError::AngularSpanTooWide {
                    first_id: first.id,
                    second_id: second.id,
                    span_deg,
                });
            }

            pairs.push(SpeakerPair2d {
                first,
                second,
                span_deg,
            });
        }

        Ok(Self {
            speakers: normalized,
            pairs,
        })
    }

    pub fn speakers(&self) -> &[Speaker2d] {
        &self.speakers
    }

    pub fn pairs(&self) -> &[SpeakerPair2d] {
        &self.pairs
    }

    pub fn max_span_deg(&self) -> f64 {
        self.pairs
            .iter()
            .fold(0.0_f64, |acc, pair| acc.max(pair.span_deg))
    }

    pub fn select_pair(&self, source_azimuth_deg: f64) -> Result<&SpeakerPair2d, Vbap2dError> {
        let source = normalize_azimuth_deg(source_azimuth_deg).ok_or(
            Vbap2dError::NonFiniteSourceAzimuth {
                azimuth_deg: source_azimuth_deg,
            },
        )?;

        for pair in &self.pairs {
            let offset = forward_span_deg(pair.first.azimuth_deg, source);
            if offset <= pair.span_deg + MIN_AZIMUTH_GAP_DEG {
                return Ok(pair);
            }
        }

        Err(Vbap2dError::PairNotFound {
            source_azimuth_deg: source,
        })
    }

    pub fn solve_gains(&self, source_azimuth_deg: f64) -> Result<Vbap2dGainResult, Vbap2dError> {
        let pair = self.select_pair(source_azimuth_deg)?;
        solve_pair_gains(pair, source_azimuth_deg)
    }

    pub fn speaker_gain_map(
        &self,
        source_azimuth_deg: f64,
    ) -> Result<BTreeMap<u32, f64>, Vbap2dError> {
        let result = self.solve_gains(source_azimuth_deg)?;
        let mut gains = BTreeMap::new();
        for speaker in &self.speakers {
            gains.insert(speaker.id, 0.0);
        }
        gains.insert(result.pair.first.id, result.gain_a);
        gains.insert(result.pair.second.id, result.gain_b);
        Ok(gains)
    }
}

pub fn solve_pair_gains(
    pair: &SpeakerPair2d,
    source_azimuth_deg: f64,
) -> Result<Vbap2dGainResult, Vbap2dError> {
    let source =
        normalize_azimuth_deg(source_azimuth_deg).ok_or(Vbap2dError::NonFiniteSourceAzimuth {
            azimuth_deg: source_azimuth_deg,
        })?;

    let first_azimuth =
        normalize_azimuth_deg(pair.first.azimuth_deg).ok_or(Vbap2dError::NonFiniteAzimuth {
            speaker_id: pair.first.id,
            azimuth_deg: pair.first.azimuth_deg,
        })?;
    let second_azimuth =
        normalize_azimuth_deg(pair.second.azimuth_deg).ok_or(Vbap2dError::NonFiniteAzimuth {
            speaker_id: pair.second.id,
            azimuth_deg: pair.second.azimuth_deg,
        })?;

    let span_deg = forward_span_deg(first_azimuth, second_azimuth);
    if span_deg <= MIN_AZIMUTH_GAP_DEG {
        return Err(Vbap2dError::DuplicateAzimuth {
            first_id: pair.first.id,
            second_id: pair.second.id,
            azimuth_deg: first_azimuth,
        });
    }
    if span_deg >= MAX_SPAN_DEG {
        return Err(Vbap2dError::AngularSpanTooWide {
            first_id: pair.first.id,
            second_id: pair.second.id,
            span_deg,
        });
    }

    let (l1x, l1y) = unit_vector(first_azimuth);
    let (l2x, l2y) = unit_vector(second_azimuth);
    let (px, py) = unit_vector(source);

    let determinant = l1x * l2y - l1y * l2x;
    if !determinant.is_finite() || determinant.abs() <= DETERMINANT_EPS {
        return Err(Vbap2dError::SingularSpeakerPair {
            first_id: pair.first.id,
            second_id: pair.second.id,
            determinant,
        });
    }

    let inv_det = 1.0 / determinant;
    let raw_a = (l2y * px - l2x * py) * inv_det;
    let raw_b = (-l1y * px + l1x * py) * inv_det;

    if raw_a < -NEGATIVE_GAIN_EPS || raw_b < -NEGATIVE_GAIN_EPS {
        return Err(Vbap2dError::NegativeGain {
            first_id: pair.first.id,
            second_id: pair.second.id,
            raw_gain_a: raw_a,
            raw_gain_b: raw_b,
        });
    }

    let clamped_a = if raw_a < 0.0 { 0.0 } else { raw_a };
    let clamped_b = if raw_b < 0.0 { 0.0 } else { raw_b };

    let raw_norm = (clamped_a * clamped_a + clamped_b * clamped_b).sqrt();
    if !raw_norm.is_finite() || raw_norm <= NORM_EPS {
        return Err(Vbap2dError::ZeroGainNorm {
            first_id: pair.first.id,
            second_id: pair.second.id,
        });
    }

    let gain_a = clamped_a / raw_norm;
    let gain_b = clamped_b / raw_norm;
    let l2_norm = (gain_a * gain_a + gain_b * gain_b).sqrt();

    let canonical_pair = SpeakerPair2d {
        first: Speaker2d {
            id: pair.first.id,
            azimuth_deg: first_azimuth,
        },
        second: Speaker2d {
            id: pair.second.id,
            azimuth_deg: second_azimuth,
        },
        span_deg,
    };

    Ok(Vbap2dGainResult {
        source_azimuth_deg: source,
        pair: canonical_pair,
        raw_gain_a: clamped_a,
        raw_gain_b: clamped_b,
        gain_a,
        gain_b,
        determinant,
        l2_norm,
    })
}

pub fn verify_equal_power_norm(
    result: &Vbap2dGainResult,
    tolerance: f64,
) -> Result<(), Vbap2dError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(Vbap2dError::InvalidTolerance { tolerance });
    }
    let actual = (result.gain_a * result.gain_a + result.gain_b * result.gain_b).sqrt();
    if !actual.is_finite() || (actual - TARGET_L2_NORM).abs() > tolerance {
        return Err(Vbap2dError::InvalidPowerNorm {
            target: TARGET_L2_NORM,
            actual,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
