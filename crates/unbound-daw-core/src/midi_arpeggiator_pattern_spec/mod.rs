use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const SPEC_PPQ: u64 = 960;
pub const SPEC_SCHEMA_VERSION: u32 = 1;
pub const MAX_ARP_STEPS: u8 = 64;
pub const MAX_INPUT_NOTES: usize = 32;
pub const MAX_OCTAVE_SPAN: u8 = 4;
pub const MIN_GATE_PERCENT: u16 = 5;
pub const MAX_GATE_PERCENT: u16 = 200;
pub const MIN_SWING_PERCENT: u16 = 50;
pub const MAX_SWING_PERCENT: u16 = 75;
pub const MAX_RATCHETS_PER_HIT: u8 = 8;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MAX_LEGACY_PPQ: u32 = 9600;
pub const DEFAULT_VELOCITY: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpeggiatorSpecError {
    EmptyInputNotes,
    TooManyInputNotes {
        count: usize,
        limit: usize,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidStepCount {
        steps: u8,
        limit: u8,
    },
    InvalidPulseCount {
        pulses: u8,
        steps: u8,
    },
    InvalidOctaveSpan {
        octaves: u8,
        limit: u8,
    },
    InvalidGatePercent {
        gate_percent: u16,
        min: u16,
        max: u16,
    },
    InvalidSwingPercent {
        swing_percent: u16,
        min: u16,
        max: u16,
    },
    InvalidRatchetCount {
        ratchets: u8,
        limit: u8,
    },
    InvalidSourcePpq {
        source_ppq: u32,
    },
    ScaleMaskEmpty,
    TickOverflow,
}

impl fmt::Display for ArpeggiatorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInputNotes => write!(f, "输入音符集合不能为空"),
            Self::TooManyInputNotes { count, limit } => {
                write!(f, "输入音符数量超出上限：{count}（最大允许 {limit}）")
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "无效的 MIDI 音高：{pitch}（有效范围 0..=127）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的力度值：{velocity}（有效范围 1..=127）")
            }
            Self::InvalidStepCount { steps, limit } => {
                write!(f, "无效的步数：{steps}（有效范围 1..={limit}）")
            }
            Self::InvalidPulseCount { pulses, steps } => {
                write!(f, "无效的触发脉冲数：{pulses}（必须位于 0..={steps}）")
            }
            Self::InvalidOctaveSpan { octaves, limit } => {
                write!(f, "无效的八度跨度：{octaves}（有效范围 1..={limit}）")
            }
            Self::InvalidGatePercent {
                gate_percent,
                min,
                max,
            } => {
                write!(
                    f,
                    "无效的门限比例：{gate_percent}%（有效范围 {min}%..={max}%）"
                )
            }
            Self::InvalidSwingPercent {
                swing_percent,
                min,
                max,
            } => {
                write!(
                    f,
                    "无效的摇摆比例：{swing_percent}%（有效范围 {min}%..={max}%）"
                )
            }
            Self::InvalidRatchetCount { ratchets, limit } => {
                write!(f, "无效的连击细分次数：{ratchets}（有效范围 1..={limit}）")
            }
            Self::InvalidSourcePpq { source_ppq } => {
                write!(f, "不支持的历史时间基准 PPQ：{source_ppq}")
            }
            Self::ScaleMaskEmpty => write!(f, "音阶掩码不能为空，至少需要包含一个有效音级"),
            Self::TickOverflow => write!(f, "时间刻度计算发生整数溢出"),
        }
    }
}

impl Error for ArpeggiatorSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpRate {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl ArpRate {
    pub const ALL: [Self; 10] = [
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
        Self::SixtyFourth,
        Self::SixtyFourthTriplet,
    ];

    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => SPEC_PPQ,
            Self::QuarterTriplet => SPEC_PPQ * 2 / 3,
            Self::Eighth => SPEC_PPQ / 2,
            Self::EighthTriplet => SPEC_PPQ / 3,
            Self::Sixteenth => SPEC_PPQ / 4,
            Self::SixteenthTriplet => SPEC_PPQ / 6,
            Self::ThirtySecond => SPEC_PPQ / 8,
            Self::ThirtySecondTriplet => SPEC_PPQ / 12,
            Self::SixtyFourth => SPEC_PPQ / 16,
            Self::SixtyFourthTriplet => SPEC_PPQ / 24,
        }
    }

    pub const fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourth => "六十四分音符",
            Self::SixtyFourthTriplet => "六十四分三连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpDirection {
    Up,
    Down,
    UpDown,
    DownUp,
    Converge,
    Diverge,
    PinkyUp,
    ThumbUp,
    OrderPlayed,
    DeterministicShuffle,
}

impl ArpDirection {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDown => "上行往返",
            Self::DownUp => "下行往返",
            Self::Converge => "向心收敛",
            Self::Diverge => "离心发散",
            Self::PinkyUp => "高音锚定上行",
            Self::ThumbUp => "低音锚定上行",
            Self::OrderPlayed => "按演奏顺序",
            Self::DeterministicShuffle => "确定性洗牌",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityAccentRule {
    Flat,
    DownbeatAccent { accent_delta: i8 },
    Alternating { even_delta: i8, odd_delta: i8 },
    RampUp { min_velocity: u8, max_velocity: u8 },
    RampDown { min_velocity: u8, max_velocity: u8 },
    EuclideanWeighted { strong_delta: i8, weak_delta: i8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleConstraint {
    pub enabled: bool,
    pub scale_mask: u16,
}

impl ScaleConstraint {
    pub const CHROMATIC: Self = Self {
        enabled: false,
        scale_mask: 0x0FFF,
    };

    pub const C_MAJOR: Self = Self {
        enabled: true,
        scale_mask: 0b1010_1101_0101,
    };

    pub const A_MINOR: Self = Self {
        enabled: true,
        scale_mask: 0b1010_1101_0101,
    };

    pub const fn is_pitch_allowed(self, pitch: u8) -> bool {
        if !self.enabled {
            return true;
        }
        let pc = pitch % 12;
        (self.scale_mask & (1_u16 << pc)) != 0
    }

    pub fn validate(self) -> Result<(), ArpeggiatorSpecError> {
        if self.enabled && (self.scale_mask & 0x0FFF) == 0 {
            return Err(ArpeggiatorSpecError::ScaleMaskEmpty);
        }
        Ok(())
    }

    pub fn snap_nearest(self, pitch: u8) -> Result<u8, ArpeggiatorSpecError> {
        if pitch > MAX_MIDI_PITCH {
            return Err(ArpeggiatorSpecError::InvalidMidiPitch { pitch });
        }
        self.validate()?;
        if !self.enabled || self.is_pitch_allowed(pitch) {
            return Ok(pitch);
        }
        for distance in 1_u8..=12 {
            let down = pitch.checked_sub(distance);
            if let Some(candidate) = down {
                if self.is_pitch_allowed(candidate) {
                    return Ok(candidate);
                }
            }
            let up = pitch.saturating_add(distance);
            if up <= MAX_MIDI_PITCH && self.is_pitch_allowed(up) {
                return Ok(up);
            }
        }
        Err(ArpeggiatorSpecError::ScaleMaskEmpty)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpInputNote {
    pub pitch: u8,
    pub velocity: u8,
    pub order_index: u16,
}

impl ArpInputNote {
    pub const fn new(pitch: u8, velocity: u8, order_index: u16) -> Self {
        Self {
            pitch,
            velocity,
            order_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EuclideanPattern {
    pub steps: u8,
    pub pulses: u8,
    pub rotation: i16,
    pub mask: u64,
}

impl EuclideanPattern {
    pub fn new(steps: u8, pulses: u8, rotation: i16) -> Result<Self, ArpeggiatorSpecError> {
        if steps == 0 || steps > MAX_ARP_STEPS {
            return Err(ArpeggiatorSpecError::InvalidStepCount {
                steps,
                limit: MAX_ARP_STEPS,
            });
        }
        if pulses > steps {
            return Err(ArpeggiatorSpecError::InvalidPulseCount { pulses, steps });
        }
        let base_steps = compute_bjorklund_steps(steps as usize, pulses as usize);
        let len = steps as usize;
        let rot = rotation.rem_euclid(steps as i16) as usize;
        let mut mask = 0_u64;
        for idx in 0..len {
            let src = (idx + len - rot) % len;
            if base_steps[src] {
                mask |= 1_u64 << idx;
            }
        }
        Ok(Self {
            steps,
            pulses,
            rotation,
            mask,
        })
    }

    pub const fn is_active_at(self, step: u8) -> bool {
        if step >= self.steps || step >= MAX_ARP_STEPS {
            return false;
        }
        (self.mask & (1_u64 << step)) != 0
    }

    pub const fn active_count(self) -> u8 {
        self.mask.count_ones() as u8
    }

    pub fn pulse_positions(self) -> Vec<u8> {
        let mut positions = Vec::with_capacity(self.pulses as usize);
        for idx in 0..self.steps {
            if self.is_active_at(idx) {
                positions.push(idx);
            }
        }
        positions
    }

    pub const fn density_permille(self) -> u16 {
        if self.steps == 0 {
            return 0;
        }
        ((self.active_count() as u32 * 1000) / self.steps as u32) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpPatternConfig {
    pub direction: ArpDirection,
    pub rate: ArpRate,
    pub octave_span: u8,
    pub gate_percent: u16,
    pub swing_percent: u16,
    pub steps: u8,
    pub pulses: u8,
    pub rotation: i16,
    pub ratchets_per_hit: u8,
    pub transpose_semitones: i8,
    pub seed: u64,
    pub velocity_rule: VelocityAccentRule,
    pub scale_constraint: ScaleConstraint,
    pub retrigger_on_cycle: bool,
}

impl ArpPatternConfig {
    pub const fn default_up_16th() -> Self {
        Self {
            direction: ArpDirection::Up,
            rate: ArpRate::Sixteenth,
            octave_span: 1,
            gate_percent: 80,
            swing_percent: 50,
            steps: 16,
            pulses: 16,
            rotation: 0,
            ratchets_per_hit: 1,
            transpose_semitones: 0,
            seed: 42,
            velocity_rule: VelocityAccentRule::Flat,
            scale_constraint: ScaleConstraint::CHROMATIC,
            retrigger_on_cycle: true,
        }
    }

    pub fn validate(&self) -> Result<(), ArpeggiatorSpecError> {
        if self.steps == 0 || self.steps > MAX_ARP_STEPS {
            return Err(ArpeggiatorSpecError::InvalidStepCount {
                steps: self.steps,
                limit: MAX_ARP_STEPS,
            });
        }
        if self.pulses > self.steps {
            return Err(ArpeggiatorSpecError::InvalidPulseCount {
                pulses: self.pulses,
                steps: self.steps,
            });
        }
        if self.octave_span == 0 || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpeggiatorSpecError::InvalidOctaveSpan {
                octaves: self.octave_span,
                limit: MAX_OCTAVE_SPAN,
            });
        }
        if self.gate_percent < MIN_GATE_PERCENT || self.gate_percent > MAX_GATE_PERCENT {
            return Err(ArpeggiatorSpecError::InvalidGatePercent {
                gate_percent: self.gate_percent,
                min: MIN_GATE_PERCENT,
                max: MAX_GATE_PERCENT,
            });
        }
        if self.swing_percent < MIN_SWING_PERCENT || self.swing_percent > MAX_SWING_PERCENT {
            return Err(ArpeggiatorSpecError::InvalidSwingPercent {
                swing_percent: self.swing_percent,
                min: MIN_SWING_PERCENT,
                max: MAX_SWING_PERCENT,
            });
        }
        if self.ratchets_per_hit == 0 || self.ratchets_per_hit > MAX_RATCHETS_PER_HIT {
            return Err(ArpeggiatorSpecError::InvalidRatchetCount {
                ratchets: self.ratchets_per_hit,
                limit: MAX_RATCHETS_PER_HIT,
            });
        }
        self.scale_constraint.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternPreset {
    ClassicTranceUp,
    EuclideanTresillo,
    BossaNovaCinquillo,
    BerlinSchoolSixteenth,
    AmbientDiverge,
}

impl PatternPreset {
    pub const ALL: [Self; 5] = [
        Self::ClassicTranceUp,
        Self::EuclideanTresillo,
        Self::BossaNovaCinquillo,
        Self::BerlinSchoolSixteenth,
        Self::AmbientDiverge,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicTranceUp => "经典迷幻上行",
            Self::EuclideanTresillo => "欧几里得三击律动",
            Self::BossaNovaCinquillo => "波萨诺瓦五击律动",
            Self::BerlinSchoolSixteenth => "柏林学派十六分脉冲",
            Self::AmbientDiverge => "环境音乐离心展开",
        }
    }

    pub const fn config(self) -> ArpPatternConfig {
        match self {
            Self::ClassicTranceUp => ArpPatternConfig {
                direction: ArpDirection::Up,
                rate: ArpRate::Sixteenth,
                octave_span: 2,
                gate_percent: 70,
                swing_percent: 50,
                steps: 16,
                pulses: 16,
                rotation: 0,
                ratchets_per_hit: 1,
                transpose_semitones: 0,
                seed: 101,
                velocity_rule: VelocityAccentRule::DownbeatAccent { accent_delta: 16 },
                scale_constraint: ScaleConstraint::CHROMATIC,
                retrigger_on_cycle: true,
            },
            Self::EuclideanTresillo => ArpPatternConfig {
                direction: ArpDirection::UpDown,
                rate: ArpRate::Eighth,
                octave_span: 1,
                gate_percent: 85,
                swing_percent: 54,
                steps: 8,
                pulses: 3,
                rotation: 0,
                ratchets_per_hit: 1,
                transpose_semitones: 0,
                seed: 202,
                velocity_rule: VelocityAccentRule::EuclideanWeighted {
                    strong_delta: 14,
                    weak_delta: -12,
                },
                scale_constraint: ScaleConstraint::CHROMATIC,
                retrigger_on_cycle: true,
            },
            Self::BossaNovaCinquillo => ArpPatternConfig {
                direction: ArpDirection::ThumbUp,
                rate: ArpRate::Eighth,
                octave_span: 1,
                gate_percent: 75,
                swing_percent: 56,
                steps: 8,
                pulses: 5,
                rotation: 0,
                ratchets_per_hit: 1,
                transpose_semitones: 0,
                seed: 303,
                velocity_rule: VelocityAccentRule::Alternating {
                    even_delta: 8,
                    odd_delta: -8,
                },
                scale_constraint: ScaleConstraint::CHROMATIC,
                retrigger_on_cycle: true,
            },
            Self::BerlinSchoolSixteenth => ArpPatternConfig {
                direction: ArpDirection::OrderPlayed,
                rate: ArpRate::Sixteenth,
                octave_span: 2,
                gate_percent: 55,
                swing_percent: 50,
                steps: 16,
                pulses: 12,
                rotation: 1,
                ratchets_per_hit: 1,
                transpose_semitones: 0,
                seed: 404,
                velocity_rule: VelocityAccentRule::RampUp {
                    min_velocity: 72,
                    max_velocity: 118,
                },
                scale_constraint: ScaleConstraint::CHROMATIC,
                retrigger_on_cycle: true,
            },
            Self::AmbientDiverge => ArpPatternConfig {
                direction: ArpDirection::Diverge,
                rate: ArpRate::EighthTriplet,
                octave_span: 3,
                gate_percent: 135,
                swing_percent: 50,
                steps: 12,
                pulses: 7,
                rotation: 0,
                ratchets_per_hit: 1,
                transpose_semitones: 0,
                seed: 505,
                velocity_rule: VelocityAccentRule::RampDown {
                    min_velocity: 60,
                    max_velocity: 108,
                },
                scale_constraint: ScaleConstraint::CHROMATIC,
                retrigger_on_cycle: true,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpNoteEvent {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub step_index: u8,
    pub ratchet_index: u8,
    pub source_order: u16,
    pub is_accent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpPatternSpec {
    pub schema_version: u32,
    pub ppq: u64,
    pub euclidean: EuclideanPattern,
    pub events: Vec<ArpNoteEvent>,
    pub cycle_ticks: u64,
    pub active_step_count: u8,
}

impl ArpPatternSpec {
    pub fn build_events(
        input_notes: &[ArpInputNote],
        config: &ArpPatternConfig,
    ) -> Result<Self, ArpeggiatorSpecError> {
        config.validate()?;
        if input_notes.is_empty() {
            return Err(ArpeggiatorSpecError::EmptyInputNotes);
        }
        if input_notes.len() > MAX_INPUT_NOTES {
            return Err(ArpeggiatorSpecError::TooManyInputNotes {
                count: input_notes.len(),
                limit: MAX_INPUT_NOTES,
            });
        }
        for note in input_notes {
            if note.pitch > MAX_MIDI_PITCH {
                return Err(ArpeggiatorSpecError::InvalidMidiPitch { pitch: note.pitch });
            }
            if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
                return Err(ArpeggiatorSpecError::InvalidVelocity {
                    velocity: note.velocity,
                });
            }
        }

        let euclidean = EuclideanPattern::new(config.steps, config.pulses, config.rotation)?;
        let expanded = expand_notes_with_octaves(input_notes, config.octave_span);
        let ordered = order_notes(&expanded, config.direction, config.seed);
        let step_ticks = config.rate.step_ticks();
        let cycle_ticks = step_ticks
            .checked_mul(config.steps as u64)
            .ok_or(ArpeggiatorSpecError::TickOverflow)?;

        let mut events = Vec::new();
        let mut cursor = 0_usize;
        let ordered_len = ordered.len();

        for step in 0..config.steps {
            if !euclidean.is_active_at(step) {
                continue;
            }
            let raw_idx = if config.retrigger_on_cycle {
                cursor % ordered_len
            } else {
                (step as usize) % ordered_len
            };
            let selected = ordered[raw_idx];
            cursor = cursor.saturating_add(1);

            let transposed = apply_transpose(selected.pitch, config.transpose_semitones);
            let final_pitch = config.scale_constraint.snap_nearest(transposed)?;
            let step_start = compute_swung_step_tick(step, step_ticks, config.swing_percent)?;
            let base_velocity = apply_velocity_rule(
                selected.velocity,
                step,
                config.steps,
                euclidean.is_active_at(step),
                config.velocity_rule,
            );
            let is_accent = step == 0 || base_velocity > selected.velocity;

            let total_gate_ticks = compute_gate_ticks(step_ticks, config.gate_percent)?;
            let ratchets = config.ratchets_per_hit as u64;
            let ratchet_stride = (step_ticks / ratchets).max(1);
            let ratchet_dur = (total_gate_ticks / ratchets).max(1);

            for r_idx in 0..config.ratchets_per_hit {
                let offset = ratchet_stride
                    .checked_mul(r_idx as u64)
                    .ok_or(ArpeggiatorSpecError::TickOverflow)?;
                let start_tick = step_start
                    .checked_add(offset)
                    .ok_or(ArpeggiatorSpecError::TickOverflow)?;
                let ratchet_vel = if r_idx == 0 {
                    base_velocity
                } else {
                    let decay = (r_idx as u8).saturating_mul(6);
                    base_velocity.saturating_sub(decay).max(1)
                };
                events.push(ArpNoteEvent {
                    start_tick,
                    duration_ticks: ratchet_dur,
                    pitch: final_pitch,
                    velocity: ratchet_vel,
                    step_index: step,
                    ratchet_index: r_idx,
                    source_order: selected.order_index,
                    is_accent,
                });
            }
        }

        let active_step_count = euclidean.active_count();
        Ok(Self {
            schema_version: SPEC_SCHEMA_VERSION,
            ppq: SPEC_PPQ,
            euclidean,
            events,
            cycle_ticks,
            active_step_count,
        })
    }

    pub fn unique_pitches(&self) -> BTreeSet<u8> {
        let mut pitches = BTreeSet::new();
        for ev in &self.events {
            pitches.insert(ev.pitch);
        }
        pitches
    }
}

pub fn normalize_legacy_tick(raw_tick: u64, source_ppq: u32) -> Result<u64, ArpeggiatorSpecError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(ArpeggiatorSpecError::InvalidSourcePpq { source_ppq });
    }
    if SPEC_PPQ % u64::from(source_ppq) == 0 {
        let factor = SPEC_PPQ / u64::from(source_ppq);
        return raw_tick
            .checked_mul(factor)
            .ok_or(ArpeggiatorSpecError::TickOverflow);
    }
    let numerator = u128::from(raw_tick) * u128::from(SPEC_PPQ);
    let denom = u128::from(source_ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| ArpeggiatorSpecError::TickOverflow)
}

pub const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn compute_bjorklund_steps(steps: usize, pulses: usize) -> Vec<bool> {
    let mut result = vec![false; steps];
    if pulses == 0 || steps == 0 {
        return result;
    }
    if pulses >= steps {
        for slot in &mut result {
            *slot = true;
        }
        return result;
    }

    let mut pattern = Vec::with_capacity(steps);
    let mut counts = Vec::with_capacity(steps);
    let mut remainders = Vec::with_capacity(steps);

    let mut divisor = steps - pulses;
    remainders.push(pulses);
    let mut level = 0_usize;

    loop {
        counts.push(divisor / remainders[level]);
        remainders.push(divisor % remainders[level]);
        divisor = remainders[level];
        level += 1;
        if remainders[level] <= 1 {
            break;
        }
    }
    counts.push(divisor);

    build_bjorklund_recursive(level as isize, &counts, &remainders, &mut pattern);

    if let Some(first_one) = pattern.iter().position(|bit| *bit) {
        pattern.rotate_left(first_one);
    }

    let copy_len = pattern.len().min(steps);
    for idx in 0..copy_len {
        result[idx] = pattern[idx];
    }
    result
}

fn build_bjorklund_recursive(
    level: isize,
    counts: &[usize],
    remainders: &[usize],
    pattern: &mut Vec<bool>,
) {
    if level == -1 {
        pattern.push(false);
    } else if level == -2 {
        pattern.push(true);
    } else {
        let count_val = counts[level as usize];
        for _ in 0..count_val {
            build_bjorklund_recursive(level - 1, counts, remainders, pattern);
        }
        if remainders[level as usize] != 0 {
            build_bjorklund_recursive(level - 2, counts, remainders, pattern);
        }
    }
}

fn expand_notes_with_octaves(input_notes: &[ArpInputNote], octave_span: u8) -> Vec<ArpInputNote> {
    let mut expanded = Vec::with_capacity(input_notes.len() * octave_span as usize);
    for oct in 0..octave_span {
        let shift = oct.saturating_mul(12);
        for note in input_notes {
            let shifted = note.pitch.saturating_add(shift).min(MAX_MIDI_PITCH);
            expanded.push(ArpInputNote {
                pitch: shifted,
                velocity: note.velocity,
                order_index: note.order_index,
            });
        }
    }
    expanded
}

fn order_notes(expanded: &[ArpInputNote], direction: ArpDirection, seed: u64) -> Vec<ArpInputNote> {
    let mut by_pitch = expanded.to_vec();
    by_pitch.sort_by(|a, b| {
        a.pitch
            .cmp(&b.pitch)
            .then(a.order_index.cmp(&b.order_index))
    });

    match direction {
        ArpDirection::Up => by_pitch,
        ArpDirection::Down => {
            by_pitch.reverse();
            by_pitch
        }
        ArpDirection::UpDown => {
            if by_pitch.len() <= 2 {
                return by_pitch;
            }
            let mut seq = by_pitch.clone();
            let tail_len = by_pitch.len() - 2;
            for idx in (1..=tail_len).rev() {
                seq.push(by_pitch[idx]);
            }
            seq
        }
        ArpDirection::DownUp => {
            by_pitch.reverse();
            if by_pitch.len() <= 2 {
                return by_pitch;
            }
            let mut seq = by_pitch.clone();
            let tail_len = by_pitch.len() - 2;
            for idx in (1..=tail_len).rev() {
                seq.push(by_pitch[idx]);
            }
            seq
        }
        ArpDirection::Converge => {
            let mut seq = Vec::with_capacity(by_pitch.len());
            let mut left = 0_usize;
            let mut right = by_pitch.len();
            while left < right {
                seq.push(by_pitch[left]);
                left += 1;
                if left < right {
                    right -= 1;
                    seq.push(by_pitch[right]);
                }
            }
            seq
        }
        ArpDirection::Diverge => {
            let mut seq = Vec::with_capacity(by_pitch.len());
            let len = by_pitch.len();
            let mid = len / 2;
            let mut step = 0_usize;
            while seq.len() < len {
                if step == 0 {
                    seq.push(by_pitch[mid]);
                } else {
                    if let Some(low) = mid.checked_sub(step) {
                        seq.push(by_pitch[low]);
                    }
                    let high = mid + step;
                    if high < len && seq.len() < len {
                        seq.push(by_pitch[high]);
                    }
                }
                step += 1;
            }
            seq
        }
        ArpDirection::PinkyUp => {
            if by_pitch.len() <= 1 {
                return by_pitch;
            }
            let anchor = by_pitch[by_pitch.len() - 1];
            let mut seq = Vec::with_capacity((by_pitch.len() - 1) * 2);
            for note in &by_pitch[..by_pitch.len() - 1] {
                seq.push(*note);
                seq.push(anchor);
            }
            seq
        }
        ArpDirection::ThumbUp => {
            if by_pitch.len() <= 1 {
                return by_pitch;
            }
            let anchor = by_pitch[0];
            let mut seq = Vec::with_capacity((by_pitch.len() - 1) * 2);
            for note in &by_pitch[1..] {
                seq.push(anchor);
                seq.push(*note);
            }
            seq
        }
        ArpDirection::OrderPlayed => {
            let mut by_order = expanded.to_vec();
            by_order.sort_by(|a, b| {
                a.order_index
                    .cmp(&b.order_index)
                    .then(a.pitch.cmp(&b.pitch))
            });
            by_order
        }
        ArpDirection::DeterministicShuffle => {
            let mut shuffled = by_pitch;
            let len = shuffled.len();
            if len > 1 {
                for idx in (1..len).rev() {
                    let hash = splitmix64(seed.wrapping_add(idx as u64));
                    let swap_idx = (hash as usize) % (idx + 1);
                    shuffled.swap(idx, swap_idx);
                }
            }
            shuffled
        }
    }
}

fn apply_transpose(pitch: u8, semitones: i8) -> u8 {
    let val = i16::from(pitch) + i16::from(semitones);
    val.clamp(0, i16::from(MAX_MIDI_PITCH)) as u8
}

fn compute_swung_step_tick(
    step: u8,
    step_ticks: u64,
    swing_percent: u16,
) -> Result<u64, ArpeggiatorSpecError> {
    let base = step_ticks
        .checked_mul(step as u64)
        .ok_or(ArpeggiatorSpecError::TickOverflow)?;
    if swing_percent == 50 || step % 2 == 0 {
        return Ok(base);
    }
    let delay_num = step_ticks
        .checked_mul((swing_percent - 50) as u64)
        .ok_or(ArpeggiatorSpecError::TickOverflow)?;
    let delay = delay_num / 50;
    base.checked_add(delay)
        .ok_or(ArpeggiatorSpecError::TickOverflow)
}

fn compute_gate_ticks(step_ticks: u64, gate_percent: u16) -> Result<u64, ArpeggiatorSpecError> {
    let num = step_ticks
        .checked_mul(gate_percent as u64)
        .ok_or(ArpeggiatorSpecError::TickOverflow)?;
    Ok((num / 100).max(1))
}

fn apply_velocity_rule(
    base_velocity: u8,
    step: u8,
    total_steps: u8,
    is_pulse: bool,
    rule: VelocityAccentRule,
) -> u8 {
    let val = match rule {
        VelocityAccentRule::Flat => i16::from(base_velocity),
        VelocityAccentRule::DownbeatAccent { accent_delta } => {
            if step % 4 == 0 {
                i16::from(base_velocity) + i16::from(accent_delta)
            } else {
                i16::from(base_velocity)
            }
        }
        VelocityAccentRule::Alternating {
            even_delta,
            odd_delta,
        } => {
            if step % 2 == 0 {
                i16::from(base_velocity) + i16::from(even_delta)
            } else {
                i16::from(base_velocity) + i16::from(odd_delta)
            }
        }
        VelocityAccentRule::RampUp {
            min_velocity,
            max_velocity,
        } => interpolate_ramp(step, total_steps, min_velocity, max_velocity, false),
        VelocityAccentRule::RampDown {
            min_velocity,
            max_velocity,
        } => interpolate_ramp(step, total_steps, min_velocity, max_velocity, true),
        VelocityAccentRule::EuclideanWeighted {
            strong_delta,
            weak_delta,
        } => {
            if is_pulse && step == 0 {
                i16::from(base_velocity) + i16::from(strong_delta)
            } else if is_pulse {
                i16::from(base_velocity) + i16::from(weak_delta)
            } else {
                i16::from(base_velocity)
            }
        }
    };
    val.clamp(1, i16::from(MAX_MIDI_VELOCITY)) as u8
}

fn interpolate_ramp(
    step: u8,
    total_steps: u8,
    min_velocity: u8,
    max_velocity: u8,
    descending: bool,
) -> i16 {
    let lo = min_velocity.min(max_velocity);
    let hi = min_velocity.max(max_velocity);
    if total_steps <= 1 {
        return i16::from(if descending { hi } else { lo });
    }
    let span = i16::from(hi - lo);
    let pos = i16::from(step);
    let denom = i16::from(total_steps - 1);
    let delta = (span * pos) / denom;
    if descending {
        i16::from(hi) - delta
    } else {
        i16::from(lo) + delta
    }
}

#[cfg(test)]
mod tests;
