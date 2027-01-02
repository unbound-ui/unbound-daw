use std::collections::{BTreeMap, BTreeSet};

const MAX_HOA_ORDER: u8 = 7;
const MAX_FUMA_ORDER: u8 = 3;
const MAX_FUMA_CHANNELS: usize = 16;

const FUMA_TO_ACN_MAP: [usize; MAX_FUMA_CHANNELS] =
    [0, 3, 1, 2, 6, 7, 5, 8, 4, 12, 13, 11, 14, 10, 15, 9];

const FUMA_LABELS_BY_INDEX: [&str; MAX_FUMA_CHANNELS] = [
    "W", "X", "Y", "Z", "R", "S", "T", "U", "V", "K", "L", "M", "N", "O", "P", "Q",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbiChannelOrder {
    Acn,
    FuMa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbiNormalization {
    Sn3d,
    N3d,
    FuMa,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmbiNormError {
    OrderOutOfRange { order: u8, max_order: u8 },
    DegreeOutOfRange { order: u8, degree: i8 },
    ChannelIndexOutOfRange { index: usize, max_channels: usize },
    FuMaOrderUnsupported { order: u8 },
    BufferLengthMismatch { expected: usize, actual: usize },
    NonFiniteSample { channel: usize },
}

impl AmbiNormError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::OrderOutOfRange { order, max_order } => {
                format!("Ambisonics 阶数 {order} 超出支持上限 {max_order}")
            }
            Self::DegreeOutOfRange { order, degree } => {
                format!("阶数 {order} 下的次数 {degree} 超出有效范围")
            }
            Self::ChannelIndexOutOfRange {
                index,
                max_channels,
            } => {
                format!("声道索引 {index} 超出上限 {max_channels}")
            }
            Self::FuMaOrderUnsupported { order } => {
                format!("FuMa 排序或归一化仅支持 0 至 3 阶，当前阶数为 {order}")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                format!("缓冲区声道数不匹配，期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteSample { channel } => {
                format!("声道 {channel} 包含非法浮点采样值")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmbiComponent {
    pub acn: usize,
    pub order: u8,
    pub degree: i8,
    pub fuma_index: Option<usize>,
    pub fuma_label: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmbiFormatSpec {
    pub order: u8,
    pub channel_order: AmbiChannelOrder,
    pub normalization: AmbiNormalization,
}

impl AmbiFormatSpec {
    pub fn new(
        order: u8,
        channel_order: AmbiChannelOrder,
        normalization: AmbiNormalization,
    ) -> Result<Self, AmbiNormError> {
        let spec = Self {
            order,
            channel_order,
            normalization,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), AmbiNormError> {
        if self.order > MAX_HOA_ORDER {
            return Err(AmbiNormError::OrderOutOfRange {
                order: self.order,
                max_order: MAX_HOA_ORDER,
            });
        }
        if (self.channel_order == AmbiChannelOrder::FuMa
            || self.normalization == AmbiNormalization::FuMa)
            && self.order > MAX_FUMA_ORDER
        {
            return Err(AmbiNormError::FuMaOrderUnsupported { order: self.order });
        }
        Ok(())
    }

    pub fn channel_count(&self) -> Result<usize, AmbiNormError> {
        self.validate()?;
        channel_count_for_order(self.order)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConversionEntry {
    pub source_index: usize,
    pub target_index: usize,
    pub order: u8,
    pub degree: i8,
    pub gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversionPlan {
    pub source: AmbiFormatSpec,
    pub target: AmbiFormatSpec,
    pub entries: Vec<ConversionEntry>,
    pub by_target_index: BTreeMap<usize, ConversionEntry>,
}

pub fn max_supported_hoa_order() -> u8 {
    MAX_HOA_ORDER
}

pub fn max_fuma_order() -> u8 {
    MAX_FUMA_ORDER
}

pub fn channel_count_for_order(order: u8) -> Result<usize, AmbiNormError> {
    if order > MAX_HOA_ORDER {
        return Err(AmbiNormError::OrderOutOfRange {
            order,
            max_order: MAX_HOA_ORDER,
        });
    }
    let side = usize::from(order) + 1;
    Ok(side * side)
}

pub fn order_degree_to_acn(order: u8, degree: i8) -> Result<usize, AmbiNormError> {
    if order > MAX_HOA_ORDER {
        return Err(AmbiNormError::OrderOutOfRange {
            order,
            max_order: MAX_HOA_ORDER,
        });
    }
    let limit = i8::try_from(order).map_err(|_| AmbiNormError::OrderOutOfRange {
        order,
        max_order: MAX_HOA_ORDER,
    })?;
    if degree < -limit || degree > limit {
        return Err(AmbiNormError::DegreeOutOfRange { order, degree });
    }
    let base = i32::from(order) * i32::from(order) + i32::from(order);
    let acn = base + i32::from(degree);
    usize::try_from(acn).map_err(|_| AmbiNormError::DegreeOutOfRange { order, degree })
}

pub fn acn_to_order_degree(acn: usize) -> Result<(u8, i8), AmbiNormError> {
    let max_channels = channel_count_for_order(MAX_HOA_ORDER)?;
    if acn >= max_channels {
        return Err(AmbiNormError::ChannelIndexOutOfRange {
            index: acn,
            max_channels,
        });
    }
    let mut order_usize = 0usize;
    while (order_usize + 1) * (order_usize + 1) <= acn {
        order_usize += 1;
    }
    let order = u8::try_from(order_usize).map_err(|_| AmbiNormError::ChannelIndexOutOfRange {
        index: acn,
        max_channels,
    })?;
    let center = order_usize * order_usize + order_usize;
    let diff = acn as isize - center as isize;
    let degree = i8::try_from(diff).map_err(|_| AmbiNormError::ChannelIndexOutOfRange {
        index: acn,
        max_channels,
    })?;
    Ok((order, degree))
}

pub fn acn_to_fuma_index(acn: usize) -> Result<usize, AmbiNormError> {
    if acn >= MAX_FUMA_CHANNELS {
        let (order, _) = acn_to_order_degree(acn)?;
        return Err(AmbiNormError::FuMaOrderUnsupported { order });
    }
    for (fuma_idx, mapped_acn) in FUMA_TO_ACN_MAP.iter().enumerate() {
        if *mapped_acn == acn {
            return Ok(fuma_idx);
        }
    }
    Err(AmbiNormError::ChannelIndexOutOfRange {
        index: acn,
        max_channels: MAX_FUMA_CHANNELS,
    })
}

pub fn fuma_index_to_acn(fuma_index: usize) -> Result<usize, AmbiNormError> {
    FUMA_TO_ACN_MAP
        .get(fuma_index)
        .copied()
        .ok_or(AmbiNormError::ChannelIndexOutOfRange {
            index: fuma_index,
            max_channels: MAX_FUMA_CHANNELS,
        })
}

pub fn fuma_label_for_acn(acn: usize) -> Result<&'static str, AmbiNormError> {
    let fuma_index = acn_to_fuma_index(acn)?;
    FUMA_LABELS_BY_INDEX
        .get(fuma_index)
        .copied()
        .ok_or(AmbiNormError::ChannelIndexOutOfRange {
            index: fuma_index,
            max_channels: MAX_FUMA_CHANNELS,
        })
}

pub fn describe_acn_component(acn: usize) -> Result<AmbiComponent, AmbiNormError> {
    let (order, degree) = acn_to_order_degree(acn)?;
    let (fuma_index, fuma_label) = if order <= MAX_FUMA_ORDER {
        let idx = acn_to_fuma_index(acn)?;
        let label = fuma_label_for_acn(acn)?;
        (Some(idx), Some(label))
    } else {
        (None, None)
    };
    Ok(AmbiComponent {
        acn,
        order,
        degree,
        fuma_index,
        fuma_label,
    })
}

pub fn sn3d_to_n3d_gain(order: u8) -> Result<f64, AmbiNormError> {
    if order > MAX_HOA_ORDER {
        return Err(AmbiNormError::OrderOutOfRange {
            order,
            max_order: MAX_HOA_ORDER,
        });
    }
    Ok((f64::from(order) * 2.0 + 1.0).sqrt())
}

pub fn n3d_to_sn3d_gain(order: u8) -> Result<f64, AmbiNormError> {
    let factor = sn3d_to_n3d_gain(order)?;
    Ok(1.0 / factor)
}

pub fn fuma_to_sn3d_gain(order: u8, degree: i8) -> Result<f64, AmbiNormError> {
    let _ = order_degree_to_acn(order, degree)?;
    if order > MAX_FUMA_ORDER {
        return Err(AmbiNormError::FuMaOrderUnsupported { order });
    }
    let abs_degree = degree.unsigned_abs();
    let gain = match (order, abs_degree) {
        (0, 0) => 2.0_f64.sqrt(),
        (1, 0) | (1, 1) => 1.0,
        (2, 0) => 1.0,
        (2, 1) | (2, 2) => 3.0_f64.sqrt() / 2.0,
        (3, 0) => 1.0,
        (3, 1) => (32.0_f64 / 45.0_f64).sqrt(),
        (3, 2) => 5.0_f64.sqrt() / 3.0,
        (3, 3) => (5.0_f64 / 8.0_f64).sqrt(),
        _ => return Err(AmbiNormError::DegreeOutOfRange { order, degree }),
    };
    Ok(gain)
}

pub fn sn3d_to_fuma_gain(order: u8, degree: i8) -> Result<f64, AmbiNormError> {
    let gain = fuma_to_sn3d_gain(order, degree)?;
    Ok(1.0 / gain)
}

pub fn normalization_gain(
    order: u8,
    degree: i8,
    from: AmbiNormalization,
    to: AmbiNormalization,
) -> Result<f64, AmbiNormError> {
    let _ = order_degree_to_acn(order, degree)?;
    if from == to {
        if from == AmbiNormalization::FuMa && order > MAX_FUMA_ORDER {
            return Err(AmbiNormError::FuMaOrderUnsupported { order });
        }
        return Ok(1.0);
    }
    let to_sn3d = match from {
        AmbiNormalization::Sn3d => 1.0,
        AmbiNormalization::N3d => n3d_to_sn3d_gain(order)?,
        AmbiNormalization::FuMa => fuma_to_sn3d_gain(order, degree)?,
    };
    let from_sn3d = match to {
        AmbiNormalization::Sn3d => 1.0,
        AmbiNormalization::N3d => sn3d_to_n3d_gain(order)?,
        AmbiNormalization::FuMa => sn3d_to_fuma_gain(order, degree)?,
    };
    Ok(to_sn3d * from_sn3d)
}

fn channel_index_for_order_spec(
    acn: usize,
    channel_order: AmbiChannelOrder,
) -> Result<usize, AmbiNormError> {
    match channel_order {
        AmbiChannelOrder::Acn => Ok(acn),
        AmbiChannelOrder::FuMa => acn_to_fuma_index(acn),
    }
}

pub fn build_conversion_plan(
    source: AmbiFormatSpec,
    target: AmbiFormatSpec,
) -> Result<ConversionPlan, AmbiNormError> {
    source.validate()?;
    target.validate()?;
    let common_order = source.order.min(target.order);
    let common_channels = channel_count_for_order(common_order)?;
    let mut entries = Vec::with_capacity(common_channels);
    let mut by_target_index = BTreeMap::new();
    for acn in 0..common_channels {
        let (order, degree) = acn_to_order_degree(acn)?;
        let source_index = channel_index_for_order_spec(acn, source.channel_order)?;
        let target_index = channel_index_for_order_spec(acn, target.channel_order)?;
        let gain = normalization_gain(order, degree, source.normalization, target.normalization)?;
        let entry = ConversionEntry {
            source_index,
            target_index,
            order,
            degree,
            gain,
        };
        entries.push(entry);
        by_target_index.insert(target_index, entry);
    }
    Ok(ConversionPlan {
        source,
        target,
        entries,
        by_target_index,
    })
}

pub fn convert_frame(
    plan: &ConversionPlan,
    input: &[f64],
    output: &mut [f64],
) -> Result<(), AmbiNormError> {
    let expected_in = plan.source.channel_count()?;
    let expected_out = plan.target.channel_count()?;
    if input.len() != expected_in {
        return Err(AmbiNormError::BufferLengthMismatch {
            expected: expected_in,
            actual: input.len(),
        });
    }
    if output.len() != expected_out {
        return Err(AmbiNormError::BufferLengthMismatch {
            expected: expected_out,
            actual: output.len(),
        });
    }
    for (idx, sample) in input.iter().enumerate() {
        if !sample.is_finite() {
            return Err(AmbiNormError::NonFiniteSample { channel: idx });
        }
    }
    output.fill(0.0);
    for entry in &plan.entries {
        let val = input[entry.source_index] * entry.gain;
        output[entry.target_index] = if val == 0.0 { 0.0 } else { val };
    }
    Ok(())
}

pub fn compute_channel_energy_map(
    order: u8,
    samples: &[f64],
) -> Result<BTreeMap<usize, f64>, AmbiNormError> {
    let expected = channel_count_for_order(order)?;
    if samples.len() != expected {
        return Err(AmbiNormError::BufferLengthMismatch {
            expected,
            actual: samples.len(),
        });
    }
    let mut map = BTreeMap::new();
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(AmbiNormError::NonFiniteSample { channel: idx });
        }
        map.insert(idx, sample * sample);
    }
    Ok(map)
}

pub fn list_orders_in_plan(plan: &ConversionPlan) -> BTreeSet<u8> {
    let mut orders = BTreeSet::new();
    for entry in &plan.entries {
        orders.insert(entry.order);
    }
    orders
}

pub fn fnv1a_64_plan_fingerprint(plan: &ConversionPlan) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for entry in &plan.entries {
        let fields = [
            entry.source_index as u64,
            entry.target_index as u64,
            u64::from(entry.order),
            entry.degree as i64 as u64,
            entry.gain.to_bits(),
        ];
        for field in fields {
            for byte in field.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        }
    }
    hash
}

#[cfg(test)]
mod tests;
