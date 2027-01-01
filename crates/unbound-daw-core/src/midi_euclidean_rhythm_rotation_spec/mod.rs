use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_STEPS: usize = 256;
const MAX_BARS: u32 = 64;
const MAX_LANES: usize = 64;
const MAX_PPQN: u32 = 9600;
const MIN_PPQN: u32 = 24;
const MAX_LCM_STEPS: u64 = 65_536;
const MAX_CUSTOM_TICKS: u32 = 38_400;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_GATE_RATIO: f64 = 0.05;
const MAX_GATE_RATIO: f64 = 1.0;
const MIN_SWING_AMOUNT: f64 = 0.0;
const MAX_SWING_AMOUNT: f64 = 0.5;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EuclideanRhythmError {
    ZeroSteps,
    StepsOutOfRange { steps: usize, max: usize },
    PulsesExceedSteps { pulses: usize, steps: usize },
    EmptyPattern,
    PatternLengthMismatch { left: usize, right: usize },
    PpqnOutOfRange { ppqn: u32, min: u32, max: u32 },
    CustomTicksOutOfRange { ticks: u32, max: u32 },
    BarsOutOfRange { bars: u32, max: u32 },
    MidiNoteOutOfRange { note: u8 },
    MidiChannelOutOfRange { channel: u8 },
    MidiVelocityOutOfRange { field: &'static str, velocity: u8 },
    GateRatioInvalid,
    SwingAmountInvalid,
    CustomAccentEmpty,
    CustomAccentVelocityOutOfRange { index: usize, velocity: u8 },
    EmptyLaneCollection,
    DuplicateLaneId { lane_id: u32 },
    LaneNotFound { lane_id: u32 },
    LaneLimitExceeded { max: usize },
    LcmOverflow { max: u64 },
    TickArithmeticOverflow,
    StepIndexOutOfRange { index: usize, len: usize },
    MeterGroupZero,
}

impl EuclideanRhythmError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroSteps => "欧几里得节奏步数必须大于 0".to_string(),
            Self::StepsOutOfRange { steps, max } => {
                format!("欧几里得节奏步数超出允许范围：当前为 {steps}，上限为 {max}")
            }
            Self::PulsesExceedSteps { pulses, steps } => {
                format!("脉冲数量超出总步数：脉冲 {pulses}，总步数 {steps}")
            }
            Self::EmptyPattern => "节奏型不能为空".to_string(),
            Self::PatternLengthMismatch { left, right } => {
                format!("两条节奏型长度不一致：左侧 {left} 步，右侧 {right} 步")
            }
            Self::PpqnOutOfRange { ppqn, min, max } => {
                format!("每四分音符刻度数超出范围：当前 {ppqn}，允许 {min}..={max}")
            }
            Self::CustomTicksOutOfRange { ticks, max } => {
                format!("自定义步长刻度数无效：当前 {ticks}，允许 1..={max}")
            }
            Self::BarsOutOfRange { bars, max } => {
                format!("渲染小节数超出范围：当前 {bars}，允许 1..={max}")
            }
            Self::MidiNoteOutOfRange { note } => {
                format!("MIDI 音高编号超出范围：当前 {note}，允许 0..={MAX_MIDI_VALUE}")
            }
            Self::MidiChannelOutOfRange { channel } => {
                format!("MIDI 通道编号超出范围：当前 {channel}，允许 0..={MAX_MIDI_CHANNEL}")
            }
            Self::MidiVelocityOutOfRange { field, velocity } => {
                format!("{field}力度超出范围：当前 {velocity}，允许 1..={MAX_MIDI_VALUE}")
            }
            Self::GateRatioInvalid => {
                format!("门限时长比例必须为有限数值且位于 {MIN_GATE_RATIO}..={MAX_GATE_RATIO} 区间")
            }
            Self::SwingAmountInvalid => {
                format!(
                    "摇摆偏移比例必须为有限数值且位于 {MIN_SWING_AMOUNT}..={MAX_SWING_AMOUNT} 区间"
                )
            }
            Self::CustomAccentEmpty => "自定义重音力度列表不能为空".to_string(),
            Self::CustomAccentVelocityOutOfRange { index, velocity } => {
                format!(
                    "自定义重音力度第 {index} 项无效：当前 {velocity}，允许 1..={MAX_MIDI_VALUE}"
                )
            }
            Self::EmptyLaneCollection => "多轨道节奏计划不能为空".to_string(),
            Self::DuplicateLaneId { lane_id } => {
                format!("轨道编号重复：{lane_id}")
            }
            Self::LaneNotFound { lane_id } => {
                format!("未找到指定轨道编号：{lane_id}")
            }
            Self::LaneLimitExceeded { max } => {
                format!("多轨道数量超出上限：{max}")
            }
            Self::LcmOverflow { max } => {
                format!("多米制最小公倍数周期超出上限：{max} 步")
            }
            Self::TickArithmeticOverflow => "MIDI 刻度计算发生整数溢出".to_string(),
            Self::StepIndexOutOfRange { index, len } => {
                format!("步序号越界：索引 {index}，总长度 {len}")
            }
            Self::MeterGroupZero => "节拍分组大小必须大于 0".to_string(),
        }
    }
}

impl fmt::Display for EuclideanRhythmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for EuclideanRhythmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RotationDirection {
    Forward,
    Backward,
}

impl RotationDirection {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Forward => "正向右旋",
            Self::Backward => "反向左旋",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepGridResolution {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
    CustomTicks(u32),
}

impl StepGridResolution {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
            Self::CustomTicks(_) => "自定义刻度",
        }
    }

    pub fn ticks_per_step(&self, ppqn: u32) -> Result<u32, EuclideanRhythmError> {
        validate_ppqn(ppqn)?;
        let ticks = match *self {
            Self::Quarter => ppqn,
            Self::Eighth => (ppqn / 2).max(1),
            Self::Sixteenth => (ppqn / 4).max(1),
            Self::ThirtySecond => (ppqn / 8).max(1),
            Self::EighthTriplet => ((ppqn.saturating_mul(2)) / 3).max(1),
            Self::SixteenthTriplet => (ppqn / 3).max(1),
            Self::CustomTicks(val) => {
                if val == 0 || val > MAX_CUSTOM_TICKS {
                    return Err(EuclideanRhythmError::CustomTicksOutOfRange {
                        ticks: val,
                        max: MAX_CUSTOM_TICKS,
                    });
                }
                val
            }
        };
        Ok(ticks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccentMode {
    Uniform,
    DownbeatBoost,
    EvenPulseBoost,
    IntervalWeighted,
    CustomPattern(Vec<u8>),
}

impl AccentMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Uniform => "均衡力度",
            Self::DownbeatBoost => "首拍重音",
            Self::EvenPulseBoost => "偶数脉冲重音",
            Self::IntervalWeighted => "长时值加权",
            Self::CustomPattern(_) => "自定义重音序列",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EuclideanPreset {
    Tresillo,
    Cinquillo,
    RumbaClave,
    BossaNova,
    Aksak9,
    Gahu,
    Bendir,
    WestAfricanBell,
    FumeFume,
    Baka,
}

impl EuclideanPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Tresillo => "特雷西约 3/8",
            Self::Cinquillo => "辛基约 5/8",
            Self::RumbaClave => "伦巴克拉维 5/16",
            Self::BossaNova => "波萨诺瓦 5/16",
            Self::Aksak9 => "阿克萨克 4/9",
            Self::Gahu => "加胡铃 5/12",
            Self::Bendir => "班迪尔鼓 7/8",
            Self::WestAfricanBell => "西非铃节奏 7/12",
            Self::FumeFume => "富梅舞 7/16",
            Self::Baka => "巴卡复节奏 11/24",
        }
    }

    pub fn spec(&self) -> (usize, usize, i64) {
        match self {
            Self::Tresillo => (8, 3, 0),
            Self::Cinquillo => (8, 5, 0),
            Self::RumbaClave => (16, 5, 1),
            Self::BossaNova => (16, 5, 3),
            Self::Aksak9 => (9, 4, 0),
            Self::Gahu => (12, 5, 0),
            Self::Bendir => (8, 7, 0),
            Self::WestAfricanBell => (12, 7, 0),
            Self::FumeFume => (16, 7, 0),
            Self::Baka => (24, 11, 0),
        }
    }

    pub fn all() -> [Self; 10] {
        [
            Self::Tresillo,
            Self::Cinquillo,
            Self::RumbaClave,
            Self::BossaNova,
            Self::Aksak9,
            Self::Gahu,
            Self::Bendir,
            Self::WestAfricanBell,
            Self::FumeFume,
            Self::Baka,
        ]
    }

    pub fn build_pattern(&self) -> Result<EuclideanPattern, EuclideanRhythmError> {
        let (steps, pulses, rotation) = self.spec();
        EuclideanPattern::with_rotation(steps, pulses, rotation)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanPattern {
    steps: usize,
    pulses: usize,
    rotation: usize,
    bits: Vec<bool>,
}

impl EuclideanPattern {
    pub fn from_bjorklund(steps: usize, pulses: usize) -> Result<Self, EuclideanRhythmError> {
        let bits = bjorklund_bits(steps, pulses)?;
        Ok(Self {
            steps,
            pulses,
            rotation: 0,
            bits,
        })
    }

    pub fn with_rotation(
        steps: usize,
        pulses: usize,
        rotation: i64,
    ) -> Result<Self, EuclideanRhythmError> {
        let base = Self::from_bjorklund(steps, pulses)?;
        Ok(base.rotated_signed(rotation))
    }

    pub fn from_bits(bits: Vec<bool>) -> Result<Self, EuclideanRhythmError> {
        if bits.is_empty() {
            return Err(EuclideanRhythmError::EmptyPattern);
        }
        if bits.len() > MAX_STEPS {
            return Err(EuclideanRhythmError::StepsOutOfRange {
                steps: bits.len(),
                max: MAX_STEPS,
            });
        }
        let pulses = bits.iter().filter(|&&b| b).count();
        Ok(Self {
            steps: bits.len(),
            pulses,
            rotation: 0,
            bits,
        })
    }

    pub fn steps(&self) -> usize {
        self.steps
    }

    pub fn pulses(&self) -> usize {
        self.pulses
    }

    pub fn rotation(&self) -> usize {
        self.rotation
    }

    pub fn bits(&self) -> &[bool] {
        &self.bits
    }

    pub fn is_pulse(&self, step_index: usize) -> Result<bool, EuclideanRhythmError> {
        self.bits
            .get(step_index)
            .copied()
            .ok_or(EuclideanRhythmError::StepIndexOutOfRange {
                index: step_index,
                len: self.steps,
            })
    }

    pub fn density(&self) -> f64 {
        if self.steps == 0 {
            0.0
        } else {
            self.pulses as f64 / self.steps as f64
        }
    }

    pub fn rotated_signed(&self, offset: i64) -> Self {
        let len = self.steps as i64;
        let shift = if len <= 0 {
            0usize
        } else {
            offset.rem_euclid(len) as usize
        };
        let rotated_bits = rotate_vec_right(&self.bits, shift);
        let total_rotation = (self.rotation + shift) % self.steps;
        Self {
            steps: self.steps,
            pulses: self.pulses,
            rotation: total_rotation,
            bits: rotated_bits,
        }
    }

    pub fn rotated_in_direction(&self, direction: RotationDirection, amount: usize) -> Self {
        let len = self.steps;
        let normalized = if len == 0 { 0 } else { amount % len };
        let signed = match direction {
            RotationDirection::Forward => normalized as i64,
            RotationDirection::Backward => -(normalized as i64),
        };
        self.rotated_signed(signed)
    }

    pub fn complement(&self) -> Self {
        let bits: Vec<bool> = self.bits.iter().map(|&b| !b).collect();
        let pulses = bits.iter().filter(|&&b| b).count();
        Self {
            steps: self.steps,
            pulses,
            rotation: self.rotation,
            bits,
        }
    }

    pub fn retrograde(&self) -> Self {
        let mut bits = self.bits.clone();
        bits.reverse();
        Self {
            steps: self.steps,
            pulses: self.pulses,
            rotation: 0,
            bits,
        }
    }

    pub fn pulse_positions(&self) -> Vec<usize> {
        self.bits
            .iter()
            .enumerate()
            .filter_map(|(idx, &active)| if active { Some(idx) } else { None })
            .collect()
    }

    pub fn inter_onset_intervals(&self) -> Vec<usize> {
        let positions = self.pulse_positions();
        if positions.is_empty() {
            return Vec::new();
        }
        let mut intervals = Vec::with_capacity(positions.len());
        for i in 0..positions.len() {
            let current = positions[i];
            let next = if i + 1 < positions.len() {
                positions[i + 1]
            } else {
                positions[0] + self.steps
            };
            intervals.push(next - current);
        }
        intervals
    }

    pub fn is_palindromic(&self) -> bool {
        let len = self.bits.len();
        for i in 0..(len / 2) {
            if self.bits[i] != self.bits[len - 1 - i] {
                return false;
            }
        }
        true
    }

    pub fn find_symmetry_axes(&self) -> Vec<usize> {
        let mut axes = Vec::new();
        for shift in 0..self.steps {
            let candidate = rotate_vec_left(&self.bits, shift);
            let mut edge_symmetric = true;
            for i in 0..(self.steps / 2) {
                if candidate[i] != candidate[self.steps - 1 - i] {
                    edge_symmetric = false;
                    break;
                }
            }
            let mut vertex_symmetric = true;
            for i in 1..=(self.steps / 2) {
                let left = (self.steps - i) % self.steps;
                let right = i % self.steps;
                if candidate[left] != candidate[right] {
                    vertex_symmetric = false;
                    break;
                }
            }
            if vertex_symmetric || edge_symmetric {
                axes.push(shift);
            }
        }
        axes
    }

    pub fn canonical_rotation(&self) -> (Self, usize) {
        let mut best_bits = self.bits.clone();
        let mut best_shift = 0usize;
        for shift in 1..self.steps {
            let candidate = rotate_vec_right(&self.bits, shift);
            if candidate < best_bits {
                best_bits = candidate;
                best_shift = shift;
            }
        }
        let pattern = Self {
            steps: self.steps,
            pulses: self.pulses,
            rotation: (self.rotation + best_shift) % self.steps,
            bits: best_bits,
        };
        (pattern, best_shift)
    }

    pub fn are_rotationally_equivalent(&self, other: &Self) -> Result<bool, EuclideanRhythmError> {
        if self.steps != other.steps {
            return Err(EuclideanRhythmError::PatternLengthMismatch {
                left: self.steps,
                right: other.steps,
            });
        }
        if self.pulses != other.pulses {
            return Ok(false);
        }
        let (left_canon, _) = self.canonical_rotation();
        let (right_canon, _) = other.canonical_rotation();
        Ok(left_canon.bits == right_canon.bits)
    }

    pub fn find_rotation_offset(
        &self,
        target: &Self,
    ) -> Result<Option<usize>, EuclideanRhythmError> {
        if self.steps != target.steps {
            return Err(EuclideanRhythmError::PatternLengthMismatch {
                left: self.steps,
                right: target.steps,
            });
        }
        if self.pulses != target.pulses {
            return Ok(None);
        }
        for shift in 0..self.steps {
            if rotate_vec_right(&self.bits, shift) == target.bits {
                return Ok(Some(shift));
            }
        }
        Ok(None)
    }

    pub fn syncopation_score(&self, meter_group: usize) -> Result<u32, EuclideanRhythmError> {
        if meter_group == 0 {
            return Err(EuclideanRhythmError::MeterGroupZero);
        }
        let mut score = 0u32;
        for (idx, &active) in self.bits.iter().enumerate() {
            if !active {
                continue;
            }
            let pos_in_group = idx % meter_group;
            if pos_in_group == 0 {
                continue;
            }
            let prev_idx = if idx == 0 { self.steps - 1 } else { idx - 1 };
            let next_idx = (idx + 1) % self.steps;
            let next_is_strong = next_idx % meter_group == 0;
            if next_is_strong && !self.bits[next_idx] {
                score = score.saturating_add(2);
            } else if !self.bits[prev_idx] {
                score = score.saturating_add(1);
            }
        }
        Ok(score)
    }

    pub fn format_symbols(&self) -> String {
        let mut out = String::with_capacity(self.steps);
        for &active in &self.bits {
            if active {
                out.push('x');
            } else {
                out.push('.');
            }
        }
        out
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "欧几里得节奏 E({}, {}) 相位 {} 密度 {:.1}% [{}]",
            self.pulses,
            self.steps,
            self.rotation,
            self.density() * 100.0,
            self.format_symbols()
        )
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.steps as u64);
        hash = fnv1a_update_u64(hash, self.pulses as u64);
        hash = fnv1a_update_u64(hash, self.rotation as u64);
        for &active in &self.bits {
            hash = fnv1a_update_byte(hash, u8::from(active));
        }
        hash
    }
}

pub fn bjorklund_bits(steps: usize, pulses: usize) -> Result<Vec<bool>, EuclideanRhythmError> {
    if steps == 0 {
        return Err(EuclideanRhythmError::ZeroSteps);
    }
    if steps > MAX_STEPS {
        return Err(EuclideanRhythmError::StepsOutOfRange {
            steps,
            max: MAX_STEPS,
        });
    }
    if pulses > steps {
        return Err(EuclideanRhythmError::PulsesExceedSteps { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    if pulses == steps {
        return Ok(vec![true; steps]);
    }

    let mut pattern: Vec<Vec<bool>> = Vec::with_capacity(steps);
    for _ in 0..pulses {
        pattern.push(vec![true]);
    }
    let mut remainder: Vec<Vec<bool>> = Vec::with_capacity(steps - pulses);
    for _ in 0..(steps - pulses) {
        remainder.push(vec![false]);
    }

    while remainder.len() > 1 {
        let min_len = pattern.len().min(remainder.len());
        let mut next_pattern: Vec<Vec<bool>> = Vec::with_capacity(min_len);
        let mut leftover_pattern: Vec<Vec<bool>> = Vec::new();
        let mut leftover_remainder: Vec<Vec<bool>> = Vec::new();

        for i in 0..min_len {
            let mut combined = pattern[i].clone();
            combined.extend_from_slice(&remainder[i]);
            next_pattern.push(combined);
        }
        if pattern.len() > min_len {
            leftover_pattern.extend_from_slice(&pattern[min_len..]);
        }
        if remainder.len() > min_len {
            leftover_remainder.extend_from_slice(&remainder[min_len..]);
        }

        if !leftover_pattern.is_empty() {
            pattern = next_pattern;
            remainder = leftover_pattern;
        } else {
            pattern = next_pattern;
            remainder = leftover_remainder;
        }
    }

    let mut out = Vec::with_capacity(steps);
    for chunk in pattern {
        out.extend(chunk);
    }
    for chunk in remainder {
        out.extend(chunk);
    }
    Ok(out)
}

pub fn bresenham_bits(steps: usize, pulses: usize) -> Result<Vec<bool>, EuclideanRhythmError> {
    if steps == 0 {
        return Err(EuclideanRhythmError::ZeroSteps);
    }
    if steps > MAX_STEPS {
        return Err(EuclideanRhythmError::StepsOutOfRange {
            steps,
            max: MAX_STEPS,
        });
    }
    if pulses > steps {
        return Err(EuclideanRhythmError::PulsesExceedSteps { pulses, steps });
    }
    if pulses == 0 {
        return Ok(vec![false; steps]);
    }
    let mut out = Vec::with_capacity(steps);
    let mut prev = (pulses * steps).saturating_sub(pulses) / steps;
    for i in 0..steps {
        let current = ((i + 1) * pulses) / steps;
        let hit = if i == 0 { true } else { current != prev };
        out.push(hit);
        prev = current;
    }
    let current_count = out.iter().filter(|&&b| b).count();
    if current_count != pulses {
        return bjorklund_bits(steps, pulses);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiRenderSpec {
    pub ppqn: u32,
    pub resolution: StepGridResolution,
    pub note: u8,
    pub channel: u8,
    pub base_velocity: u8,
    pub accent_velocity: u8,
    pub gate_ratio: f64,
    pub swing_amount: f64,
    pub bars: u32,
    pub accent_mode: AccentMode,
}

impl Default for MidiRenderSpec {
    fn default() -> Self {
        Self {
            ppqn: 480,
            resolution: StepGridResolution::Sixteenth,
            note: 36,
            channel: 9,
            base_velocity: 92,
            accent_velocity: 118,
            gate_ratio: 0.75,
            swing_amount: 0.0,
            bars: 1,
            accent_mode: AccentMode::DownbeatBoost,
        }
    }
}

impl MidiRenderSpec {
    pub fn validate(&self) -> Result<(), EuclideanRhythmError> {
        validate_ppqn(self.ppqn)?;
        let _ = self.resolution.ticks_per_step(self.ppqn)?;
        if self.note > MAX_MIDI_VALUE {
            return Err(EuclideanRhythmError::MidiNoteOutOfRange { note: self.note });
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(EuclideanRhythmError::MidiChannelOutOfRange {
                channel: self.channel,
            });
        }
        if self.base_velocity == 0 || self.base_velocity > MAX_MIDI_VALUE {
            return Err(EuclideanRhythmError::MidiVelocityOutOfRange {
                field: "基础",
                velocity: self.base_velocity,
            });
        }
        if self.accent_velocity == 0 || self.accent_velocity > MAX_MIDI_VALUE {
            return Err(EuclideanRhythmError::MidiVelocityOutOfRange {
                field: "重音",
                velocity: self.accent_velocity,
            });
        }
        if !self.gate_ratio.is_finite()
            || self.gate_ratio < MIN_GATE_RATIO
            || self.gate_ratio > MAX_GATE_RATIO
        {
            return Err(EuclideanRhythmError::GateRatioInvalid);
        }
        if !self.swing_amount.is_finite()
            || self.swing_amount < MIN_SWING_AMOUNT
            || self.swing_amount > MAX_SWING_AMOUNT
        {
            return Err(EuclideanRhythmError::SwingAmountInvalid);
        }
        if self.bars == 0 || self.bars > MAX_BARS {
            return Err(EuclideanRhythmError::BarsOutOfRange {
                bars: self.bars,
                max: MAX_BARS,
            });
        }
        if let AccentMode::CustomPattern(values) = &self.accent_mode {
            if values.is_empty() {
                return Err(EuclideanRhythmError::CustomAccentEmpty);
            }
            for (index, &velocity) in values.iter().enumerate() {
                if velocity == 0 || velocity > MAX_MIDI_VALUE {
                    return Err(EuclideanRhythmError::CustomAccentVelocityOutOfRange {
                        index,
                        velocity,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EuclideanMidiNote {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub note: u8,
    pub channel: u8,
    pub velocity: u8,
    pub bar_index: u32,
    pub step_index: usize,
    pub pulse_ordinal: usize,
    pub is_accented: bool,
}

pub fn render_midi_notes(
    pattern: &EuclideanPattern,
    spec: &MidiRenderSpec,
) -> Result<Vec<EuclideanMidiNote>, EuclideanRhythmError> {
    spec.validate()?;
    let step_ticks = spec.resolution.ticks_per_step(spec.ppqn)? as u64;
    let bar_ticks = (pattern.steps() as u64)
        .checked_mul(step_ticks)
        .ok_or(EuclideanRhythmError::TickArithmeticOverflow)?;
    let raw_duration = ((step_ticks as f64) * spec.gate_ratio).round() as u64;
    let duration_ticks = raw_duration.clamp(1, step_ticks);
    let swing_ticks = ((step_ticks as f64) * spec.swing_amount).round() as u64;
    let intervals = pattern.inter_onset_intervals();
    let max_interval = intervals.iter().copied().max().unwrap_or(1);

    let mut notes = Vec::new();
    for bar_index in 0..spec.bars {
        let bar_start = (bar_index as u64)
            .checked_mul(bar_ticks)
            .ok_or(EuclideanRhythmError::TickArithmeticOverflow)?;
        let mut pulse_ordinal = 0usize;
        for (step_index, &active) in pattern.bits().iter().enumerate() {
            if !active {
                continue;
            }
            let base_offset = (step_index as u64)
                .checked_mul(step_ticks)
                .ok_or(EuclideanRhythmError::TickArithmeticOverflow)?;
            let swing_offset = if step_index % 2 == 1 { swing_ticks } else { 0 };
            let start_tick = bar_start
                .checked_add(base_offset)
                .and_then(|v| v.checked_add(swing_offset))
                .ok_or(EuclideanRhythmError::TickArithmeticOverflow)?;

            let (velocity, is_accented) = resolve_velocity(
                spec,
                step_index,
                pulse_ordinal,
                intervals.get(pulse_ordinal).copied().unwrap_or(1),
                max_interval,
            );

            notes.push(EuclideanMidiNote {
                start_tick,
                duration_ticks,
                note: spec.note,
                channel: spec.channel,
                velocity,
                bar_index,
                step_index,
                pulse_ordinal,
                is_accented,
            });
            pulse_ordinal += 1;
        }
    }
    Ok(notes)
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclideanLaneSpec {
    pub lane_id: u32,
    pub label_zh: String,
    pub pattern: EuclideanPattern,
    pub render: MidiRenderSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymetricStepSnapshot {
    pub global_step: u64,
    pub active_lanes: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EuclideanKitPlan {
    lanes: BTreeMap<u32, EuclideanLaneSpec>,
}

impl Default for EuclideanKitPlan {
    fn default() -> Self {
        Self::new()
    }
}

impl EuclideanKitPlan {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.lanes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    pub fn add_lane(&mut self, lane: EuclideanLaneSpec) -> Result<(), EuclideanRhythmError> {
        if self.lanes.len() >= MAX_LANES {
            return Err(EuclideanRhythmError::LaneLimitExceeded { max: MAX_LANES });
        }
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(EuclideanRhythmError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        lane.render.validate()?;
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn remove_lane(&mut self, lane_id: u32) -> Result<EuclideanLaneSpec, EuclideanRhythmError> {
        self.lanes
            .remove(&lane_id)
            .ok_or(EuclideanRhythmError::LaneNotFound { lane_id })
    }

    pub fn get_lane(&self, lane_id: u32) -> Result<&EuclideanLaneSpec, EuclideanRhythmError> {
        self.lanes
            .get(&lane_id)
            .ok_or(EuclideanRhythmError::LaneNotFound { lane_id })
    }

    pub fn rotate_lane(
        &mut self,
        lane_id: u32,
        offset: i64,
    ) -> Result<&EuclideanLaneSpec, EuclideanRhythmError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(EuclideanRhythmError::LaneNotFound { lane_id })?;
        lane.pattern = lane.pattern.rotated_signed(offset);
        Ok(lane)
    }

    pub fn compute_polymetric_lcm_steps(&self) -> Result<u64, EuclideanRhythmError> {
        if self.lanes.is_empty() {
            return Err(EuclideanRhythmError::EmptyLaneCollection);
        }
        let mut current = 1u64;
        for lane in self.lanes.values() {
            let step_len = lane.pattern.steps() as u64;
            current = checked_lcm(current, step_len, MAX_LCM_STEPS)?;
        }
        Ok(current)
    }

    pub fn snapshot_at_step(
        &self,
        global_step: u64,
    ) -> Result<PolymetricStepSnapshot, EuclideanRhythmError> {
        if self.lanes.is_empty() {
            return Err(EuclideanRhythmError::EmptyLaneCollection);
        }
        let mut active_lanes = BTreeSet::new();
        for (&lane_id, lane) in &self.lanes {
            let local_index = (global_step % lane.pattern.steps() as u64) as usize;
            if lane.pattern.is_pulse(local_index)? {
                active_lanes.insert(lane_id);
            }
        }
        Ok(PolymetricStepSnapshot {
            global_step,
            active_lanes,
        })
    }

    pub fn render_all_sorted(&self) -> Result<Vec<(u32, EuclideanMidiNote)>, EuclideanRhythmError> {
        if self.lanes.is_empty() {
            return Err(EuclideanRhythmError::EmptyLaneCollection);
        }
        let mut combined = Vec::new();
        for (&lane_id, lane) in &self.lanes {
            let notes = render_midi_notes(&lane.pattern, &lane.render)?;
            for note in notes {
                combined.push((lane_id, note));
            }
        }
        combined.sort_by_key(|(lane_id, note)| (note.start_tick, *lane_id, note.note));
        Ok(combined)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.lanes.len() as u64);
        for (&lane_id, lane) in &self.lanes {
            hash = fnv1a_update_u64(hash, lane_id as u64);
            hash = fnv1a_update_u64(hash, lane.pattern.digest_fnv1a64());
            hash = fnv1a_update_byte(hash, lane.render.note);
            hash = fnv1a_update_byte(hash, lane.render.channel);
            hash = fnv1a_update_byte(hash, lane.render.base_velocity);
            hash = fnv1a_update_byte(hash, lane.render.accent_velocity);
            hash = fnv1a_update_u64(hash, lane.render.bars as u64);
            for &b in lane.label_zh.as_bytes() {
                hash = fnv1a_update_byte(hash, b);
            }
        }
        hash
    }
}

fn validate_ppqn(ppqn: u32) -> Result<(), EuclideanRhythmError> {
    if ppqn < MIN_PPQN || ppqn > MAX_PPQN {
        return Err(EuclideanRhythmError::PpqnOutOfRange {
            ppqn,
            min: MIN_PPQN,
            max: MAX_PPQN,
        });
    }
    Ok(())
}

fn resolve_velocity(
    spec: &MidiRenderSpec,
    step_index: usize,
    pulse_ordinal: usize,
    interval: usize,
    max_interval: usize,
) -> (u8, bool) {
    match &spec.accent_mode {
        AccentMode::Uniform => (spec.base_velocity, false),
        AccentMode::DownbeatBoost => {
            if step_index == 0 {
                (spec.accent_velocity, true)
            } else {
                (spec.base_velocity, false)
            }
        }
        AccentMode::EvenPulseBoost => {
            if pulse_ordinal % 2 == 0 {
                (spec.accent_velocity, true)
            } else {
                (spec.base_velocity, false)
            }
        }
        AccentMode::IntervalWeighted => {
            if interval == max_interval && max_interval > 1 {
                (spec.accent_velocity, true)
            } else {
                (spec.base_velocity, false)
            }
        }
        AccentMode::CustomPattern(values) => {
            let velocity = values[pulse_ordinal % values.len()];
            (velocity, velocity >= spec.accent_velocity)
        }
    }
}

fn rotate_vec_right(input: &[bool], shift: usize) -> Vec<bool> {
    let len = input.len();
    if len == 0 {
        return Vec::new();
    }
    let normalized = shift % len;
    let mut out = vec![false; len];
    for (idx, &value) in input.iter().enumerate() {
        let dest = (idx + normalized) % len;
        out[dest] = value;
    }
    out
}

fn rotate_vec_left(input: &[bool], shift: usize) -> Vec<bool> {
    let len = input.len();
    if len == 0 {
        return Vec::new();
    }
    let normalized = shift % len;
    rotate_vec_right(input, (len - normalized) % len)
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn checked_lcm(a: u64, b: u64, max: u64) -> Result<u64, EuclideanRhythmError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let divisor = gcd(a, b);
    let scaled = a / divisor;
    let result = scaled
        .checked_mul(b)
        .ok_or(EuclideanRhythmError::LcmOverflow { max })?;
    if result > max {
        return Err(EuclideanRhythmError::LcmOverflow { max });
    }
    Ok(result)
}

fn fnv1a_update_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for &byte in &value.to_le_bytes() {
        hash = fnv1a_update_byte(hash, byte);
    }
    hash
}

#[cfg(test)]
mod tests;
