#[cfg(test)]
mod tests;

use std::error::Error;
use std::f64::consts::FRAC_1_SQRT_2;
use std::fmt;

const MIN_ROUTE_GAIN_DB: f64 = -96.0;
const MAX_ROUTE_GAIN_DB: f64 = 12.0;
const MAX_COEFF_ABS: f64 = 2.0;
const ENERGY_MIN_TOLERANCE: f64 = 0.25;
const ENERGY_MAX_TOLERANCE: f64 = 1.65;
const SYMMETRY_TOLERANCE: f64 = 1e-6;
const LFE_ZERO_TOLERANCE: f64 = 1e-9;
const PEAK_SAFE_MAX_ABS_SUM: f64 = 4.5;
const DEFAULT_MAX_TARGET_ABS_SUM: f64 = 6.5;

const CHANNELS_712: [BedChannel; 10] = [
    BedChannel::Left,
    BedChannel::Right,
    BedChannel::Center,
    BedChannel::Lfe,
    BedChannel::LeftSide,
    BedChannel::RightSide,
    BedChannel::LeftRear,
    BedChannel::RightRear,
    BedChannel::LeftTopSide,
    BedChannel::RightTopSide,
];

const CHANNELS_714: [BedChannel; 12] = [
    BedChannel::Left,
    BedChannel::Right,
    BedChannel::Center,
    BedChannel::Lfe,
    BedChannel::LeftSide,
    BedChannel::RightSide,
    BedChannel::LeftRear,
    BedChannel::RightRear,
    BedChannel::LeftTopFront,
    BedChannel::RightTopFront,
    BedChannel::LeftTopRear,
    BedChannel::RightTopRear,
];

const CHANNELS_916: [BedChannel; 16] = [
    BedChannel::Left,
    BedChannel::Right,
    BedChannel::Center,
    BedChannel::Lfe,
    BedChannel::LeftSide,
    BedChannel::RightSide,
    BedChannel::LeftRear,
    BedChannel::RightRear,
    BedChannel::LeftWide,
    BedChannel::RightWide,
    BedChannel::LeftTopFront,
    BedChannel::RightTopFront,
    BedChannel::LeftTopMid,
    BedChannel::RightTopMid,
    BedChannel::LeftTopRear,
    BedChannel::RightTopRear,
];

const CHANNELS_71: [BedChannel; 8] = [
    BedChannel::Left,
    BedChannel::Right,
    BedChannel::Center,
    BedChannel::Lfe,
    BedChannel::LeftSide,
    BedChannel::RightSide,
    BedChannel::LeftRear,
    BedChannel::RightRear,
];

const CHANNELS_51: [BedChannel; 6] = [
    BedChannel::Left,
    BedChannel::Right,
    BedChannel::Center,
    BedChannel::Lfe,
    BedChannel::LeftSide,
    BedChannel::RightSide,
];

const CHANNELS_20: [BedChannel; 2] = [BedChannel::Left, BedChannel::Right];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayer {
    EarLevel,
    Lfe,
    Height,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedChannel {
    Left,
    Right,
    Center,
    Lfe,
    LeftSide,
    RightSide,
    LeftRear,
    RightRear,
    LeftWide,
    RightWide,
    LeftTopFront,
    RightTopFront,
    LeftTopSide,
    RightTopSide,
    LeftTopMid,
    RightTopMid,
    LeftTopRear,
    RightTopRear,
}

impl BedChannel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSide => "Ls",
            Self::RightSide => "Rs",
            Self::LeftRear => "Lrs",
            Self::RightRear => "Rrs",
            Self::LeftWide => "Lw",
            Self::RightWide => "Rw",
            Self::LeftTopFront => "Ltf",
            Self::RightTopFront => "Rtf",
            Self::LeftTopSide => "Lts",
            Self::RightTopSide => "Rts",
            Self::LeftTopMid => "Ltm",
            Self::RightTopMid => "Rtm",
            Self::LeftTopRear => "Ltr",
            Self::RightTopRear => "Rtr",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSide => "左侧环绕",
            Self::RightSide => "右侧环绕",
            Self::LeftRear => "左后环绕",
            Self::RightRear => "右后环绕",
            Self::LeftWide => "左宽声道",
            Self::RightWide => "右宽声道",
            Self::LeftTopFront => "左顶前置",
            Self::RightTopFront => "右顶前置",
            Self::LeftTopSide => "左顶侧置",
            Self::RightTopSide => "右顶侧置",
            Self::LeftTopMid => "左顶中置",
            Self::RightTopMid => "右顶中置",
            Self::LeftTopRear => "左顶后置",
            Self::RightTopRear => "右顶后置",
        }
    }

    pub fn layer(self) -> ChannelLayer {
        match self {
            Self::Lfe => ChannelLayer::Lfe,
            Self::LeftTopFront
            | Self::RightTopFront
            | Self::LeftTopSide
            | Self::RightTopSide
            | Self::LeftTopMid
            | Self::RightTopMid
            | Self::LeftTopRear
            | Self::RightTopRear => ChannelLayer::Height,
            Self::Left
            | Self::Right
            | Self::Center
            | Self::LeftSide
            | Self::RightSide
            | Self::LeftRear
            | Self::RightRear
            | Self::LeftWide
            | Self::RightWide => ChannelLayer::EarLevel,
        }
    }

    pub fn is_lfe(self) -> bool {
        self == Self::Lfe
    }

    pub fn is_height(self) -> bool {
        self.layer() == ChannelLayer::Height
    }

    pub fn is_center(self) -> bool {
        self == Self::Center
    }

    pub fn mirror(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Center => Self::Center,
            Self::Lfe => Self::Lfe,
            Self::LeftSide => Self::RightSide,
            Self::RightSide => Self::LeftSide,
            Self::LeftRear => Self::RightRear,
            Self::RightRear => Self::LeftRear,
            Self::LeftWide => Self::RightWide,
            Self::RightWide => Self::LeftWide,
            Self::LeftTopFront => Self::RightTopFront,
            Self::RightTopFront => Self::LeftTopFront,
            Self::LeftTopSide => Self::RightTopSide,
            Self::RightTopSide => Self::LeftTopSide,
            Self::LeftTopMid => Self::RightTopMid,
            Self::RightTopMid => Self::LeftTopMid,
            Self::LeftTopRear => Self::RightTopRear,
            Self::RightTopRear => Self::LeftTopRear,
        }
    }

    pub fn is_left_side(self) -> bool {
        matches!(
            self,
            Self::Left
                | Self::LeftSide
                | Self::LeftRear
                | Self::LeftWide
                | Self::LeftTopFront
                | Self::LeftTopSide
                | Self::LeftTopMid
                | Self::LeftTopRear
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayout {
    Atmos712,
    Atmos714,
    Atmos916,
}

impl BedLayout {
    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn channels(self) -> &'static [BedChannel] {
        match self {
            Self::Atmos712 => &CHANNELS_712,
            Self::Atmos714 => &CHANNELS_714,
            Self::Atmos916 => &CHANNELS_916,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Atmos712 => "7.1.2",
            Self::Atmos714 => "7.1.4",
            Self::Atmos916 => "9.1.6",
        }
    }

    pub fn index_of(self, channel: BedChannel) -> Option<usize> {
        self.channels().iter().position(|item| *item == channel)
    }

    pub fn height_channel_count(self) -> usize {
        self.channels()
            .iter()
            .filter(|channel| channel.is_height())
            .count()
    }

    pub fn has_wide_channels(self) -> bool {
        self == Self::Atmos916
    }

    pub fn as_downmix_target(self) -> Option<DownmixTarget> {
        match self {
            Self::Atmos712 => Some(DownmixTarget::Atmos712),
            Self::Atmos714 => Some(DownmixTarget::Atmos714),
            Self::Atmos916 => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownmixTarget {
    Atmos714,
    Atmos712,
    Surround71,
    Surround51,
    Stereo20,
}

impl DownmixTarget {
    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn channels(self) -> &'static [BedChannel] {
        match self {
            Self::Atmos714 => &CHANNELS_714,
            Self::Atmos712 => &CHANNELS_712,
            Self::Surround71 => &CHANNELS_71,
            Self::Surround51 => &CHANNELS_51,
            Self::Stereo20 => &CHANNELS_20,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Atmos714 => "7.1.4",
            Self::Atmos712 => "7.1.2",
            Self::Surround71 => "7.1",
            Self::Surround51 => "5.1",
            Self::Stereo20 => "2.0",
        }
    }

    pub fn index_of(self, channel: BedChannel) -> Option<usize> {
        self.channels().iter().position(|item| *item == channel)
    }

    pub fn has_lfe(self) -> bool {
        self != Self::Stereo20
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownmixNormalization {
    None,
    PowerPreserve,
    PeakSafe,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BedRouteEntry {
    pub source_slot: usize,
    pub source_channel: BedChannel,
    pub target_slot: usize,
    pub target_channel: BedChannel,
    pub gain_db: f64,
    pub mute: bool,
    pub phase_invert: bool,
}

impl BedRouteEntry {
    pub fn linear_gain(&self) -> f64 {
        if self.mute {
            return 0.0;
        }
        let magnitude = 10.0_f64.powf(self.gain_db / 20.0);
        if self.phase_invert {
            -magnitude
        } else {
            magnitude
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BedRoutingTable {
    pub layout: BedLayout,
    pub entries: Vec<BedRouteEntry>,
    pub allow_lfe_passthrough: bool,
    pub enforce_layer_isolation: bool,
}

impl BedRoutingTable {
    pub fn identity(layout: BedLayout) -> Self {
        let entries = layout
            .channels()
            .iter()
            .enumerate()
            .map(|(slot, channel)| BedRouteEntry {
                source_slot: slot,
                source_channel: *channel,
                target_slot: slot,
                target_channel: *channel,
                gain_db: 0.0,
                mute: false,
                phase_invert: false,
            })
            .collect();
        Self {
            layout,
            entries,
            allow_lfe_passthrough: true,
            enforce_layer_isolation: true,
        }
    }

    pub fn active_route_count(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.mute).count()
    }

    pub fn entry_for_source(&self, channel: BedChannel) -> Option<&BedRouteEntry> {
        self.entries
            .iter()
            .find(|entry| entry.source_channel == channel)
    }

    pub fn validate(&self) -> Result<(), BedRoutingError> {
        if self.entries.is_empty() {
            return Err(BedRoutingError::EmptyRoutingTable);
        }
        let channel_count = self.layout.channel_count();
        let mut seen_sources = Vec::with_capacity(channel_count);
        let mut seen_target_slots = Vec::with_capacity(channel_count);

        for entry in &self.entries {
            if entry.source_slot >= channel_count {
                return Err(BedRoutingError::SlotOutOfRange {
                    slot: entry.source_slot,
                    limit: channel_count,
                });
            }
            if entry.target_slot >= channel_count {
                return Err(BedRoutingError::SlotOutOfRange {
                    slot: entry.target_slot,
                    limit: channel_count,
                });
            }
            if self.layout.index_of(entry.source_channel).is_none() {
                return Err(BedRoutingError::ChannelNotInLayout {
                    layout: self.layout,
                    channel: entry.source_channel,
                });
            }
            if self.layout.index_of(entry.target_channel).is_none() {
                return Err(BedRoutingError::ChannelNotInLayout {
                    layout: self.layout,
                    channel: entry.target_channel,
                });
            }
            if seen_sources.contains(&entry.source_channel) {
                return Err(BedRoutingError::DuplicateSourceChannel {
                    channel: entry.source_channel,
                });
            }
            seen_sources.push(entry.source_channel);

            if seen_target_slots.contains(&entry.target_slot) {
                return Err(BedRoutingError::DuplicateTargetSlot {
                    slot: entry.target_slot,
                });
            }
            seen_target_slots.push(entry.target_slot);

            if !entry.gain_db.is_finite() {
                return Err(BedRoutingError::NonFiniteGain {
                    label: entry.source_channel.code(),
                });
            }
            if entry.gain_db < MIN_ROUTE_GAIN_DB || entry.gain_db > MAX_ROUTE_GAIN_DB {
                return Err(BedRoutingError::GainOutOfRange {
                    channel: entry.source_channel,
                    value_db: entry.gain_db,
                    min_db: MIN_ROUTE_GAIN_DB,
                    max_db: MAX_ROUTE_GAIN_DB,
                });
            }

            if entry.source_channel.is_lfe() || entry.target_channel.is_lfe() {
                if !self.allow_lfe_passthrough {
                    return Err(BedRoutingError::LfeRoutingViolation {
                        detail: "当前路由表禁止低频效果声道直通",
                    });
                }
                if entry.source_channel != entry.target_channel {
                    return Err(BedRoutingError::LfeRoutingViolation {
                        detail: "低频效果声道仅允许一一对应直通路由",
                    });
                }
                if entry.phase_invert {
                    return Err(BedRoutingError::LfeRoutingViolation {
                        detail: "低频效果声道禁止反相",
                    });
                }
            }

            if self.enforce_layer_isolation
                && entry.source_channel.layer() != entry.target_channel.layer()
            {
                return Err(BedRoutingError::CrossLayerViolation {
                    source: entry.source_channel,
                    target: entry.target_channel,
                });
            }
        }

        for expected_channel in self.layout.channels() {
            if !seen_sources.contains(expected_channel) {
                return Err(BedRoutingError::MissingSourceChannel {
                    channel: *expected_channel,
                });
            }
        }

        Ok(())
    }

    pub fn apply_frame(&self, input: &[f64]) -> Result<Vec<f64>, BedRoutingError> {
        self.validate()?;
        let channel_count = self.layout.channel_count();
        if input.len() != channel_count {
            return Err(BedRoutingError::FrameLengthMismatch {
                expected: channel_count,
                actual: input.len(),
            });
        }
        let mut output = vec![0.0; channel_count];
        for entry in &self.entries {
            let sample = input[entry.source_slot];
            if !sample.is_finite() {
                return Err(BedRoutingError::NonFiniteGain {
                    label: entry.source_channel.code(),
                });
            }
            output[entry.target_slot] += sample * entry.linear_gain();
        }
        Ok(output)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixAuditReport {
    pub source: BedLayout,
    pub target: DownmixTarget,
    pub max_target_abs_sum: f64,
    pub max_target_energy_sum: f64,
    pub min_source_energy_sum: f64,
    pub max_source_energy_sum: f64,
    pub lfe_folddown_leak: bool,
    pub symmetry_max_delta: f64,
    pub non_zero_entries: usize,
    pub energy_balanced: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixMatrix {
    pub source: BedLayout,
    pub target: DownmixTarget,
    pub normalization: DownmixNormalization,
    coefficients: Vec<f64>,
}

impl DownmixMatrix {
    pub fn from_rows(
        source: BedLayout,
        target: DownmixTarget,
        normalization: DownmixNormalization,
        coefficients: Vec<f64>,
    ) -> Result<Self, BedRoutingError> {
        let expected = source.channel_count() * target.channel_count();
        if coefficients.len() != expected {
            return Err(BedRoutingError::InvalidMatrixDimension {
                expected,
                actual: coefficients.len(),
            });
        }
        Ok(Self {
            source,
            target,
            normalization,
            coefficients,
        })
    }

    pub fn standard(source: BedLayout, target: DownmixTarget) -> Result<Self, BedRoutingError> {
        if !is_supported_downmix_path(source, target) {
            return Err(BedRoutingError::UnsupportedDownmixPath { source, target });
        }

        let coeffs = match (source, target) {
            (BedLayout::Atmos916, DownmixTarget::Atmos714) => matrix_916_to_714(),
            (BedLayout::Atmos714, DownmixTarget::Atmos712) => matrix_714_to_712(),
            (BedLayout::Atmos916, DownmixTarget::Atmos712) => multiply_matrices(
                &matrix_714_to_712(),
                DownmixTarget::Atmos712.channel_count(),
                BedLayout::Atmos714.channel_count(),
                &matrix_916_to_714(),
                BedLayout::Atmos916.channel_count(),
            ),
            (BedLayout::Atmos712, DownmixTarget::Surround71) => matrix_712_to_71(),
            (BedLayout::Atmos714, DownmixTarget::Surround71) => multiply_matrices(
                &matrix_712_to_71(),
                DownmixTarget::Surround71.channel_count(),
                BedLayout::Atmos712.channel_count(),
                &matrix_714_to_712(),
                BedLayout::Atmos714.channel_count(),
            ),
            (BedLayout::Atmos916, DownmixTarget::Surround71) => {
                let m_916_712 = multiply_matrices(
                    &matrix_714_to_712(),
                    DownmixTarget::Atmos712.channel_count(),
                    BedLayout::Atmos714.channel_count(),
                    &matrix_916_to_714(),
                    BedLayout::Atmos916.channel_count(),
                );
                multiply_matrices(
                    &matrix_712_to_71(),
                    DownmixTarget::Surround71.channel_count(),
                    BedLayout::Atmos712.channel_count(),
                    &m_916_712,
                    BedLayout::Atmos916.channel_count(),
                )
            }
            (BedLayout::Atmos712, DownmixTarget::Surround51) => multiply_matrices(
                &matrix_71_to_51(),
                DownmixTarget::Surround51.channel_count(),
                DownmixTarget::Surround71.channel_count(),
                &matrix_712_to_71(),
                BedLayout::Atmos712.channel_count(),
            ),
            (BedLayout::Atmos714, DownmixTarget::Surround51) => {
                let m_714_71 = multiply_matrices(
                    &matrix_712_to_71(),
                    DownmixTarget::Surround71.channel_count(),
                    BedLayout::Atmos712.channel_count(),
                    &matrix_714_to_712(),
                    BedLayout::Atmos714.channel_count(),
                );
                multiply_matrices(
                    &matrix_71_to_51(),
                    DownmixTarget::Surround51.channel_count(),
                    DownmixTarget::Surround71.channel_count(),
                    &m_714_71,
                    BedLayout::Atmos714.channel_count(),
                )
            }
            (BedLayout::Atmos916, DownmixTarget::Surround51) => {
                let m_916_712 = multiply_matrices(
                    &matrix_714_to_712(),
                    DownmixTarget::Atmos712.channel_count(),
                    BedLayout::Atmos714.channel_count(),
                    &matrix_916_to_714(),
                    BedLayout::Atmos916.channel_count(),
                );
                let m_916_71 = multiply_matrices(
                    &matrix_712_to_71(),
                    DownmixTarget::Surround71.channel_count(),
                    BedLayout::Atmos712.channel_count(),
                    &m_916_712,
                    BedLayout::Atmos916.channel_count(),
                );
                multiply_matrices(
                    &matrix_71_to_51(),
                    DownmixTarget::Surround51.channel_count(),
                    DownmixTarget::Surround71.channel_count(),
                    &m_916_71,
                    BedLayout::Atmos916.channel_count(),
                )
            }
            (BedLayout::Atmos712, DownmixTarget::Stereo20) => {
                let m_712_51 = multiply_matrices(
                    &matrix_71_to_51(),
                    DownmixTarget::Surround51.channel_count(),
                    DownmixTarget::Surround71.channel_count(),
                    &matrix_712_to_71(),
                    BedLayout::Atmos712.channel_count(),
                );
                multiply_matrices(
                    &matrix_51_to_20(),
                    DownmixTarget::Stereo20.channel_count(),
                    DownmixTarget::Surround51.channel_count(),
                    &m_712_51,
                    BedLayout::Atmos712.channel_count(),
                )
            }
            (BedLayout::Atmos714, DownmixTarget::Stereo20) => {
                let m_714_71 = multiply_matrices(
                    &matrix_712_to_71(),
                    DownmixTarget::Surround71.channel_count(),
                    BedLayout::Atmos712.channel_count(),
                    &matrix_714_to_712(),
                    BedLayout::Atmos714.channel_count(),
                );
                let m_714_51 = multiply_matrices(
                    &matrix_71_to_51(),
                    DownmixTarget::Surround51.channel_count(),
                    DownmixTarget::Surround71.channel_count(),
                    &m_714_71,
                    BedLayout::Atmos714.channel_count(),
                );
                multiply_matrices(
                    &matrix_51_to_20(),
                    DownmixTarget::Stereo20.channel_count(),
                    DownmixTarget::Surround51.channel_count(),
                    &m_714_51,
                    BedLayout::Atmos714.channel_count(),
                )
            }
            (BedLayout::Atmos916, DownmixTarget::Stereo20) => {
                let m_916_712 = multiply_matrices(
                    &matrix_714_to_712(),
                    DownmixTarget::Atmos712.channel_count(),
                    BedLayout::Atmos714.channel_count(),
                    &matrix_916_to_714(),
                    BedLayout::Atmos916.channel_count(),
                );
                let m_916_71 = multiply_matrices(
                    &matrix_712_to_71(),
                    DownmixTarget::Surround71.channel_count(),
                    BedLayout::Atmos712.channel_count(),
                    &m_916_712,
                    BedLayout::Atmos916.channel_count(),
                );
                let m_916_51 = multiply_matrices(
                    &matrix_71_to_51(),
                    DownmixTarget::Surround51.channel_count(),
                    DownmixTarget::Surround71.channel_count(),
                    &m_916_71,
                    BedLayout::Atmos916.channel_count(),
                );
                multiply_matrices(
                    &matrix_51_to_20(),
                    DownmixTarget::Stereo20.channel_count(),
                    DownmixTarget::Surround51.channel_count(),
                    &m_916_51,
                    BedLayout::Atmos916.channel_count(),
                )
            }
            _ => {
                return Err(BedRoutingError::UnsupportedDownmixPath { source, target });
            }
        };

        Self::from_rows(source, target, DownmixNormalization::PowerPreserve, coeffs)
    }

    pub fn coefficients(&self) -> &[f64] {
        &self.coefficients
    }

    pub fn coefficient(&self, target_idx: usize, source_idx: usize) -> Option<f64> {
        let cols = self.source.channel_count();
        let rows = self.target.channel_count();
        if target_idx >= rows || source_idx >= cols {
            return None;
        }
        self.coefficients
            .get(target_idx * cols + source_idx)
            .copied()
    }

    pub fn source_energy_sum(&self, source_idx: usize) -> f64 {
        let cols = self.source.channel_count();
        let rows = self.target.channel_count();
        let mut energy = 0.0;
        for row in 0..rows {
            let value = self.coefficients[row * cols + source_idx];
            energy += value * value;
        }
        energy
    }

    pub fn target_abs_sum(&self, target_idx: usize) -> f64 {
        let cols = self.source.channel_count();
        let start = target_idx * cols;
        self.coefficients[start..start + cols]
            .iter()
            .map(|value| value.abs())
            .sum()
    }

    pub fn target_energy_sum(&self, target_idx: usize) -> f64 {
        let cols = self.source.channel_count();
        let start = target_idx * cols;
        self.coefficients[start..start + cols]
            .iter()
            .map(|value| value * value)
            .sum()
    }

    pub fn apply_frame(&self, input: &[f64]) -> Result<Vec<f64>, BedRoutingError> {
        let cols = self.source.channel_count();
        let rows = self.target.channel_count();
        if input.len() != cols {
            return Err(BedRoutingError::FrameLengthMismatch {
                expected: cols,
                actual: input.len(),
            });
        }
        for (idx, value) in input.iter().enumerate() {
            if !value.is_finite() {
                return Err(BedRoutingError::NonFiniteGain {
                    label: self.source.channels()[idx].code(),
                });
            }
        }
        let mut output = vec![0.0; rows];
        for (row, out_sample) in output.iter_mut().enumerate() {
            let row_start = row * cols;
            let mut sum = 0.0;
            for (col, in_sample) in input.iter().enumerate() {
                sum += self.coefficients[row_start + col] * in_sample;
            }
            *out_sample = sum;
        }
        Ok(output)
    }

    pub fn validate(&self) -> Result<DownmixAuditReport, BedRoutingError> {
        let rows = self.target.channel_count();
        let cols = self.source.channel_count();
        let expected = rows * cols;
        if self.coefficients.len() != expected {
            return Err(BedRoutingError::InvalidMatrixDimension {
                expected,
                actual: self.coefficients.len(),
            });
        }

        let mut non_zero_entries = 0_usize;
        for row in 0..rows {
            for col in 0..cols {
                let value = self.coefficients[row * cols + col];
                if !value.is_finite() {
                    return Err(BedRoutingError::NonFiniteGain {
                        label: "下混系数"
                    });
                }
                if value.abs() > MAX_COEFF_ABS {
                    return Err(BedRoutingError::CoefficientOutOfRange {
                        row,
                        col,
                        value,
                        max_abs: MAX_COEFF_ABS,
                    });
                }
                if value.abs() > LFE_ZERO_TOLERANCE {
                    non_zero_entries += 1;
                }
            }
        }

        let lfe_folddown_leak = false;
        if let Some(src_lfe_idx) = self.source.index_of(BedChannel::Lfe) {
            let tgt_lfe_idx = self.target.index_of(BedChannel::Lfe);
            for row in 0..rows {
                let coeff = self.coefficients[row * cols + src_lfe_idx];
                if Some(row) == tgt_lfe_idx {
                    if (coeff - 1.0).abs() > SYMMETRY_TOLERANCE {
                        return Err(BedRoutingError::LfeRoutingViolation {
                            detail: "目标布局含低频效果声道时，LFE 直通系数必须为 1.0",
                        });
                    }
                } else if coeff.abs() > LFE_ZERO_TOLERANCE {
                    return Err(BedRoutingError::LfeRoutingViolation {
                        detail: "禁止将低频效果声道下混至非 LFE 目标声道",
                    });
                }
            }
        }

        if let Some(tgt_lfe_idx) = self.target.index_of(BedChannel::Lfe) {
            for col in 0..cols {
                let src_channel = self.source.channels()[col];
                if !src_channel.is_lfe()
                    && self.coefficients[tgt_lfe_idx * cols + col].abs() > LFE_ZERO_TOLERANCE
                {
                    return Err(BedRoutingError::LfeRoutingViolation {
                        detail: "禁止将主声道或高度声道混入 LFE 目标声道",
                    });
                }
            }
        }

        let mut max_target_abs_sum = 0.0_f64;
        let mut max_target_energy_sum = 0.0_f64;
        let headroom_limit = match self.normalization {
            DownmixNormalization::PeakSafe => PEAK_SAFE_MAX_ABS_SUM,
            DownmixNormalization::PowerPreserve | DownmixNormalization::None => {
                DEFAULT_MAX_TARGET_ABS_SUM
            }
        };

        for row in 0..rows {
            let abs_sum = self.target_abs_sum(row);
            let energy_sum = self.target_energy_sum(row);
            if abs_sum > max_target_abs_sum {
                max_target_abs_sum = abs_sum;
            }
            if energy_sum > max_target_energy_sum {
                max_target_energy_sum = energy_sum;
            }
            if abs_sum > headroom_limit {
                return Err(BedRoutingError::TargetHeadroomExceeded {
                    target_channel: self.target.channels()[row],
                    abs_sum,
                    limit: headroom_limit,
                });
            }
        }

        let mut min_source_energy_sum = f64::INFINITY;
        let mut max_source_energy_sum = 0.0_f64;
        let mut energy_balanced = true;

        for col in 0..cols {
            let src_channel = self.source.channels()[col];
            if src_channel.is_lfe() {
                continue;
            }
            let energy = self.source_energy_sum(col);
            if energy < min_source_energy_sum {
                min_source_energy_sum = energy;
            }
            if energy > max_source_energy_sum {
                max_source_energy_sum = energy;
            }
            if !(ENERGY_MIN_TOLERANCE..=ENERGY_MAX_TOLERANCE).contains(&energy) {
                energy_balanced = false;
                if self.normalization == DownmixNormalization::PowerPreserve {
                    return Err(BedRoutingError::EnergyConservationViolation {
                        channel: src_channel,
                        energy,
                        min_energy: ENERGY_MIN_TOLERANCE,
                        max_energy: ENERGY_MAX_TOLERANCE,
                    });
                }
            }
        }

        if !min_source_energy_sum.is_finite() {
            min_source_energy_sum = 0.0;
        }

        let mut symmetry_max_delta = 0.0_f64;
        for (src_idx, src_channel) in self.source.channels().iter().enumerate() {
            if !src_channel.is_left_side() {
                continue;
            }
            let mirrored_src = src_channel.mirror();
            let Some(mirrored_src_idx) = self.source.index_of(mirrored_src) else {
                continue;
            };
            for (tgt_idx, tgt_channel) in self.target.channels().iter().enumerate() {
                let mirrored_tgt = tgt_channel.mirror();
                let Some(mirrored_tgt_idx) = self.target.index_of(mirrored_tgt) else {
                    continue;
                };
                let left_coeff = self.coefficients[tgt_idx * cols + src_idx];
                let right_coeff = self.coefficients[mirrored_tgt_idx * cols + mirrored_src_idx];
                let delta = (left_coeff - right_coeff).abs();
                if delta > symmetry_max_delta {
                    symmetry_max_delta = delta;
                }
                if delta > SYMMETRY_TOLERANCE {
                    return Err(BedRoutingError::StereoSymmetryViolation {
                        left: *src_channel,
                        right: mirrored_src,
                        delta,
                        tolerance: SYMMETRY_TOLERANCE,
                    });
                }
            }
        }

        Ok(DownmixAuditReport {
            source: self.source,
            target: self.target,
            max_target_abs_sum,
            max_target_energy_sum,
            min_source_energy_sum,
            max_source_energy_sum,
            lfe_folddown_leak,
            symmetry_max_delta,
            non_zero_entries,
            energy_balanced,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BedRoutingError {
    UnsupportedDownmixPath {
        source: BedLayout,
        target: DownmixTarget,
    },
    InvalidMatrixDimension {
        expected: usize,
        actual: usize,
    },
    NonFiniteGain {
        label: &'static str,
    },
    GainOutOfRange {
        channel: BedChannel,
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    CoefficientOutOfRange {
        row: usize,
        col: usize,
        value: f64,
        max_abs: f64,
    },
    SlotOutOfRange {
        slot: usize,
        limit: usize,
    },
    ChannelNotInLayout {
        layout: BedLayout,
        channel: BedChannel,
    },
    DuplicateTargetSlot {
        slot: usize,
    },
    DuplicateSourceChannel {
        channel: BedChannel,
    },
    MissingSourceChannel {
        channel: BedChannel,
    },
    LfeRoutingViolation {
        detail: &'static str,
    },
    CrossLayerViolation {
        source: BedChannel,
        target: BedChannel,
    },
    FrameLengthMismatch {
        expected: usize,
        actual: usize,
    },
    EnergyConservationViolation {
        channel: BedChannel,
        energy: f64,
        min_energy: f64,
        max_energy: f64,
    },
    StereoSymmetryViolation {
        left: BedChannel,
        right: BedChannel,
        delta: f64,
        tolerance: f64,
    },
    TargetHeadroomExceeded {
        target_channel: BedChannel,
        abs_sum: f64,
        limit: f64,
    },
    EmptyRoutingTable,
}

impl fmt::Display for BedRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedDownmixPath { source, target } => {
                write!(f, "不支持从 {} 下混至 {}", source.label(), target.label())
            }
            Self::InvalidMatrixDimension { expected, actual } => {
                write!(f, "下混矩阵元素数量无效：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteGain { label } => {
                write!(f, "声道或参数 {label} 存在非有限数值")
            }
            Self::GainOutOfRange {
                channel,
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "声道 {} 增益 {value_db:.2} dB 超出允许范围 [{min_db:.1}, {max_db:.1}] dB",
                    channel.display_name()
                )
            }
            Self::CoefficientOutOfRange {
                row,
                col,
                value,
                max_abs,
            } => {
                write!(
                    f,
                    "下混矩阵位置 ({row}, {col}) 系数 {value:.4} 绝对值超过上限 {max_abs:.2}"
                )
            }
            Self::SlotOutOfRange { slot, limit } => {
                write!(f, "声道槽位索引 {slot} 超出范围 [0, {limit})")
            }
            Self::ChannelNotInLayout { layout, channel } => {
                write!(
                    f,
                    "声道 {} 不属于布局 {}",
                    channel.display_name(),
                    layout.label()
                )
            }
            Self::DuplicateTargetSlot { slot } => {
                write!(f, "目标声道槽位 {slot} 被重复映射")
            }
            Self::DuplicateSourceChannel { channel } => {
                write!(f, "源声道 {} 存在重复路由项", channel.display_name())
            }
            Self::MissingSourceChannel { channel } => {
                write!(f, "路由表缺少源声道 {} 的映射项", channel.display_name())
            }
            Self::LfeRoutingViolation { detail } => {
                write!(f, "低频效果声道路由违规：{detail}")
            }
            Self::CrossLayerViolation { source, target } => {
                write!(
                    f,
                    "禁止跨层路由：{} -> {}",
                    source.display_name(),
                    target.display_name()
                )
            }
            Self::FrameLengthMismatch { expected, actual } => {
                write!(f, "采样帧声道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::EnergyConservationViolation {
                channel,
                energy,
                min_energy,
                max_energy,
            } => {
                write!(
                    f,
                    "声道 {} 下混能量系数 {energy:.4} 超出守恒区间 [{min_energy:.2}, {max_energy:.2}]",
                    channel.display_name()
                )
            }
            Self::StereoSymmetryViolation {
                left,
                right,
                delta,
                tolerance,
            } => {
                write!(
                    f,
                    "左右声道 {} / {} 下混系数不对称：偏差 {delta:.6} 超过容差 {tolerance:.6}",
                    left.display_name(),
                    right.display_name()
                )
            }
            Self::TargetHeadroomExceeded {
                target_channel,
                abs_sum,
                limit,
            } => {
                write!(
                    f,
                    "目标声道 {} 绝对系数和 {abs_sum:.4} 超过余量上限 {limit:.2}",
                    target_channel.display_name()
                )
            }
            Self::EmptyRoutingTable => write!(f, "Bed 声道路由表不能为空"),
        }
    }
}

impl Error for BedRoutingError {}

pub fn is_supported_downmix_path(source: BedLayout, target: DownmixTarget) -> bool {
    matches!(
        (source, target),
        (BedLayout::Atmos916, DownmixTarget::Atmos714)
            | (BedLayout::Atmos916, DownmixTarget::Atmos712)
            | (BedLayout::Atmos916, DownmixTarget::Surround71)
            | (BedLayout::Atmos916, DownmixTarget::Surround51)
            | (BedLayout::Atmos916, DownmixTarget::Stereo20)
            | (BedLayout::Atmos714, DownmixTarget::Atmos712)
            | (BedLayout::Atmos714, DownmixTarget::Surround71)
            | (BedLayout::Atmos714, DownmixTarget::Surround51)
            | (BedLayout::Atmos714, DownmixTarget::Stereo20)
            | (BedLayout::Atmos712, DownmixTarget::Surround71)
            | (BedLayout::Atmos712, DownmixTarget::Surround51)
            | (BedLayout::Atmos712, DownmixTarget::Stereo20)
    )
}

fn set_coeff(
    matrix: &mut [f64],
    cols: usize,
    tgt_list: &[BedChannel],
    src_list: &[BedChannel],
    tgt: BedChannel,
    src: BedChannel,
    gain: f64,
) {
    if let (Some(row), Some(col)) = (
        tgt_list.iter().position(|item| *item == tgt),
        src_list.iter().position(|item| *item == src),
    ) {
        matrix[row * cols + col] = gain;
    }
}

fn matrix_916_to_714() -> Vec<f64> {
    let src = &CHANNELS_916;
    let tgt = &CHANNELS_714;
    let cols = src.len();
    let rows = tgt.len();
    let mut m = vec![0.0; rows * cols];
    for ch in tgt {
        set_coeff(&mut m, cols, tgt, src, *ch, *ch, 1.0);
    }
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Left,
        BedChannel::LeftWide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftSide,
        BedChannel::LeftWide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Right,
        BedChannel::RightWide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightSide,
        BedChannel::RightWide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftTopFront,
        BedChannel::LeftTopMid,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftTopRear,
        BedChannel::LeftTopMid,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightTopFront,
        BedChannel::RightTopMid,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightTopRear,
        BedChannel::RightTopMid,
        FRAC_1_SQRT_2,
    );
    m
}

fn matrix_714_to_712() -> Vec<f64> {
    let src = &CHANNELS_714;
    let tgt = &CHANNELS_712;
    let cols = src.len();
    let rows = tgt.len();
    let mut m = vec![0.0; rows * cols];
    for ch in &CHANNELS_71 {
        set_coeff(&mut m, cols, tgt, src, *ch, *ch, 1.0);
    }
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftTopSide,
        BedChannel::LeftTopFront,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftTopSide,
        BedChannel::LeftTopRear,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightTopSide,
        BedChannel::RightTopFront,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightTopSide,
        BedChannel::RightTopRear,
        FRAC_1_SQRT_2,
    );
    m
}

fn matrix_712_to_71() -> Vec<f64> {
    let src = &CHANNELS_712;
    let tgt = &CHANNELS_71;
    let cols = src.len();
    let rows = tgt.len();
    let mut m = vec![0.0; rows * cols];
    for ch in tgt {
        set_coeff(&mut m, cols, tgt, src, *ch, *ch, 1.0);
    }
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftSide,
        BedChannel::LeftTopSide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftRear,
        BedChannel::LeftTopSide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightSide,
        BedChannel::RightTopSide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightRear,
        BedChannel::RightTopSide,
        FRAC_1_SQRT_2,
    );
    m
}

fn matrix_71_to_51() -> Vec<f64> {
    let src = &CHANNELS_71;
    let tgt = &CHANNELS_51;
    let cols = src.len();
    let rows = tgt.len();
    let mut m = vec![0.0; rows * cols];
    for ch in tgt {
        set_coeff(&mut m, cols, tgt, src, *ch, *ch, 1.0);
    }
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::LeftSide,
        BedChannel::LeftRear,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::RightSide,
        BedChannel::RightRear,
        FRAC_1_SQRT_2,
    );
    m
}

fn matrix_51_to_20() -> Vec<f64> {
    let src = &CHANNELS_51;
    let tgt = &CHANNELS_20;
    let cols = src.len();
    let rows = tgt.len();
    let mut m = vec![0.0; rows * cols];
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Left,
        BedChannel::Left,
        1.0,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Right,
        BedChannel::Right,
        1.0,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Left,
        BedChannel::Center,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Right,
        BedChannel::Center,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Left,
        BedChannel::LeftSide,
        FRAC_1_SQRT_2,
    );
    set_coeff(
        &mut m,
        cols,
        tgt,
        src,
        BedChannel::Right,
        BedChannel::RightSide,
        FRAC_1_SQRT_2,
    );
    m
}

fn multiply_matrices(
    left: &[f64],
    left_rows: usize,
    shared: usize,
    right: &[f64],
    right_cols: usize,
) -> Vec<f64> {
    let mut out = vec![0.0; left_rows * right_cols];
    for row in 0..left_rows {
        for col in 0..right_cols {
            let mut sum = 0.0;
            for k in 0..shared {
                sum += left[row * shared + k] * right[k * right_cols + col];
            }
            out[row * right_cols + col] = sum;
        }
    }
    out
}
