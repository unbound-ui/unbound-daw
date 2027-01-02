use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SOUND_SPEED_MPS: f64 = 343.0;
const MIN_HEAD_RADIUS_M: f64 = 0.05;
const MAX_HEAD_RADIUS_M: f64 = 0.14;
const MIN_SOUND_SPEED_MPS: f64 = 300.0;
const MAX_SOUND_SPEED_MPS: f64 = 380.0;
const MIN_FREQUENCY_HZ: f64 = 20.0;
const MAX_FREQUENCY_HZ: f64 = 24000.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const MAX_SHADOW_ALPHA: f64 = 0.92;
const MIN_LAGRANGE_ORDER: u8 = 1;
const MAX_LAGRANGE_ORDER: u8 = 8;
const MAX_ILD_LIMIT_DB: f64 = 32.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const LEADING_EAR_EPS_SECONDS: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EarSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeadProfilePreset {
    Compact,
    StandardAdult,
    LargeAdult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeadShadowModelKind {
    BrownDudaOnePole,
    RayleighSphereApprox,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItdIldError {
    InvalidHeadRadiusMeters {
        value: f64,
    },
    InvalidSoundSpeedMps {
        value: f64,
    },
    InvalidAzimuthDeg {
        value: f64,
    },
    InvalidElevationDeg {
        value: f64,
    },
    InvalidFrequencyHz {
        value: f64,
    },
    InvalidSampleRateHz {
        value: u32,
    },
    InvalidLagrangeOrder {
        order: u8,
    },
    InvalidShadowAlpha {
        value: f64,
    },
    EmptyCueTable,
    MonotonicityViolation {
        azimuth_a_deg: f64,
        azimuth_b_deg: f64,
    },
    SymmetryViolation {
        azimuth_deg: f64,
        max_error_us: f64,
    },
    IldBoundViolation {
        frequency_hz: f64,
        ild_db: f64,
        max_allowed_db: f64,
    },
    FractionalDelayOverflow {
        samples: f64,
        max_samples: f64,
    },
    NonFiniteMetric {
        field: &'static str,
    },
}

impl ItdIldError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidHeadRadiusMeters { .. } => {
                "球头半径必须为有限正数且位于 0.05 米至 0.14 米之间"
            }
            Self::InvalidSoundSpeedMps { .. } => {
                "声速必须为有限正数且位于 300.0 至 380.0 米每秒之间"
            }
            Self::InvalidAzimuthDeg { .. } => {
                "水平方位角必须为有限数值且位于 -180.0 至 180.0 度之间"
            }
            Self::InvalidElevationDeg { .. } => "仰角必须为有限数值且位于 -90.0 至 90.0 度之间",
            Self::InvalidFrequencyHz { .. } => {
                "测试频率必须为有限正数且位于 20.0 至 24000.0 赫兹之间"
            }
            Self::InvalidSampleRateHz { .. } => "采样率必须位于 8000 至 384000 赫兹之间",
            Self::InvalidLagrangeOrder { .. } => "分数延迟插值阶数必须为 1 至 8 之间的整数",
            Self::InvalidShadowAlpha { .. } => "头影衰减系数必须为有限数值且位于 0.0 至 0.92 之间",
            Self::EmptyCueTable => "双耳校验表不能为空",
            Self::MonotonicityViolation { .. } => "第一象限方位角与双耳时间差未满足单调不减约束",
            Self::SymmetryViolation { .. } => "对称方位角的双耳时间差或强度差超出容差",
            Self::IldBoundViolation { .. } => "双耳强度差绝对值超出高频头影物理上限",
            Self::FractionalDelayOverflow { .. } => "双耳分数延迟样点数超出缓冲上限",
            Self::NonFiniteMetric { .. } => "双耳声学计算结果包含非有限数值",
        }
    }
}

impl fmt::Display for ItdIldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for ItdIldError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthHeadSpec {
    pub head_radius_m: f64,
    pub sound_speed_mps: f64,
    pub sample_rate_hz: u32,
    pub shadow_model: HeadShadowModelKind,
    pub shadow_alpha: f64,
    pub lagrange_order: u8,
    pub max_delay_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralCueSample {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub frequency_hz: f64,
    pub itd_seconds: f64,
    pub itd_microseconds: f64,
    pub delay_samples: f64,
    pub leading_ear: Option<EarSide>,
    pub ild_db: f64,
    pub left_gain_linear: f64,
    pub right_gain_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WoodworthValidationReport {
    pub sample_count: usize,
    pub peak_itd_us: f64,
    pub peak_abs_ild_db: f64,
    pub max_delay_samples_used: f64,
    pub front_back_symmetry_max_err_us: f64,
    pub left_right_symmetry_max_err_us: f64,
    pub first_quadrant_monotonic: bool,
    pub high_freq_exceeds_low_freq_ild: bool,
    pub passed: bool,
    pub cue_digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WoodworthSweepProfile {
    pub preset: HeadProfilePreset,
    pub entries: BTreeMap<i32, BinauralCueSample>,
    pub checked_frequencies_hz: BTreeSet<u32>,
}

pub fn sanitize_f64(value: f64, field: &'static str) -> Result<f64, ItdIldError> {
    if !value.is_finite() {
        return Err(ItdIldError::NonFiniteMetric { field });
    }
    if value.abs() < DENORMAL_THRESHOLD || value == 0.0 {
        return Ok(0.0);
    }
    Ok(value)
}

fn fnv1a_64_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn canonical_zero(value: f64) -> f64 {
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

impl WoodworthHeadSpec {
    pub fn from_preset(
        preset: HeadProfilePreset,
        sample_rate_hz: u32,
    ) -> Result<Self, ItdIldError> {
        let (head_radius_m, shadow_alpha) = match preset {
            HeadProfilePreset::Compact => (0.075, 0.78),
            HeadProfilePreset::StandardAdult => (0.0875, 0.85),
            HeadProfilePreset::LargeAdult => (0.098, 0.88),
        };
        let spec = Self {
            head_radius_m,
            sound_speed_mps: DEFAULT_SOUND_SPEED_MPS,
            sample_rate_hz,
            shadow_model: HeadShadowModelKind::BrownDudaOnePole,
            shadow_alpha,
            lagrange_order: 4,
            max_delay_samples: 512,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), ItdIldError> {
        if !self.head_radius_m.is_finite()
            || self.head_radius_m < MIN_HEAD_RADIUS_M
            || self.head_radius_m > MAX_HEAD_RADIUS_M
        {
            return Err(ItdIldError::InvalidHeadRadiusMeters {
                value: self.head_radius_m,
            });
        }
        if !self.sound_speed_mps.is_finite()
            || self.sound_speed_mps < MIN_SOUND_SPEED_MPS
            || self.sound_speed_mps > MAX_SOUND_SPEED_MPS
        {
            return Err(ItdIldError::InvalidSoundSpeedMps {
                value: self.sound_speed_mps,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ItdIldError::InvalidSampleRateHz {
                value: self.sample_rate_hz,
            });
        }
        if !self.shadow_alpha.is_finite()
            || self.shadow_alpha < 0.0
            || self.shadow_alpha > MAX_SHADOW_ALPHA
        {
            return Err(ItdIldError::InvalidShadowAlpha {
                value: self.shadow_alpha,
            });
        }
        if self.lagrange_order < MIN_LAGRANGE_ORDER || self.lagrange_order > MAX_LAGRANGE_ORDER {
            return Err(ItdIldError::InvalidLagrangeOrder {
                order: self.lagrange_order,
            });
        }
        if self.max_delay_samples == 0 {
            return Err(ItdIldError::FractionalDelayOverflow {
                samples: 0.0,
                max_samples: 0.0,
            });
        }
        Ok(())
    }

    pub fn max_theoretical_itd_seconds(&self) -> Result<f64, ItdIldError> {
        self.validate()?;
        let max_itd =
            (self.head_radius_m / self.sound_speed_mps) * (core::f64::consts::FRAC_PI_2 + 1.0);
        sanitize_f64(max_itd, "max_theoretical_itd_seconds")
    }

    pub fn max_theoretical_itd_us(&self) -> Result<f64, ItdIldError> {
        let sec = self.max_theoretical_itd_seconds()?;
        sanitize_f64(sec * 1.0e6, "max_theoretical_itd_us")
    }

    pub fn lateral_angle_rad(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<f64, ItdIldError> {
        if !azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&azimuth_deg) {
            return Err(ItdIldError::InvalidAzimuthDeg { value: azimuth_deg });
        }
        if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(ItdIldError::InvalidElevationDeg {
                value: elevation_deg,
            });
        }
        let az_rad = azimuth_deg.to_radians();
        let el_rad = elevation_deg.to_radians();
        let sin_lat = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
        sanitize_f64(sin_lat.asin(), "lateral_angle_rad")
    }

    pub fn evaluate_cue(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
        frequency_hz: f64,
    ) -> Result<BinauralCueSample, ItdIldError> {
        self.validate()?;
        if !frequency_hz.is_finite()
            || frequency_hz < MIN_FREQUENCY_HZ
            || frequency_hz > MAX_FREQUENCY_HZ
        {
            return Err(ItdIldError::InvalidFrequencyHz {
                value: frequency_hz,
            });
        }
        let lat_rad = self.lateral_angle_rad(azimuth_deg, elevation_deg)?;
        let sin_lat = lat_rad.sin();
        let raw_itd_s = (self.head_radius_m / self.sound_speed_mps) * (lat_rad + sin_lat);
        let itd_seconds = sanitize_f64(raw_itd_s, "itd_seconds")?;
        let itd_microseconds = sanitize_f64(itd_seconds * 1.0e6, "itd_microseconds")?;
        let delay_samples = sanitize_f64(
            itd_seconds * f64::from(self.sample_rate_hz),
            "delay_samples",
        )?;
        let max_samples = self.max_delay_samples as f64;
        if delay_samples.abs() > max_samples {
            return Err(ItdIldError::FractionalDelayOverflow {
                samples: delay_samples.abs(),
                max_samples,
            });
        }

        let leading_ear = if itd_seconds > LEADING_EAR_EPS_SECONDS {
            Some(EarSide::Right)
        } else if itd_seconds < -LEADING_EAR_EPS_SECONDS {
            Some(EarSide::Left)
        } else {
            None
        };

        let cutoff_hz = self.sound_speed_mps / (core::f64::consts::TAU * self.head_radius_m);
        let w = frequency_hz / cutoff_hz;
        let w_sq = w * w;
        let (left_gain_linear, right_gain_linear, ild_db) = match self.shadow_model {
            HeadShadowModelKind::BrownDudaOnePole => {
                let alpha_right = 1.0 + self.shadow_alpha * sin_lat;
                let alpha_left = 1.0 - self.shadow_alpha * sin_lat;
                let gain_right = ((1.0 + alpha_right * alpha_right * w_sq) / (1.0 + w_sq)).sqrt();
                let gain_left = ((1.0 + alpha_left * alpha_left * w_sq) / (1.0 + w_sq)).sqrt();
                let ratio = gain_right / gain_left;
                let db = 20.0 * ratio.log10();
                (gain_left, gain_right, db)
            }
            HeadShadowModelKind::RayleighSphereApprox => {
                let ka_sq = w_sq;
                let sat = ka_sq / (1.0 + ka_sq);
                let db = 20.0 * self.shadow_alpha * sin_lat * sat;
                let gain_right = 10.0_f64.powf(db / 40.0);
                let gain_left = 10.0_f64.powf(-db / 40.0);
                (gain_left, gain_right, db)
            }
        };

        let ild_db = sanitize_f64(ild_db, "ild_db")?;
        let left_gain_linear = sanitize_f64(left_gain_linear, "left_gain_linear")?;
        let right_gain_linear = sanitize_f64(right_gain_linear, "right_gain_linear")?;
        if ild_db.abs() > MAX_ILD_LIMIT_DB {
            return Err(ItdIldError::IldBoundViolation {
                frequency_hz,
                ild_db,
                max_allowed_db: MAX_ILD_LIMIT_DB,
            });
        }

        Ok(BinauralCueSample {
            azimuth_deg: canonical_zero(azimuth_deg),
            elevation_deg: canonical_zero(elevation_deg),
            frequency_hz: canonical_zero(frequency_hz),
            itd_seconds,
            itd_microseconds,
            delay_samples,
            leading_ear,
            ild_db,
            left_gain_linear,
            right_gain_linear,
        })
    }

    pub fn build_sweep_profile(
        &self,
        preset: HeadProfilePreset,
        azimuth_steps_deg: &[i32],
        elevation_deg: f64,
        frequency_hz: f64,
    ) -> Result<WoodworthSweepProfile, ItdIldError> {
        if azimuth_steps_deg.is_empty() {
            return Err(ItdIldError::EmptyCueTable);
        }
        let mut entries = BTreeMap::new();
        let mut checked_frequencies_hz = BTreeSet::new();
        for az in azimuth_steps_deg {
            let sample = self.evaluate_cue(f64::from(*az), elevation_deg, frequency_hz)?;
            entries.insert(*az, sample);
        }
        checked_frequencies_hz.insert(frequency_hz.round() as u32);
        Ok(WoodworthSweepProfile {
            preset,
            entries,
            checked_frequencies_hz,
        })
    }

    pub fn validate_azimuth_suite(
        &self,
        low_freq_hz: f64,
        high_freq_hz: f64,
        tolerance_us: f64,
    ) -> Result<WoodworthValidationReport, ItdIldError> {
        self.validate()?;
        let tol = sanitize_f64(tolerance_us, "tolerance_us")?;
        if tol < 0.0 {
            return Err(ItdIldError::NonFiniteMetric {
                field: "tolerance_us",
            });
        }

        let mut samples = Vec::new();
        let mut prev_itd_us = -1.0_f64;
        let first_quadrant_monotonic = true;

        for az_i in (0..=90).step_by(15) {
            let az = f64::from(az_i);
            let sample = self.evaluate_cue(az, 0.0, high_freq_hz)?;
            if prev_itd_us >= 0.0 && sample.itd_microseconds + tol < prev_itd_us {
                return Err(ItdIldError::MonotonicityViolation {
                    azimuth_a_deg: f64::from(az_i - 15),
                    azimuth_b_deg: az,
                });
            }
            prev_itd_us = sample.itd_microseconds;
            samples.push(sample);
        }

        let mut left_right_symmetry_max_err_us = 0.0_f64;
        let mut front_back_symmetry_max_err_us = 0.0_f64;

        for az_i in [15, 30, 45, 60, 75, 90] {
            let az = f64::from(az_i);
            let pos = self.evaluate_cue(az, 0.0, high_freq_hz)?;
            let neg = self.evaluate_cue(-az, 0.0, high_freq_hz)?;
            let lr_err = (pos.itd_microseconds + neg.itd_microseconds).abs();
            if lr_err > left_right_symmetry_max_err_us {
                left_right_symmetry_max_err_us = lr_err;
            }
            if lr_err > tol {
                return Err(ItdIldError::SymmetryViolation {
                    azimuth_deg: az,
                    max_error_us: lr_err,
                });
            }

            let back_az = 180.0 - az;
            let back = self.evaluate_cue(back_az, 0.0, high_freq_hz)?;
            let fb_err = (pos.itd_microseconds - back.itd_microseconds).abs();
            if fb_err > front_back_symmetry_max_err_us {
                front_back_symmetry_max_err_us = fb_err;
            }
            if fb_err > tol {
                return Err(ItdIldError::SymmetryViolation {
                    azimuth_deg: back_az,
                    max_error_us: fb_err,
                });
            }
            samples.push(neg);
            samples.push(back);
        }

        let low_side = self.evaluate_cue(90.0, 0.0, low_freq_hz)?;
        let high_side = self.evaluate_cue(90.0, 0.0, high_freq_hz)?;
        let high_freq_exceeds_low_freq_ild = high_side.ild_db.abs() > low_side.ild_db.abs();

        let mut peak_itd_us = 0.0_f64;
        let mut peak_abs_ild_db = 0.0_f64;
        let mut max_delay_samples_used = 0.0_f64;
        let mut digest = FNV1A_OFFSET_BASIS;

        for s in &samples {
            if s.itd_microseconds.abs() > peak_itd_us {
                peak_itd_us = s.itd_microseconds.abs();
            }
            if s.ild_db.abs() > peak_abs_ild_db {
                peak_abs_ild_db = s.ild_db.abs();
            }
            if s.delay_samples.abs() > max_delay_samples_used {
                max_delay_samples_used = s.delay_samples.abs();
            }
            digest = fnv1a_64_mix_bytes(digest, &s.azimuth_deg.to_bits().to_le_bytes());
            digest = fnv1a_64_mix_bytes(digest, &s.itd_microseconds.to_bits().to_le_bytes());
            digest = fnv1a_64_mix_bytes(digest, &s.ild_db.to_bits().to_le_bytes());
        }

        let passed = first_quadrant_monotonic
            && high_freq_exceeds_low_freq_ild
            && left_right_symmetry_max_err_us <= tol
            && front_back_symmetry_max_err_us <= tol;

        Ok(WoodworthValidationReport {
            sample_count: samples.len(),
            peak_itd_us: canonical_zero(peak_itd_us),
            peak_abs_ild_db: canonical_zero(peak_abs_ild_db),
            max_delay_samples_used: canonical_zero(max_delay_samples_used),
            front_back_symmetry_max_err_us: canonical_zero(front_back_symmetry_max_err_us),
            left_right_symmetry_max_err_us: canonical_zero(left_right_symmetry_max_err_us),
            first_quadrant_monotonic,
            high_freq_exceeds_low_freq_ild,
            passed,
            cue_digest_fnv1a64: digest,
        })
    }
}

#[cfg(test)]
mod tests;
