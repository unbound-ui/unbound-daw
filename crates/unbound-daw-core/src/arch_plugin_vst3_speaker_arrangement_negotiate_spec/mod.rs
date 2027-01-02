use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerBit {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftOfCenter,
    RightOfCenter,
    CenterSurround,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontCenter,
    TopFrontRight,
    TopRearLeft,
    TopRearCenter,
    TopRearRight,
}

impl SpeakerBit {
    pub fn mask(self) -> u64 {
        match self {
            Self::Left => 1_u64 << 0,
            Self::Right => 1_u64 << 1,
            Self::Center => 1_u64 << 2,
            Self::Lfe => 1_u64 << 3,
            Self::LeftSurround => 1_u64 << 4,
            Self::RightSurround => 1_u64 << 5,
            Self::LeftOfCenter => 1_u64 << 6,
            Self::RightOfCenter => 1_u64 << 7,
            Self::CenterSurround => 1_u64 << 8,
            Self::SideLeft => 1_u64 << 9,
            Self::SideRight => 1_u64 << 10,
            Self::TopCenter => 1_u64 << 11,
            Self::TopFrontLeft => 1_u64 << 12,
            Self::TopFrontCenter => 1_u64 << 13,
            Self::TopFrontRight => 1_u64 << 14,
            Self::TopRearLeft => 1_u64 << 15,
            Self::TopRearCenter => 1_u64 << 16,
            Self::TopRearRight => 1_u64 << 17,
        }
    }

    pub fn all_canonical() -> Vec<Self> {
        vec![
            Self::Left,
            Self::Right,
            Self::Center,
            Self::Lfe,
            Self::LeftSurround,
            Self::RightSurround,
            Self::LeftOfCenter,
            Self::RightOfCenter,
            Self::CenterSurround,
            Self::SideLeft,
            Self::SideRight,
            Self::TopCenter,
            Self::TopFrontLeft,
            Self::TopFrontCenter,
            Self::TopFrontRight,
            Self::TopRearLeft,
            Self::TopRearCenter,
            Self::TopRearRight,
        ]
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::TopCenter
                | Self::TopFrontLeft
                | Self::TopFrontCenter
                | Self::TopFrontRight
                | Self::TopRearLeft
                | Self::TopRearCenter
                | Self::TopRearRight
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左后环绕",
            Self::RightSurround => "右后环绕",
            Self::LeftOfCenter => "左中前",
            Self::RightOfCenter => "右中前",
            Self::CenterSurround => "后中置",
            Self::SideLeft => "左侧环绕",
            Self::SideRight => "右侧环绕",
            Self::TopCenter => "顶部中置",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontCenter => "顶前中",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearCenter => "顶后中",
            Self::TopRearRight => "顶后右",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardArrangement {
    Empty,
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround50,
    Surround51,
    Surround71,
    Atmos514,
    Atmos714,
    Custom(u64),
}

impl StandardArrangement {
    pub fn to_mask(self) -> u64 {
        match self {
            Self::Empty => 0,
            Self::Mono => SpeakerBit::Center.mask(),
            Self::Stereo => SpeakerBit::Left.mask() | SpeakerBit::Right.mask(),
            Self::Lcr => {
                SpeakerBit::Left.mask() | SpeakerBit::Right.mask() | SpeakerBit::Center.mask()
            }
            Self::Quad => {
                SpeakerBit::Left.mask()
                    | SpeakerBit::Right.mask()
                    | SpeakerBit::LeftSurround.mask()
                    | SpeakerBit::RightSurround.mask()
            }
            Self::Surround50 => {
                SpeakerBit::Left.mask()
                    | SpeakerBit::Right.mask()
                    | SpeakerBit::Center.mask()
                    | SpeakerBit::LeftSurround.mask()
                    | SpeakerBit::RightSurround.mask()
            }
            Self::Surround51 => Self::Surround50.to_mask() | SpeakerBit::Lfe.mask(),
            Self::Surround71 => {
                Self::Surround51.to_mask()
                    | SpeakerBit::SideLeft.mask()
                    | SpeakerBit::SideRight.mask()
            }
            Self::Atmos514 => {
                Self::Surround51.to_mask()
                    | SpeakerBit::TopFrontLeft.mask()
                    | SpeakerBit::TopFrontRight.mask()
                    | SpeakerBit::TopRearLeft.mask()
                    | SpeakerBit::TopRearRight.mask()
            }
            Self::Atmos714 => {
                Self::Surround71.to_mask()
                    | SpeakerBit::TopFrontLeft.mask()
                    | SpeakerBit::TopFrontRight.mask()
                    | SpeakerBit::TopRearLeft.mask()
                    | SpeakerBit::TopRearRight.mask()
            }
            Self::Custom(mask) => mask,
        }
    }

    pub fn from_mask(mask: u64) -> Self {
        if mask == Self::Empty.to_mask() {
            Self::Empty
        } else if mask == Self::Mono.to_mask() {
            Self::Mono
        } else if mask == Self::Stereo.to_mask() {
            Self::Stereo
        } else if mask == Self::Lcr.to_mask() {
            Self::Lcr
        } else if mask == Self::Quad.to_mask() {
            Self::Quad
        } else if mask == Self::Surround50.to_mask() {
            Self::Surround50
        } else if mask == Self::Surround51.to_mask() {
            Self::Surround51
        } else if mask == Self::Surround71.to_mask() {
            Self::Surround71
        } else if mask == Self::Atmos514.to_mask() {
            Self::Atmos514
        } else if mask == Self::Atmos714.to_mask() {
            Self::Atmos714
        } else {
            Self::Custom(mask)
        }
    }

    pub fn channel_count(self) -> usize {
        self.to_mask().count_ones() as usize
    }

    pub fn has_lfe(self) -> bool {
        (self.to_mask() & SpeakerBit::Lfe.mask()) != 0
    }

    pub fn has_height(self) -> bool {
        let height_mask = SpeakerBit::TopCenter.mask()
            | SpeakerBit::TopFrontLeft.mask()
            | SpeakerBit::TopFrontCenter.mask()
            | SpeakerBit::TopFrontRight.mask()
            | SpeakerBit::TopRearLeft.mask()
            | SpeakerBit::TopRearCenter.mask()
            | SpeakerBit::TopRearRight.mask();
        (self.to_mask() & height_mask) != 0
    }

    pub fn ordered_speakers(self) -> Vec<SpeakerBit> {
        let mask = self.to_mask();
        SpeakerBit::all_canonical()
            .into_iter()
            .filter(|speaker| (mask & speaker.mask()) != 0)
            .collect()
    }

    pub fn has_unknown_bits(self) -> bool {
        let mut known_mask = 0_u64;
        for speaker in SpeakerBit::all_canonical() {
            known_mask |= speaker.mask();
        }
        (self.to_mask() & !known_mask) != 0
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Empty => "空布局",
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "三声道前置",
            Self::Quad => "四声道环绕",
            Self::Surround50 => "五点零环绕",
            Self::Surround51 => "五点一环绕",
            Self::Surround71 => "七点一环绕",
            Self::Atmos514 => "五点一点四全景声",
            Self::Atmos714 => "七点一点四全景声",
            Self::Custom(_) => "自定义布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusType {
    Main,
    Aux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    StrictExact,
    AllowDownmixToStereo,
    AllowDownmixToMono,
    AllowMonoStereoBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationOutcome {
    ExactMatch,
    FallbackStereo,
    FallbackMono,
    FallbackUpmixMonoToStereo,
    Rejected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixConfig {
    pub center_gain: f64,
    pub surround_gain: f64,
    pub rear_center_gain: f64,
    pub height_gain: f64,
    pub include_lfe: bool,
    pub lfe_gain: f64,
    pub mono_equal_power: bool,
    pub normalize_peak: bool,
}

impl DownmixConfig {
    pub fn itu_standard() -> Self {
        Self {
            center_gain: core::f64::consts::FRAC_1_SQRT_2,
            surround_gain: core::f64::consts::FRAC_1_SQRT_2,
            rear_center_gain: 0.5,
            height_gain: 0.5,
            include_lfe: false,
            lfe_gain: 0.0,
            mono_equal_power: true,
            normalize_peak: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpeakerSpecError> {
        let gains = [
            ("中置增益", self.center_gain),
            ("环绕增益", self.surround_gain),
            ("后中置增益", self.rear_center_gain),
            ("顶部声道增益", self.height_gain),
            ("低频效果增益", self.lfe_gain),
        ];
        for (name, value) in gains {
            if !value.is_finite() || value < 0.0 || value > 2.0 {
                return Err(SpeakerSpecError::InvalidGain {
                    field: String::from(name),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusDescriptor {
    pub bus_index: u32,
    pub name: String,
    pub direction: BusDirection,
    pub bus_type: BusType,
    pub active: bool,
    pub supported_arrangements: Vec<StandardArrangement>,
    pub preferred_arrangement: StandardArrangement,
}

impl BusDescriptor {
    pub fn validate(&self) -> Result<(), SpeakerSpecError> {
        if self.name.trim().is_empty() {
            return Err(SpeakerSpecError::EmptyBusName {
                bus_index: self.bus_index,
            });
        }
        if self.supported_arrangements.is_empty() {
            return Err(SpeakerSpecError::EmptySupportedArrangements {
                bus_index: self.bus_index,
                bus_name: self.name.clone(),
            });
        }
        for arrangement in &self.supported_arrangements {
            if arrangement.has_unknown_bits() {
                return Err(SpeakerSpecError::UnknownSpeakerBits {
                    mask: arrangement.to_mask(),
                });
            }
        }
        if self.preferred_arrangement.has_unknown_bits() {
            return Err(SpeakerSpecError::UnknownSpeakerBits {
                mask: self.preferred_arrangement.to_mask(),
            });
        }
        if !self
            .supported_arrangements
            .contains(&self.preferred_arrangement)
        {
            return Err(SpeakerSpecError::PreferredNotSupported {
                bus_index: self.bus_index,
                bus_name: self.name.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginArrangementSpec {
    pub plugin_id: String,
    pub input_buses: BTreeMap<u32, BusDescriptor>,
    pub output_buses: BTreeMap<u32, BusDescriptor>,
    pub allow_asymmetric_io: bool,
    pub fallback_policy: FallbackPolicy,
    pub downmix_config: DownmixConfig,
}

impl PluginArrangementSpec {
    pub fn validate(&self) -> Result<(), SpeakerSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(SpeakerSpecError::EmptyPluginId);
        }
        self.downmix_config.validate()?;
        for (index, bus) in &self.input_buses {
            if *index != bus.bus_index || bus.direction != BusDirection::Input {
                return Err(SpeakerSpecError::BusDirectionMismatch {
                    bus_index: *index,
                    bus_name: bus.name.clone(),
                });
            }
            bus.validate()?;
        }
        for (index, bus) in &self.output_buses {
            if *index != bus.bus_index || bus.direction != BusDirection::Output {
                return Err(SpeakerSpecError::BusDirectionMismatch {
                    bus_index: *index,
                    bus_name: bus.name.clone(),
                });
            }
            bus.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostBusRequest {
    pub bus_index: u32,
    pub direction: BusDirection,
    pub desired: StandardArrangement,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCoeff {
    pub src_index: usize,
    pub dst_index: usize,
    pub src_speaker: SpeakerBit,
    pub dst_speaker: SpeakerBit,
    pub gain_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelConversionMatrix {
    pub source: StandardArrangement,
    pub target: StandardArrangement,
    pub coeffs: Vec<MatrixCoeff>,
    pub peak_normalization_scale: f64,
    pub dropped_speakers: BTreeSet<SpeakerBit>,
}

impl ChannelConversionMatrix {
    pub fn build(
        source: StandardArrangement,
        target: StandardArrangement,
        config: &DownmixConfig,
    ) -> Result<Self, SpeakerSpecError> {
        config.validate()?;
        if source.has_unknown_bits() {
            return Err(SpeakerSpecError::UnknownSpeakerBits {
                mask: source.to_mask(),
            });
        }
        if target.has_unknown_bits() {
            return Err(SpeakerSpecError::UnknownSpeakerBits {
                mask: target.to_mask(),
            });
        }
        let src_speakers = source.ordered_speakers();
        let dst_speakers = target.ordered_speakers();
        if src_speakers.is_empty() || dst_speakers.is_empty() {
            return Err(SpeakerSpecError::UnsupportedConversion {
                source: source.display_name_zh(),
                target: target.display_name_zh(),
            });
        }

        let mut coeffs = Vec::new();
        let mut dropped_speakers = BTreeSet::new();

        if source == target {
            for (idx, speaker) in src_speakers.iter().enumerate() {
                coeffs.push(MatrixCoeff {
                    src_index: idx,
                    dst_index: idx,
                    src_speaker: *speaker,
                    dst_speaker: *speaker,
                    gain_linear: 1.0,
                });
            }
            return Ok(Self {
                source,
                target,
                coeffs,
                peak_normalization_scale: 1.0,
                dropped_speakers,
            });
        }

        match target {
            StandardArrangement::Stereo => {
                let left_idx = 0_usize;
                let right_idx = 1_usize;
                for (src_idx, speaker) in src_speakers.iter().enumerate() {
                    match speaker {
                        SpeakerBit::Left => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: 1.0,
                            });
                        }
                        SpeakerBit::Right => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: 1.0,
                            });
                        }
                        SpeakerBit::Center => {
                            let gain = if source == StandardArrangement::Mono {
                                if config.mono_equal_power {
                                    core::f64::consts::FRAC_1_SQRT_2
                                } else {
                                    1.0
                                }
                            } else {
                                config.center_gain
                            };
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: gain,
                            });
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: gain,
                            });
                        }
                        SpeakerBit::LeftSurround | SpeakerBit::SideLeft => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: config.surround_gain,
                            });
                        }
                        SpeakerBit::RightSurround | SpeakerBit::SideRight => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: config.surround_gain,
                            });
                        }
                        SpeakerBit::LeftOfCenter => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: 0.866_025_403_784_438_6,
                            });
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: 0.5,
                            });
                        }
                        SpeakerBit::RightOfCenter => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: 0.5,
                            });
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: 0.866_025_403_784_438_6,
                            });
                        }
                        SpeakerBit::CenterSurround => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: config.rear_center_gain,
                            });
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: config.rear_center_gain,
                            });
                        }
                        SpeakerBit::TopFrontLeft | SpeakerBit::TopRearLeft => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: config.height_gain,
                            });
                        }
                        SpeakerBit::TopFrontRight | SpeakerBit::TopRearRight => {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: config.height_gain,
                            });
                        }
                        SpeakerBit::TopCenter
                        | SpeakerBit::TopFrontCenter
                        | SpeakerBit::TopRearCenter => {
                            let half_height = config.height_gain * 0.5;
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: left_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Left,
                                gain_linear: half_height,
                            });
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: right_idx,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Right,
                                gain_linear: half_height,
                            });
                        }
                        SpeakerBit::Lfe => {
                            if config.include_lfe && config.lfe_gain > 0.0 {
                                coeffs.push(MatrixCoeff {
                                    src_index: src_idx,
                                    dst_index: left_idx,
                                    src_speaker: *speaker,
                                    dst_speaker: SpeakerBit::Left,
                                    gain_linear: config.lfe_gain,
                                });
                                coeffs.push(MatrixCoeff {
                                    src_index: src_idx,
                                    dst_index: right_idx,
                                    src_speaker: *speaker,
                                    dst_speaker: SpeakerBit::Right,
                                    gain_linear: config.lfe_gain,
                                });
                            } else {
                                dropped_speakers.insert(SpeakerBit::Lfe);
                            }
                        }
                    }
                }
            }
            StandardArrangement::Mono => {
                let stereo_matrix = Self::build(source, StandardArrangement::Stereo, config)?;
                let mut per_src: BTreeMap<usize, f64> = BTreeMap::new();
                let factor = if config.mono_equal_power {
                    core::f64::consts::FRAC_1_SQRT_2
                } else {
                    0.5
                };
                if source == StandardArrangement::Stereo {
                    for (src_idx, speaker) in src_speakers.iter().enumerate() {
                        coeffs.push(MatrixCoeff {
                            src_index: src_idx,
                            dst_index: 0,
                            src_speaker: *speaker,
                            dst_speaker: SpeakerBit::Center,
                            gain_linear: factor,
                        });
                    }
                } else {
                    for coeff in stereo_matrix.coeffs {
                        let entry = per_src.entry(coeff.src_index).or_insert(0.0);
                        *entry += coeff.gain_linear * factor;
                    }
                    dropped_speakers = stereo_matrix.dropped_speakers;
                    for (src_idx, gain) in per_src {
                        if let Some(speaker) = src_speakers.get(src_idx) {
                            coeffs.push(MatrixCoeff {
                                src_index: src_idx,
                                dst_index: 0,
                                src_speaker: *speaker,
                                dst_speaker: SpeakerBit::Center,
                                gain_linear: gain,
                            });
                        }
                    }
                }
            }
            _ => {
                return Err(SpeakerSpecError::UnsupportedConversion {
                    source: source.display_name_zh(),
                    target: target.display_name_zh(),
                });
            }
        }

        let mut peak_normalization_scale = 1.0_f64;
        if config.normalize_peak && !coeffs.is_empty() {
            let mut row_sums: BTreeMap<usize, f64> = BTreeMap::new();
            for coeff in &coeffs {
                let sum = row_sums.entry(coeff.dst_index).or_insert(0.0);
                *sum += coeff.gain_linear.abs();
            }
            let mut max_sum = 0.0_f64;
            for sum in row_sums.values() {
                if *sum > max_sum {
                    max_sum = *sum;
                }
            }
            if max_sum > 1.0 {
                peak_normalization_scale = 1.0 / max_sum;
                for coeff in &mut coeffs {
                    coeff.gain_linear *= peak_normalization_scale;
                }
            }
        }

        Ok(Self {
            source,
            target,
            coeffs,
            peak_normalization_scale,
            dropped_speakers,
        })
    }

    pub fn apply_frame(&self, input: &[f64], output: &mut [f64]) -> Result<(), SpeakerSpecError> {
        let expected_in = self.source.channel_count();
        let expected_out = self.target.channel_count();
        if input.len() != expected_in {
            return Err(SpeakerSpecError::ChannelCountMismatch {
                role: "输入",
                expected: expected_in,
                actual: input.len(),
            });
        }
        if output.len() != expected_out {
            return Err(SpeakerSpecError::ChannelCountMismatch {
                role: "输出",
                expected: expected_out,
                actual: output.len(),
            });
        }
        for sample in input {
            if !sample.is_finite() {
                return Err(SpeakerSpecError::NonFiniteSample);
            }
        }
        for slot in output.iter_mut() {
            *slot = 0.0;
        }
        for coeff in &self.coeffs {
            if let (Some(src), Some(dst)) =
                (input.get(coeff.src_index), output.get_mut(coeff.dst_index))
            {
                *dst += *src * coeff.gain_linear;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedBusResult {
    pub bus_index: u32,
    pub direction: BusDirection,
    pub host_requested: StandardArrangement,
    pub plugin_accepted: Option<StandardArrangement>,
    pub outcome: NegotiationOutcome,
    pub requires_host_downmix: bool,
    pub requires_host_upmix: bool,
    pub lfe_dropped: bool,
    pub height_dropped: bool,
    pub warnings_zh: Vec<String>,
    pub conversion_matrix: Option<ChannelConversionMatrix>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiationReport {
    pub plugin_id: String,
    pub results: BTreeMap<(BusDirection, u32), NegotiatedBusResult>,
    pub dropped_speakers: BTreeSet<SpeakerBit>,
    pub asymmetric_io_applied: bool,
    pub audit_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpeakerSpecError {
    EmptyPluginId,
    EmptyBusName {
        bus_index: u32,
    },
    EmptySupportedArrangements {
        bus_index: u32,
        bus_name: String,
    },
    PreferredNotSupported {
        bus_index: u32,
        bus_name: String,
    },
    BusDirectionMismatch {
        bus_index: u32,
        bus_name: String,
    },
    UnknownSpeakerBits {
        mask: u64,
    },
    InvalidGain {
        field: String,
    },
    MissingRequiredBus {
        direction: BusDirection,
        bus_index: u32,
    },
    BusNegotiationRejected {
        direction: BusDirection,
        bus_index: u32,
        requested: &'static str,
    },
    AsymmetricIoForbidden {
        input_layout: &'static str,
        output_layout: &'static str,
    },
    UnsupportedConversion {
        source: &'static str,
        target: &'static str,
    },
    ChannelCountMismatch {
        role: &'static str,
        expected: usize,
        actual: usize,
    },
    NonFiniteSample,
}

impl fmt::Display for SpeakerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::EmptyBusName { bus_index } => {
                write!(f, "总线 {bus_index} 名称不能为空")
            }
            Self::EmptySupportedArrangements {
                bus_index,
                bus_name,
            } => {
                write!(
                    f,
                    "总线 {bus_index}（{bus_name}）未声明任何支持的扬声器布局"
                )
            }
            Self::PreferredNotSupported {
                bus_index,
                bus_name,
            } => {
                write!(f, "总线 {bus_index}（{bus_name}）的首选布局不在支持列表中")
            }
            Self::BusDirectionMismatch {
                bus_index,
                bus_name,
            } => {
                write!(
                    f,
                    "总线 {bus_index}（{bus_name}）的索引或方向与声明表不一致"
                )
            }
            Self::UnknownSpeakerBits { mask } => {
                write!(f, "扬声器布局掩码 0x{mask:x} 包含未定义的声道位")
            }
            Self::InvalidGain { field } => {
                write!(f, "{field} 必须是 0.0 到 2.0 之间的有限数值")
            }
            Self::MissingRequiredBus {
                direction,
                bus_index,
            } => {
                let dir_zh = match direction {
                    BusDirection::Input => "输入",
                    BusDirection::Output => "输出",
                };
                write!(f, "插件缺少必需的{dir_zh}总线 {bus_index}")
            }
            Self::BusNegotiationRejected {
                direction,
                bus_index,
                requested,
            } => {
                let dir_zh = match direction {
                    BusDirection::Input => "输入",
                    BusDirection::Output => "输出",
                };
                write!(
                    f,
                    "{dir_zh}总线 {bus_index} 协商失败：不支持布局「{requested}」且无法回退"
                )
            }
            Self::AsymmetricIoForbidden {
                input_layout,
                output_layout,
            } => {
                write!(
                    f,
                    "插件禁止非对称主总线布局：输入为「{input_layout}」，输出为「{output_layout}」"
                )
            }
            Self::UnsupportedConversion { source, target } => {
                write!(f, "不支持从「{source}」转换到「{target}」")
            }
            Self::ChannelCountMismatch {
                role,
                expected,
                actual,
            } => {
                write!(f, "{role}声道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteSample => write!(f, "音频帧包含非有限数值（NaN 或无穷大）"),
        }
    }
}

impl Error for SpeakerSpecError {}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime = 0x0000_0100_0000_01b3_u64;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn negotiate_single_bus(
    bus: &BusDescriptor,
    request: &HostBusRequest,
    policy: FallbackPolicy,
    downmix_config: &DownmixConfig,
) -> Result<NegotiatedBusResult, SpeakerSpecError> {
    if request.desired.has_unknown_bits() {
        return Err(SpeakerSpecError::UnknownSpeakerBits {
            mask: request.desired.to_mask(),
        });
    }

    let mut warnings_zh = Vec::new();
    let desired = request.desired;

    if bus.supported_arrangements.contains(&desired) {
        return Ok(NegotiatedBusResult {
            bus_index: bus.bus_index,
            direction: bus.direction,
            host_requested: desired,
            plugin_accepted: Some(desired),
            outcome: NegotiationOutcome::ExactMatch,
            requires_host_downmix: false,
            requires_host_upmix: false,
            lfe_dropped: false,
            height_dropped: false,
            warnings_zh,
            conversion_matrix: None,
        });
    }

    let allow_stereo = matches!(
        policy,
        FallbackPolicy::AllowDownmixToStereo
            | FallbackPolicy::AllowDownmixToMono
            | FallbackPolicy::AllowMonoStereoBridge
    );
    let allow_mono = matches!(
        policy,
        FallbackPolicy::AllowDownmixToMono | FallbackPolicy::AllowMonoStereoBridge
    );
    let allow_upmix = matches!(policy, FallbackPolicy::AllowMonoStereoBridge);

    if desired.channel_count() > 2
        && allow_stereo
        && bus
            .supported_arrangements
            .contains(&StandardArrangement::Stereo)
    {
        let matrix =
            ChannelConversionMatrix::build(desired, StandardArrangement::Stereo, downmix_config)?;
        let lfe_dropped = matrix.dropped_speakers.contains(&SpeakerBit::Lfe);
        let height_dropped = desired.has_height();
        warnings_zh.push(format!(
            "总线 {} 从「{}」降混回退至「立体声」",
            bus.bus_index,
            desired.display_name_zh()
        ));
        if lfe_dropped {
            warnings_zh.push(String::from("降混过程中已丢弃低频效果声道"));
        }
        if height_dropped {
            warnings_zh.push(String::from("降混过程中已将顶部声道折合至平面立体声"));
        }
        return Ok(NegotiatedBusResult {
            bus_index: bus.bus_index,
            direction: bus.direction,
            host_requested: desired,
            plugin_accepted: Some(StandardArrangement::Stereo),
            outcome: NegotiationOutcome::FallbackStereo,
            requires_host_downmix: true,
            requires_host_upmix: false,
            lfe_dropped,
            height_dropped,
            warnings_zh,
            conversion_matrix: Some(matrix),
        });
    }

    if desired.channel_count() >= 2
        && allow_mono
        && bus
            .supported_arrangements
            .contains(&StandardArrangement::Mono)
    {
        let matrix =
            ChannelConversionMatrix::build(desired, StandardArrangement::Mono, downmix_config)?;
        let lfe_dropped = matrix.dropped_speakers.contains(&SpeakerBit::Lfe);
        let height_dropped = desired.has_height();
        warnings_zh.push(format!(
            "总线 {} 从「{}」降混回退至「单声道」",
            bus.bus_index,
            desired.display_name_zh()
        ));
        if lfe_dropped {
            warnings_zh.push(String::from("降混过程中已丢弃低频效果声道"));
        }
        return Ok(NegotiatedBusResult {
            bus_index: bus.bus_index,
            direction: bus.direction,
            host_requested: desired,
            plugin_accepted: Some(StandardArrangement::Mono),
            outcome: NegotiationOutcome::FallbackMono,
            requires_host_downmix: true,
            requires_host_upmix: false,
            lfe_dropped,
            height_dropped,
            warnings_zh,
            conversion_matrix: Some(matrix),
        });
    }

    if desired == StandardArrangement::Mono
        && allow_upmix
        && bus
            .supported_arrangements
            .contains(&StandardArrangement::Stereo)
    {
        let matrix = ChannelConversionMatrix::build(
            StandardArrangement::Mono,
            StandardArrangement::Stereo,
            downmix_config,
        )?;
        warnings_zh.push(format!(
            "总线 {} 从「单声道」桥接升混至「立体声」",
            bus.bus_index
        ));
        return Ok(NegotiatedBusResult {
            bus_index: bus.bus_index,
            direction: bus.direction,
            host_requested: desired,
            plugin_accepted: Some(StandardArrangement::Stereo),
            outcome: NegotiationOutcome::FallbackUpmixMonoToStereo,
            requires_host_downmix: false,
            requires_host_upmix: true,
            lfe_dropped: false,
            height_dropped: false,
            warnings_zh,
            conversion_matrix: Some(matrix),
        });
    }

    if request.required {
        return Err(SpeakerSpecError::BusNegotiationRejected {
            direction: bus.direction,
            bus_index: bus.bus_index,
            requested: desired.display_name_zh(),
        });
    }

    warnings_zh.push(format!(
        "可选总线 {} 无法匹配「{}」，已拒绝启用",
        bus.bus_index,
        desired.display_name_zh()
    ));
    Ok(NegotiatedBusResult {
        bus_index: bus.bus_index,
        direction: bus.direction,
        host_requested: desired,
        plugin_accepted: None,
        outcome: NegotiationOutcome::Rejected,
        requires_host_downmix: false,
        requires_host_upmix: false,
        lfe_dropped: false,
        height_dropped: false,
        warnings_zh,
        conversion_matrix: None,
    })
}

pub fn negotiate_plugin_arrangements(
    spec: &PluginArrangementSpec,
    requests: &[HostBusRequest],
) -> Result<NegotiationReport, SpeakerSpecError> {
    spec.validate()?;

    let mut results = BTreeMap::new();
    let mut dropped_speakers = BTreeSet::new();

    for request in requests {
        let bus_opt = match request.direction {
            BusDirection::Input => spec.input_buses.get(&request.bus_index),
            BusDirection::Output => spec.output_buses.get(&request.bus_index),
        };
        let bus = match bus_opt {
            Some(found) => found,
            None => {
                if request.required {
                    return Err(SpeakerSpecError::MissingRequiredBus {
                        direction: request.direction,
                        bus_index: request.bus_index,
                    });
                }
                continue;
            }
        };

        let result =
            negotiate_single_bus(bus, request, spec.fallback_policy, &spec.downmix_config)?;
        if let Some(matrix) = &result.conversion_matrix {
            for speaker in &matrix.dropped_speakers {
                dropped_speakers.insert(*speaker);
            }
        }
        results.insert((request.direction, request.bus_index), result);
    }

    let main_in = results
        .get(&(BusDirection::Input, 0))
        .and_then(|res| res.plugin_accepted);
    let main_out = results
        .get(&(BusDirection::Output, 0))
        .and_then(|res| res.plugin_accepted);

    let asymmetric_io_applied = match (main_in, main_out) {
        (Some(in_layout), Some(out_layout)) if in_layout != out_layout => {
            if !spec.allow_asymmetric_io {
                return Err(SpeakerSpecError::AsymmetricIoForbidden {
                    input_layout: in_layout.display_name_zh(),
                    output_layout: out_layout.display_name_zh(),
                });
            }
            true
        }
        _ => false,
    };

    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    fnv1a_update(&mut hash, spec.plugin_id.as_bytes());
    for ((direction, bus_index), result) in &results {
        let dir_byte = match direction {
            BusDirection::Input => 1_u8,
            BusDirection::Output => 2_u8,
        };
        fnv1a_update(&mut hash, &[dir_byte]);
        fnv1a_update(&mut hash, &bus_index.to_le_bytes());
        fnv1a_update(&mut hash, &result.host_requested.to_mask().to_le_bytes());
        let accepted_mask = match result.plugin_accepted {
            Some(layout) => layout.to_mask(),
            None => 0_u64,
        };
        fnv1a_update(&mut hash, &accepted_mask.to_le_bytes());
        let outcome_byte = match result.outcome {
            NegotiationOutcome::ExactMatch => 0_u8,
            NegotiationOutcome::FallbackStereo => 1_u8,
            NegotiationOutcome::FallbackMono => 2_u8,
            NegotiationOutcome::FallbackUpmixMonoToStereo => 3_u8,
            NegotiationOutcome::Rejected => 4_u8,
        };
        fnv1a_update(&mut hash, &[outcome_byte]);
    }
    for speaker in &dropped_speakers {
        fnv1a_update(&mut hash, &speaker.mask().to_le_bytes());
    }

    Ok(NegotiationReport {
        plugin_id: spec.plugin_id.clone(),
        results,
        dropped_speakers,
        asymmetric_io_applied,
        audit_fingerprint: hash,
    })
}

#[cfg(test)]
mod tests;
