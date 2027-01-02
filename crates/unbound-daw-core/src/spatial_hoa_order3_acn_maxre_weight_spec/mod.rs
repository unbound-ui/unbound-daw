use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const HOA_ORDER_3: u8 = 3;
const HOA_ORDER_3_CHANNELS: usize = 16;
const MAX_RE_NUMERATOR_DEG: f64 = 137.9;
const MAX_RE_OFFSET: f64 = 1.51;
const ENERGY_TOLERANCE_DEFAULT: f64 = 1e-9;
const WEIGHT_BOUNDS_EPS: f64 = 1e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoaOrder3Error {
    AcnIndexOutOfRange {
        acn: u8,
    },
    OrderOutOfRange {
        order: u8,
    },
    DegreeOutOfRange {
        order: u8,
        degree: i8,
    },
    NonFiniteValue {
        label: &'static str,
    },
    InvalidWeightLength {
        actual: usize,
        expected: usize,
    },
    NegativeWeight {
        acn: u8,
    },
    NonPositiveEnergy,
    OrderMismatch {
        acn: u8,
        expected_order: u8,
    },
    NonMonotonicOrderWeights {
        higher_order: u8,
        lower_order: u8,
    },
    EnergyConservationFailed {
        expected_energy_milli: u64,
        actual_energy_milli: u64,
    },
}

impl HoaOrder3Error {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::AcnIndexOutOfRange { .. } => {
                "三阶高阶环绕声通道索引超出有效范围（仅支持 0..=15）"
            }
            Self::OrderOutOfRange { .. } => "高阶环绕声阶数超出三阶范围（仅支持 0..=3）",
            Self::DegreeOutOfRange { .. } => "球谐函数阶次超出当前阶数允许区间 [-n, n]",
            Self::NonFiniteValue { .. } => "增益权重或计算参数包含非法非有限数值（NaN 或无穷大）",
            Self::InvalidWeightLength { .. } => "通道权重数组长度不等于三阶标准 16 通道",
            Self::NegativeWeight { .. } => "通道解码阶数增益权重不得为负数",
            Self::NonPositiveEnergy => "阶数权重总能量必须大于零",
            Self::OrderMismatch { .. } => "通道索引对应的阶数与期望值不一致",
            Self::NonMonotonicOrderWeights { .. } => "解码阶数权重未满足随阶数非递增约束",
            Self::EnergyConservationFailed { .. } => "归一化后通道权重总能量未满足守恒校验",
        }
    }
}

impl fmt::Display for HoaOrder3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for HoaOrder3Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HoaNormalizationKind {
    Sn3d,
    N3d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HoaWeightProfile {
    Basic,
    MaxRe,
    InPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AcnChannelCoord {
    pub acn: u8,
    pub order: u8,
    pub degree: i8,
    pub is_meridional: bool,
    pub is_horizontal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaxReWeightSpec {
    pub normalization: HoaNormalizationKind,
    pub profile: HoaWeightProfile,
    pub energy_preserved: bool,
    pub max_re_angle_deg: f64,
    pub order_weights: [f64; 4],
    pub channel_weights: [f64; 16],
    pub raw_energy: f64,
    pub normalized_energy: f64,
    pub energy_scale_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelWeightAuditReport {
    pub acn_map: BTreeMap<u8, AcnChannelCoord>,
    pub order_counts: BTreeMap<u8, usize>,
    pub non_monotonic_orders: BTreeSet<u8>,
    pub out_of_bounds_channels: BTreeSet<u8>,
    pub max_order_weight: f64,
    pub min_order_weight: f64,
    pub energy_error: f64,
    pub valid: bool,
}

pub struct HoaOrder3Validator;

impl HoaOrder3Validator {
    pub fn max_order() -> u8 {
        HOA_ORDER_3
    }

    pub fn channel_count() -> usize {
        HOA_ORDER_3_CHANNELS
    }

    pub fn max_re_angle_deg() -> f64 {
        MAX_RE_NUMERATOR_DEG / (f64::from(HOA_ORDER_3) + MAX_RE_OFFSET)
    }

    pub fn acn_to_order_degree(acn: u8) -> Result<AcnChannelCoord, HoaOrder3Error> {
        if usize::from(acn) >= HOA_ORDER_3_CHANNELS {
            return Err(HoaOrder3Error::AcnIndexOutOfRange { acn });
        }
        let order = if acn == 0 {
            0
        } else if acn <= 3 {
            1
        } else if acn <= 8 {
            2
        } else {
            3
        };
        let center = i16::from(order) * i16::from(order) + i16::from(order);
        let degree_i16 = i16::from(acn) - center;
        let degree = i8::try_from(degree_i16)
            .map_err(|_| HoaOrder3Error::DegreeOutOfRange { order, degree: 0 })?;
        let is_meridional = degree == 0;
        let is_horizontal = degree.unsigned_abs() == order;
        Ok(AcnChannelCoord {
            acn,
            order,
            degree,
            is_meridional,
            is_horizontal,
        })
    }

    pub fn order_degree_to_acn(order: u8, degree: i8) -> Result<u8, HoaOrder3Error> {
        if order > HOA_ORDER_3 {
            return Err(HoaOrder3Error::OrderOutOfRange { order });
        }
        if degree.unsigned_abs() > order {
            return Err(HoaOrder3Error::DegreeOutOfRange { order, degree });
        }
        let n = i16::from(order);
        let m = i16::from(degree);
        let acn_i16 = n * n + n + m;
        u8::try_from(acn_i16).map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })
    }

    pub fn build_acn_table() -> Result<BTreeMap<u8, AcnChannelCoord>, HoaOrder3Error> {
        let mut table = BTreeMap::new();
        for acn in 0..HOA_ORDER_3_CHANNELS {
            let idx = u8::try_from(acn)
                .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
            let coord = Self::acn_to_order_degree(idx)?;
            table.insert(idx, coord);
        }
        Ok(table)
    }

    pub fn verify_roundtrip() -> Result<usize, HoaOrder3Error> {
        let mut verified = 0usize;
        for acn in 0..HOA_ORDER_3_CHANNELS {
            let idx = u8::try_from(acn)
                .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
            let coord = Self::acn_to_order_degree(idx)?;
            let back = Self::order_degree_to_acn(coord.order, coord.degree)?;
            if back != idx {
                return Err(HoaOrder3Error::OrderMismatch {
                    acn: idx,
                    expected_order: coord.order,
                });
            }
            verified += 1;
        }
        Ok(verified)
    }

    pub fn sn3d_to_n3d_scale(order: u8) -> Result<f64, HoaOrder3Error> {
        if order > HOA_ORDER_3 {
            return Err(HoaOrder3Error::OrderOutOfRange { order });
        }
        let value = (2.0 * f64::from(order) + 1.0).sqrt();
        if !value.is_finite() || value <= 0.0 {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "sn3d_to_n3d_scale",
            });
        }
        Ok(value)
    }

    pub fn n3d_to_sn3d_scale(order: u8) -> Result<f64, HoaOrder3Error> {
        let forward = Self::sn3d_to_n3d_scale(order)?;
        let inverse = 1.0 / forward;
        if !inverse.is_finite() || inverse <= 0.0 {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "n3d_to_sn3d_scale",
            });
        }
        Ok(inverse)
    }

    pub fn zonal_poly(order: u8, x: f64) -> Result<f64, HoaOrder3Error> {
        if !x.is_finite() {
            return Err(HoaOrder3Error::NonFiniteValue { label: "x" });
        }
        let result = match order {
            0 => 1.0,
            1 => x,
            2 => 0.5 * (3.0 * x * x - 1.0),
            3 => 0.5 * (5.0 * x * x * x - 3.0 * x),
            _ => return Err(HoaOrder3Error::OrderOutOfRange { order }),
        };
        if !result.is_finite() {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "zonal_poly",
            });
        }
        Ok(result)
    }

    pub fn compute_raw_order_weights(
        profile: HoaWeightProfile,
    ) -> Result<[f64; 4], HoaOrder3Error> {
        match profile {
            HoaWeightProfile::Basic => Ok([1.0, 1.0, 1.0, 1.0]),
            HoaWeightProfile::MaxRe => {
                let angle_rad = Self::max_re_angle_deg().to_radians();
                let x = angle_rad.cos();
                if !x.is_finite() {
                    return Err(HoaOrder3Error::NonFiniteValue {
                        label: "max_re_cos",
                    });
                }
                Ok([
                    Self::zonal_poly(0, x)?,
                    Self::zonal_poly(1, x)?,
                    Self::zonal_poly(2, x)?,
                    Self::zonal_poly(3, x)?,
                ])
            }
            HoaWeightProfile::InPhase => Ok([1.0, 3.0 / 5.0, 1.0 / 5.0, 1.0 / 35.0]),
        }
    }

    pub fn compute_raw_energy(order_weights: [f64; 4]) -> Result<f64, HoaOrder3Error> {
        let mut energy = 0.0;
        for (order_idx, &w) in order_weights.iter().enumerate() {
            if !w.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "order_weight",
                });
            }
            if w < 0.0 {
                let acn = match u8::try_from(order_idx * order_idx) {
                    Ok(v) => v,
                    Err(_) => 0,
                };
                return Err(HoaOrder3Error::NegativeWeight { acn });
            }
            let multiplicity = (2 * order_idx + 1) as f64;
            energy += multiplicity * w * w;
        }
        if !energy.is_finite() || energy <= 0.0 {
            return Err(HoaOrder3Error::NonPositiveEnergy);
        }
        Ok(energy)
    }

    pub fn build_spec(
        normalization: HoaNormalizationKind,
        profile: HoaWeightProfile,
        preserve_energy: bool,
    ) -> Result<MaxReWeightSpec, HoaOrder3Error> {
        let raw_orders = Self::compute_raw_order_weights(profile)?;
        let raw_energy = Self::compute_raw_energy(raw_orders)?;
        let energy_scale_factor = if preserve_energy {
            (HOA_ORDER_3_CHANNELS as f64 / raw_energy).sqrt()
        } else {
            1.0
        };
        if !energy_scale_factor.is_finite() || energy_scale_factor <= 0.0 {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "energy_scale_factor",
            });
        }
        let mut order_weights = [0.0f64; 4];
        for i in 0..4 {
            let scaled = raw_orders[i] * energy_scale_factor;
            if !scaled.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "scaled_order_weight",
                });
            }
            order_weights[i] = scaled;
        }
        let mut channel_weights = [0.0f64; 16];
        let mut normalized_energy = 0.0;
        for acn in 0..HOA_ORDER_3_CHANNELS {
            let idx = u8::try_from(acn)
                .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
            let coord = Self::acn_to_order_degree(idx)?;
            let w = order_weights[usize::from(coord.order)];
            channel_weights[acn] = w;
            normalized_energy += w * w;
        }
        Ok(MaxReWeightSpec {
            normalization,
            profile,
            energy_preserved: preserve_energy,
            max_re_angle_deg: Self::max_re_angle_deg(),
            order_weights,
            channel_weights,
            raw_energy,
            normalized_energy,
            energy_scale_factor,
        })
    }

    pub fn apply_normalization_ratio(
        weights: &[f64],
        from: HoaNormalizationKind,
        to: HoaNormalizationKind,
    ) -> Result<[f64; 16], HoaOrder3Error> {
        if weights.len() != HOA_ORDER_3_CHANNELS {
            return Err(HoaOrder3Error::InvalidWeightLength {
                actual: weights.len(),
                expected: HOA_ORDER_3_CHANNELS,
            });
        }
        let mut out = [0.0f64; 16];
        for (acn, &val) in weights.iter().enumerate() {
            if !val.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "channel_weight",
                });
            }
            let idx = u8::try_from(acn)
                .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
            if val < 0.0 {
                return Err(HoaOrder3Error::NegativeWeight { acn: idx });
            }
            let coord = Self::acn_to_order_degree(idx)?;
            let factor = match (from, to) {
                (HoaNormalizationKind::Sn3d, HoaNormalizationKind::Sn3d)
                | (HoaNormalizationKind::N3d, HoaNormalizationKind::N3d) => 1.0,
                (HoaNormalizationKind::Sn3d, HoaNormalizationKind::N3d) => {
                    Self::sn3d_to_n3d_scale(coord.order)?
                }
                (HoaNormalizationKind::N3d, HoaNormalizationKind::Sn3d) => {
                    Self::n3d_to_sn3d_scale(coord.order)?
                }
            };
            let converted = val * factor;
            if !converted.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "converted_weight",
                });
            }
            out[acn] = converted;
        }
        Ok(out)
    }

    pub fn verify_energy_conservation(
        weights: &[f64],
        expected_energy: f64,
        tolerance: f64,
    ) -> Result<f64, HoaOrder3Error> {
        if weights.len() != HOA_ORDER_3_CHANNELS {
            return Err(HoaOrder3Error::InvalidWeightLength {
                actual: weights.len(),
                expected: HOA_ORDER_3_CHANNELS,
            });
        }
        if !expected_energy.is_finite() || expected_energy <= 0.0 {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "expected_energy",
            });
        }
        let tol = if tolerance.is_finite() && tolerance >= 0.0 {
            tolerance
        } else {
            ENERGY_TOLERANCE_DEFAULT
        };
        let mut actual_energy = 0.0;
        for (acn, &val) in weights.iter().enumerate() {
            if !val.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "channel_weight",
                });
            }
            if val < 0.0 {
                let idx = u8::try_from(acn)
                    .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
                return Err(HoaOrder3Error::NegativeWeight { acn: idx });
            }
            actual_energy += val * val;
        }
        let err = (actual_energy - expected_energy).abs();
        if err > tol {
            let expected_energy_milli = (expected_energy * 1000.0).round().max(0.0) as u64;
            let actual_energy_milli = (actual_energy * 1000.0).round().max(0.0) as u64;
            return Err(HoaOrder3Error::EnergyConservationFailed {
                expected_energy_milli,
                actual_energy_milli,
            });
        }
        Ok(err)
    }

    pub fn audit_channel_weights(
        weights: &[f64],
        expected_energy: f64,
    ) -> Result<ChannelWeightAuditReport, HoaOrder3Error> {
        if weights.len() != HOA_ORDER_3_CHANNELS {
            return Err(HoaOrder3Error::InvalidWeightLength {
                actual: weights.len(),
                expected: HOA_ORDER_3_CHANNELS,
            });
        }
        if !expected_energy.is_finite() || expected_energy <= 0.0 {
            return Err(HoaOrder3Error::NonFiniteValue {
                label: "expected_energy",
            });
        }
        let acn_map = Self::build_acn_table()?;
        let mut order_counts = BTreeMap::new();
        let mut order_sums = [0.0f64; 4];
        let mut order_seen = [0usize; 4];
        let mut out_of_bounds_channels = BTreeSet::new();
        let mut actual_energy = 0.0;

        for (acn, &val) in weights.iter().enumerate() {
            if !val.is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "channel_weight",
                });
            }
            let idx = u8::try_from(acn)
                .map_err(|_| HoaOrder3Error::AcnIndexOutOfRange { acn: u8::MAX })?;
            let coord = Self::acn_to_order_degree(idx)?;
            *order_counts.entry(coord.order).or_insert(0usize) += 1;
            if val < -WEIGHT_BOUNDS_EPS || val > (HOA_ORDER_3_CHANNELS as f64).sqrt() + 1.0 {
                out_of_bounds_channels.insert(idx);
            }
            let o = usize::from(coord.order);
            order_sums[o] += val;
            order_seen[o] += 1;
            actual_energy += val * val;
        }

        let mut order_means = [0.0f64; 4];
        let mut max_order_weight = f64::NEG_INFINITY;
        let mut min_order_weight = f64::INFINITY;
        for i in 0..4 {
            let mean = if order_seen[i] > 0 {
                order_sums[i] / order_seen[i] as f64
            } else {
                0.0
            };
            order_means[i] = mean;
            if mean > max_order_weight {
                max_order_weight = mean;
            }
            if mean < min_order_weight {
                min_order_weight = mean;
            }
        }

        let mut non_monotonic_orders = BTreeSet::new();
        for i in 1..4 {
            if order_means[i] > order_means[i - 1] + WEIGHT_BOUNDS_EPS {
                non_monotonic_orders.insert(i as u8);
            }
        }

        let energy_error = (actual_energy - expected_energy).abs();
        let valid = out_of_bounds_channels.is_empty()
            && non_monotonic_orders.is_empty()
            && energy_error <= ENERGY_TOLERANCE_DEFAULT;

        Ok(ChannelWeightAuditReport {
            acn_map,
            order_counts,
            non_monotonic_orders,
            out_of_bounds_channels,
            max_order_weight,
            min_order_weight,
            energy_error,
            valid,
        })
    }

    pub fn validate_monotonic_order_weights(order_weights: [f64; 4]) -> Result<(), HoaOrder3Error> {
        for i in 1..4 {
            if !order_weights[i].is_finite() || !order_weights[i - 1].is_finite() {
                return Err(HoaOrder3Error::NonFiniteValue {
                    label: "order_weight",
                });
            }
            if order_weights[i] > order_weights[i - 1] + WEIGHT_BOUNDS_EPS {
                return Err(HoaOrder3Error::NonMonotonicOrderWeights {
                    higher_order: i as u8,
                    lower_order: (i - 1) as u8,
                });
            }
        }
        Ok(())
    }

    pub fn fnv1a_64_spec(spec: &MaxReWeightSpec) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        let norm_byte = match spec.normalization {
            HoaNormalizationKind::Sn3d => 0u8,
            HoaNormalizationKind::N3d => 1u8,
        };
        let profile_byte = match spec.profile {
            HoaWeightProfile::Basic => 0u8,
            HoaWeightProfile::MaxRe => 1u8,
            HoaWeightProfile::InPhase => 2u8,
        };
        let preserved_byte = u8::from(spec.energy_preserved);
        for b in [norm_byte, profile_byte, preserved_byte] {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for &w in &spec.channel_weights {
            let bits = if w == 0.0 {
                0.0f64.to_bits()
            } else {
                w.to_bits()
            };
            for b in bits.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(FNV1A_PRIME);
            }
        }
        hash
    }
}

#[cfg(test)]
mod tests;
