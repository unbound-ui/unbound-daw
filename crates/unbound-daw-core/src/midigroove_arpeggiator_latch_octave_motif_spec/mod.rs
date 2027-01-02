use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const INTERNAL_PPQ: u32 = 960;
const MIDI_MAX_VALUE: u8 = 127;
const MIDI_MAX_CHANNEL: u8 = 15;
const BPS_BASE: u32 = 10_000;
const PERMILLE_BASE: u32 = 1_000;
const MAX_RATCHET_COUNT: u8 = 8;
const MAX_OCTAVE_SPAN: u8 = 5;
const MAX_MOTIF_STEPS: usize = 64;
const MAX_PLAN_STEPS: usize = 4_096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpLatchError {
    InvalidSourcePpq(u32),
    InvalidPitch { pitch: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidChannel { channel: u8 },
    InvalidOctaveSpan { span: u8 },
    InvalidSwingBps { bps: u16 },
    InvalidGatePermille { permille: u16 },
    InvalidRatchetCount { count: u8 },
    InvalidVelocityScaleBps { bps: u16 },
    InvalidStepCount { count: usize },
    EmptyMotifPattern,
    MotifTooLong { len: usize, max: usize },
    EmptyNotePool,
    PitchOutOfRange { raw_pitch: i16, step_index: usize },
    NegativeDuration { step_index: usize },
    ZeroDuration { step_index: usize },
    DuplicateHeldPitch { pitch: u8 },
    NoteNotHeld { pitch: u8 },
    InvalidRepeatBars { bars: u16 },
    TimestampRegression { previous: u64, current: u64 },
}

impl ArpLatchError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSourcePpq(ppq) => format!("无效的源 PPQ 精度：{ppq}，必须大于 0"),
            Self::InvalidPitch { pitch } => {
                format!("MIDI 音高越界：{pitch}，有效范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                format!("MIDI 力度越界：{velocity}，有效范围为 0..=127")
            }
            Self::InvalidChannel { channel } => {
                format!("MIDI 通道越界：{channel}，有效范围为 0..=15")
            }
            Self::InvalidOctaveSpan { span } => {
                format!("八度跨度越界：{span}，有效范围为 1..={MAX_OCTAVE_SPAN}")
            }
            Self::InvalidSwingBps { bps } => {
                format!("摇摆比例越界：{bps} bps，有效范围为 5000..=7500")
            }
            Self::InvalidGatePermille { permille } => {
                format!("门限时长比例越界：{permille}‰，有效范围为 1..=2000")
            }
            Self::InvalidRatchetCount { count } => {
                format!("棘轮连击次数越界：{count}，有效范围为 1..={MAX_RATCHET_COUNT}")
            }
            Self::InvalidVelocityScaleBps { bps } => {
                format!("力度缩放比例越界：{bps} bps，有效范围为 1000..=30000")
            }
            Self::InvalidStepCount { count } => {
                format!("生成步数越界：{count}，有效范围为 1..={MAX_PLAN_STEPS}")
            }
            Self::EmptyMotifPattern => String::from("动机模版不能为空，至少需要包含 1 个步进"),
            Self::MotifTooLong { len, max } => {
                format!("动机模版长度超出上限：{len} > {max}")
            }
            Self::EmptyNotePool => String::from("音符池为空，无法生成琶音序列"),
            Self::PitchOutOfRange {
                raw_pitch,
                step_index,
            } => format!("第 {step_index} 步计算得到的音高 {raw_pitch} 超出 MIDI 范围 0..=127"),
            Self::NegativeDuration { step_index } => {
                format!("第 {step_index} 步音符时值为负数")
            }
            Self::ZeroDuration { step_index } => {
                format!("第 {step_index} 步音符时值必须大于 0 tick")
            }
            Self::DuplicateHeldPitch { pitch } => {
                format!("音符池中已存在相同音高：{pitch}")
            }
            Self::NoteNotHeld { pitch } => {
                format!("音高 {pitch} 当前未处于按住或锁存状态")
            }
            Self::InvalidRepeatBars { bars } => {
                format!("循环小节数无效：{bars}，必须大于 0")
            }
            Self::TimestampRegression { previous, current } => {
                format!("时间戳发生回退：当前 {current} 小于前值 {previous}")
            }
        }
    }
}

impl fmt::Display for ArpLatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ArpLatchError {}

pub fn internal_ppq() -> u32 {
    INTERNAL_PPQ
}

pub fn scale_tick_to_ppq960(tick: u64, source_ppq: u32) -> Result<u64, ArpLatchError> {
    if source_ppq == 0 {
        return Err(ArpLatchError::InvalidSourcePpq(source_ppq));
    }
    let numerator = u128::from(tick)
        .saturating_mul(u128::from(INTERNAL_PPQ))
        .saturating_add(u128::from(source_ppq) / 2);
    let scaled = numerator / u128::from(source_ppq);
    Ok(scaled.min(u128::from(u64::MAX)) as u64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepDivision {
    Whole,
    Half,
    Quarter,
    DottedEighth,
    Eighth,
    QuarterTriplet,
    DottedSixteenth,
    Sixteenth,
    EighthTriplet,
    ThirtySecond,
    SixteenthTriplet,
}

impl StepDivision {
    pub fn ticks_ppq960(self) -> u64 {
        let q = u64::from(INTERNAL_PPQ);
        match self {
            Self::Whole => q * 4,
            Self::Half => q * 2,
            Self::Quarter => q,
            Self::DottedEighth => (q * 3) / 4,
            Self::Eighth => q / 2,
            Self::QuarterTriplet => (q * 2) / 3,
            Self::DottedSixteenth => (q * 3) / 8,
            Self::Sixteenth => q / 4,
            Self::EighthTriplet => q / 3,
            Self::ThirtySecond => q / 8,
            Self::SixteenthTriplet => q / 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchMode {
    Off,
    HoldReplace,
    HoldAccumulate,
    SustainPedalLatch,
    AutoBarReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatchPhase {
    Idle,
    TrackingLive,
    LatchedHolding,
    PedalLatched,
    WaitingNextChord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldNote {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub press_order: u64,
    pub press_tick: u64,
}

impl HeldNote {
    pub fn validate(&self) -> Result<(), ArpLatchError> {
        if self.pitch > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidPitch { pitch: self.pitch });
        }
        if self.velocity > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if self.channel > MIDI_MAX_CHANNEL {
            return Err(ArpLatchError::InvalidChannel {
                channel: self.channel,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct LatchEngine {
    mode: LatchMode,
    phase: LatchPhase,
    physical_keys: BTreeMap<u8, HeldNote>,
    latched_pool: BTreeMap<u8, HeldNote>,
    pedal_sustained: BTreeSet<u8>,
    pedal_down: bool,
    next_order: u64,
    last_tick: u64,
    bar_ticks: u64,
    last_reset_bar: u64,
}

impl LatchEngine {
    pub fn new(mode: LatchMode) -> Self {
        Self {
            mode,
            phase: LatchPhase::Idle,
            physical_keys: BTreeMap::new(),
            latched_pool: BTreeMap::new(),
            pedal_sustained: BTreeSet::new(),
            pedal_down: false,
            next_order: 1,
            last_tick: 0,
            bar_ticks: u64::from(INTERNAL_PPQ) * 4,
            last_reset_bar: 0,
        }
    }

    pub fn with_bar_ticks(mut self, bar_ticks: u64) -> Self {
        if bar_ticks > 0 {
            self.bar_ticks = bar_ticks;
        }
        self
    }

    pub fn mode(&self) -> LatchMode {
        self.mode
    }

    pub fn phase(&self) -> LatchPhase {
        self.phase
    }

    pub fn is_pedal_down(&self) -> bool {
        self.pedal_down
    }

    pub fn set_mode(&mut self, mode: LatchMode) {
        self.mode = mode;
        if mode == LatchMode::Off {
            self.latched_pool = self.physical_keys.clone();
            self.pedal_sustained.clear();
            self.refresh_phase();
        }
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), ArpLatchError> {
        if tick < self.last_tick {
            return Err(ArpLatchError::TimestampRegression {
                previous: self.last_tick,
                current: tick,
            });
        }
        self.last_tick = tick;
        if self.mode == LatchMode::AutoBarReset && self.bar_ticks > 0 {
            let current_bar = tick / self.bar_ticks;
            if current_bar > self.last_reset_bar {
                self.last_reset_bar = current_bar;
                if self.physical_keys.is_empty() && !self.latched_pool.is_empty() {
                    self.latched_pool.clear();
                    self.pedal_sustained.clear();
                    self.phase = LatchPhase::WaitingNextChord;
                }
            }
        }
        Ok(())
    }

    pub fn note_on(
        &mut self,
        pitch: u8,
        velocity: u8,
        channel: u8,
        tick: u64,
    ) -> Result<LatchPhase, ArpLatchError> {
        if pitch > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidPitch { pitch });
        }
        if velocity > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidVelocity { velocity });
        }
        if channel > MIDI_MAX_CHANNEL {
            return Err(ArpLatchError::InvalidChannel { channel });
        }
        self.advance_tick(tick)?;
        if velocity == 0 {
            return self.note_off(pitch, tick);
        }

        let order = self.next_order;
        self.next_order = self.next_order.saturating_add(1);
        let note = HeldNote {
            pitch,
            velocity,
            channel,
            press_order: order,
            press_tick: tick,
        };

        let was_empty = self.physical_keys.is_empty();
        if self.mode == LatchMode::HoldReplace && was_empty && !self.latched_pool.is_empty() {
            self.latched_pool.clear();
        }
        if self.mode == LatchMode::AutoBarReset && was_empty {
            self.last_reset_bar = tick / self.bar_ticks.max(1);
        }

        self.physical_keys.insert(pitch, note);
        self.latched_pool.insert(pitch, note);
        self.pedal_sustained.remove(&pitch);
        self.refresh_phase();
        Ok(self.phase)
    }

    pub fn note_off(&mut self, pitch: u8, tick: u64) -> Result<LatchPhase, ArpLatchError> {
        if pitch > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidPitch { pitch });
        }
        self.advance_tick(tick)?;
        self.physical_keys.remove(&pitch);

        match self.mode {
            LatchMode::Off => {
                self.latched_pool.remove(&pitch);
            }
            LatchMode::SustainPedalLatch => {
                if self.pedal_down {
                    if self.latched_pool.contains_key(&pitch) {
                        self.pedal_sustained.insert(pitch);
                    }
                } else {
                    self.latched_pool.remove(&pitch);
                }
            }
            LatchMode::HoldReplace | LatchMode::HoldAccumulate | LatchMode::AutoBarReset => {}
        }

        self.refresh_phase();
        Ok(self.phase)
    }

    pub fn set_sustain_pedal(
        &mut self,
        down: bool,
        tick: u64,
    ) -> Result<LatchPhase, ArpLatchError> {
        self.advance_tick(tick)?;
        self.pedal_down = down;
        if !down && self.mode == LatchMode::SustainPedalLatch {
            for pitch in self.pedal_sustained.iter().copied() {
                if !self.physical_keys.contains_key(&pitch) {
                    self.latched_pool.remove(&pitch);
                }
            }
            self.pedal_sustained.clear();
        }
        self.refresh_phase();
        Ok(self.phase)
    }

    pub fn clear_latched(&mut self) -> LatchPhase {
        self.latched_pool = self.physical_keys.clone();
        self.pedal_sustained.clear();
        self.refresh_phase();
        self.phase
    }

    pub fn panic_all_notes_off(&mut self) {
        self.physical_keys.clear();
        self.latched_pool.clear();
        self.pedal_sustained.clear();
        self.pedal_down = false;
        self.phase = LatchPhase::Idle;
    }

    pub fn active_note_count(&self) -> usize {
        self.latched_pool.len()
    }

    pub fn snapshot_notes(&self) -> Vec<HeldNote> {
        self.latched_pool.values().copied().collect()
    }

    fn refresh_phase(&mut self) {
        if self.latched_pool.is_empty() {
            self.phase = LatchPhase::Idle;
        } else if !self.physical_keys.is_empty() {
            self.phase = LatchPhase::TrackingLive;
        } else if self.mode == LatchMode::SustainPedalLatch && self.pedal_down {
            self.phase = LatchPhase::PedalLatched;
        } else {
            self.phase = LatchPhase::LatchedHolding;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpDirection {
    Up,
    Down,
    UpDownExclusive,
    UpDownInclusive,
    DownUpExclusive,
    DownUpInclusive,
    OrderPressed,
    OrderReversed,
    Converge,
    Diverge,
    AsPlayedPingPong,
    DeterministicShuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveMode {
    SequentialUp,
    SequentialDown,
    InterleavedUpDown,
    MirrorAroundRoot,
    Bounce,
    DropSecondToSub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutOfRangePolicy {
    Clamp,
    FoldOctave,
    Skip,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapPolicy {
    AllowOverlap,
    TrimSamePitch,
    MonoLegato,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedEntry {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub octave_offset: i8,
    pub source_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepAction {
    Normal,
    Accent,
    Tie,
    Rest,
    OctaveJump(i8),
    Ratchet(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotifStep {
    pub action: StepAction,
    pub transpose_semitones: i8,
    pub velocity_weight_bps: u16,
    pub gate_permille: u16,
    pub probability_bps: u16,
}

impl MotifStep {
    pub fn normal() -> Self {
        Self {
            action: StepAction::Normal,
            transpose_semitones: 0,
            velocity_weight_bps: BPS_BASE as u16,
            gate_permille: 800,
            probability_bps: BPS_BASE as u16,
        }
    }

    pub fn accent() -> Self {
        Self {
            action: StepAction::Accent,
            transpose_semitones: 0,
            velocity_weight_bps: 12_500,
            gate_permille: 900,
            probability_bps: BPS_BASE as u16,
        }
    }

    pub fn rest() -> Self {
        Self {
            action: StepAction::Rest,
            transpose_semitones: 0,
            velocity_weight_bps: 0,
            gate_permille: 0,
            probability_bps: BPS_BASE as u16,
        }
    }

    pub fn tie() -> Self {
        Self {
            action: StepAction::Tie,
            transpose_semitones: 0,
            velocity_weight_bps: BPS_BASE as u16,
            gate_permille: 1_000,
            probability_bps: BPS_BASE as u16,
        }
    }

    pub fn octave_jump(offset: i8) -> Self {
        Self {
            action: StepAction::OctaveJump(offset),
            transpose_semitones: 0,
            velocity_weight_bps: 11_000,
            gate_permille: 750,
            probability_bps: BPS_BASE as u16,
        }
    }

    pub fn ratchet(count: u8) -> Self {
        Self {
            action: StepAction::Ratchet(count),
            transpose_semitones: 0,
            velocity_weight_bps: 10_500,
            gate_permille: 700,
            probability_bps: BPS_BASE as u16,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotifPattern {
    pub steps: Vec<MotifStep>,
}

impl MotifPattern {
    pub fn uniform(step: MotifStep, len: usize) -> Self {
        Self {
            steps: vec![step; len],
        }
    }

    pub fn validate(&self) -> Result<(), ArpLatchError> {
        if self.steps.is_empty() {
            return Err(ArpLatchError::EmptyMotifPattern);
        }
        if self.steps.len() > MAX_MOTIF_STEPS {
            return Err(ArpLatchError::MotifTooLong {
                len: self.steps.len(),
                max: MAX_MOTIF_STEPS,
            });
        }
        for step in &self.steps {
            if let StepAction::Ratchet(count) = step.action
                && (count == 0 || count > MAX_RATCHET_COUNT)
            {
                return Err(ArpLatchError::InvalidRatchetCount { count });
            }
            if step.action != StepAction::Rest
                && (step.gate_permille == 0 || step.gate_permille > 2_000)
            {
                return Err(ArpLatchError::InvalidGatePermille {
                    permille: step.gate_permille,
                });
            }
            if step.velocity_weight_bps > 30_000 {
                return Err(ArpLatchError::InvalidVelocityScaleBps {
                    bps: step.velocity_weight_bps,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityMode {
    Source,
    Fixed(u8),
    SourceScaledBps(u16),
    AccentBoost { base: u8, boost: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingConfig {
    pub amount_bps: u16,
    pub pair_stride: usize,
}

impl SwingConfig {
    pub fn straight() -> Self {
        Self {
            amount_bps: 5_000,
            pair_stride: 1,
        }
    }

    pub fn triplet_feel() -> Self {
        Self {
            amount_bps: 6_667,
            pair_stride: 1,
        }
    }

    pub fn validate(&self) -> Result<(), ArpLatchError> {
        if self.amount_bps < 5_000 || self.amount_bps > 7_500 {
            return Err(ArpLatchError::InvalidSwingBps {
                bps: self.amount_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeConfig {
    pub timing_jitter_ticks: u16,
    pub velocity_jitter: u8,
    pub seed: u64,
}

impl HumanizeConfig {
    pub fn none() -> Self {
        Self {
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            seed: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpConfig {
    pub division: StepDivision,
    pub direction: ArpDirection,
    pub octave_mode: OctaveMode,
    pub octave_span: u8,
    pub octave_base_offset: i8,
    pub out_of_range: OutOfRangePolicy,
    pub overlap_policy: OverlapPolicy,
    pub velocity_mode: VelocityMode,
    pub swing: SwingConfig,
    pub humanize: HumanizeConfig,
    pub motif: MotifPattern,
    pub dedupe_octaves: bool,
    pub global_gate_permille: u16,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpLatchError> {
        if self.octave_span == 0 || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpLatchError::InvalidOctaveSpan {
                span: self.octave_span,
            });
        }
        if self.global_gate_permille == 0 || self.global_gate_permille > 2_000 {
            return Err(ArpLatchError::InvalidGatePermille {
                permille: self.global_gate_permille,
            });
        }
        if self.min_velocity > MIDI_MAX_VALUE {
            return Err(ArpLatchError::InvalidVelocity {
                velocity: self.min_velocity,
            });
        }
        if self.max_velocity > MIDI_MAX_VALUE || self.max_velocity < self.min_velocity {
            return Err(ArpLatchError::InvalidVelocity {
                velocity: self.max_velocity,
            });
        }
        match self.velocity_mode {
            VelocityMode::Fixed(v) if v > MIDI_MAX_VALUE => {
                return Err(ArpLatchError::InvalidVelocity { velocity: v });
            }
            VelocityMode::SourceScaledBps(bps) if bps < 1_000 || bps > 30_000 => {
                return Err(ArpLatchError::InvalidVelocityScaleBps { bps });
            }
            VelocityMode::AccentBoost { base, boost } => {
                if base > MIDI_MAX_VALUE {
                    return Err(ArpLatchError::InvalidVelocity { velocity: base });
                }
                if boost > MIDI_MAX_VALUE {
                    return Err(ArpLatchError::InvalidVelocity { velocity: boost });
                }
            }
            _ => {}
        }
        self.swing.validate()?;
        self.motif.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetKind {
    ClassicSixteenthUp,
    SynthwaveLatchBounce,
    AmbientOctaveShimmer,
    AcidRatchetSixteenth,
    TranceTripletPingPong,
}

pub fn builtin_preset(kind: PresetKind) -> ArpConfig {
    match kind {
        PresetKind::ClassicSixteenthUp => ArpConfig {
            division: StepDivision::Sixteenth,
            direction: ArpDirection::Up,
            octave_mode: OctaveMode::SequentialUp,
            octave_span: 2,
            octave_base_offset: 0,
            out_of_range: OutOfRangePolicy::FoldOctave,
            overlap_policy: OverlapPolicy::TrimSamePitch,
            velocity_mode: VelocityMode::Source,
            swing: SwingConfig::straight(),
            humanize: HumanizeConfig::none(),
            motif: MotifPattern {
                steps: vec![
                    MotifStep::accent(),
                    MotifStep::normal(),
                    MotifStep::normal(),
                    MotifStep::normal(),
                ],
            },
            dedupe_octaves: false,
            global_gate_permille: 850,
            min_velocity: 1,
            max_velocity: MIDI_MAX_VALUE,
        },
        PresetKind::SynthwaveLatchBounce => ArpConfig {
            division: StepDivision::Eighth,
            direction: ArpDirection::UpDownExclusive,
            octave_mode: OctaveMode::Bounce,
            octave_span: 3,
            octave_base_offset: 0,
            out_of_range: OutOfRangePolicy::FoldOctave,
            overlap_policy: OverlapPolicy::TrimSamePitch,
            velocity_mode: VelocityMode::AccentBoost {
                base: 88,
                boost: 26,
            },
            swing: SwingConfig {
                amount_bps: 5_400,
                pair_stride: 1,
            },
            humanize: HumanizeConfig::none(),
            motif: MotifPattern {
                steps: vec![
                    MotifStep::accent(),
                    MotifStep::normal(),
                    MotifStep::octave_jump(1),
                    MotifStep::normal(),
                    MotifStep::accent(),
                    MotifStep::rest(),
                    MotifStep::normal(),
                    MotifStep::tie(),
                ],
            },
            dedupe_octaves: true,
            global_gate_permille: 900,
            min_velocity: 20,
            max_velocity: 124,
        },
        PresetKind::AmbientOctaveShimmer => ArpConfig {
            division: StepDivision::Quarter,
            direction: ArpDirection::Diverge,
            octave_mode: OctaveMode::MirrorAroundRoot,
            octave_span: 3,
            octave_base_offset: 0,
            out_of_range: OutOfRangePolicy::FoldOctave,
            overlap_policy: OverlapPolicy::AllowOverlap,
            velocity_mode: VelocityMode::SourceScaledBps(8_500),
            swing: SwingConfig::straight(),
            humanize: HumanizeConfig {
                timing_jitter_ticks: 18,
                velocity_jitter: 8,
                seed: 0x51a7_3f09_12c4_0001,
            },
            motif: MotifPattern {
                steps: vec![
                    MotifStep::normal(),
                    MotifStep::tie(),
                    MotifStep::octave_jump(1),
                    MotifStep::rest(),
                ],
            },
            dedupe_octaves: false,
            global_gate_permille: 1_350,
            min_velocity: 28,
            max_velocity: 108,
        },
        PresetKind::AcidRatchetSixteenth => ArpConfig {
            division: StepDivision::Sixteenth,
            direction: ArpDirection::OrderPressed,
            octave_mode: OctaveMode::InterleavedUpDown,
            octave_span: 2,
            octave_base_offset: 0,
            out_of_range: OutOfRangePolicy::Clamp,
            overlap_policy: OverlapPolicy::MonoLegato,
            velocity_mode: VelocityMode::AccentBoost {
                base: 92,
                boost: 30,
            },
            swing: SwingConfig {
                amount_bps: 5_800,
                pair_stride: 1,
            },
            humanize: HumanizeConfig::none(),
            motif: MotifPattern {
                steps: vec![
                    MotifStep::accent(),
                    MotifStep::normal(),
                    MotifStep::ratchet(2),
                    MotifStep::normal(),
                    MotifStep::octave_jump(1),
                    MotifStep::tie(),
                    MotifStep::normal(),
                    MotifStep::ratchet(3),
                ],
            },
            dedupe_octaves: false,
            global_gate_permille: 750,
            min_velocity: 32,
            max_velocity: MIDI_MAX_VALUE,
        },
        PresetKind::TranceTripletPingPong => ArpConfig {
            division: StepDivision::EighthTriplet,
            direction: ArpDirection::AsPlayedPingPong,
            octave_mode: OctaveMode::DropSecondToSub,
            octave_span: 2,
            octave_base_offset: 0,
            out_of_range: OutOfRangePolicy::FoldOctave,
            overlap_policy: OverlapPolicy::TrimSamePitch,
            velocity_mode: VelocityMode::Fixed(104),
            swing: SwingConfig::straight(),
            humanize: HumanizeConfig::none(),
            motif: MotifPattern {
                steps: vec![
                    MotifStep::accent(),
                    MotifStep::normal(),
                    MotifStep::normal(),
                ],
            },
            dedupe_octaves: false,
            global_gate_permille: 820,
            min_velocity: 40,
            max_velocity: 122,
        },
    }
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn order_notes(notes: &[HeldNote], direction: ArpDirection, seed: u64) -> Vec<HeldNote> {
    let mut by_pitch = notes.to_vec();
    by_pitch.sort_by_key(|n| (n.pitch, n.press_order));

    let mut by_press = notes.to_vec();
    by_press.sort_by_key(|n| (n.press_order, n.pitch));

    let mut seq = match direction {
        ArpDirection::Up => by_pitch,
        ArpDirection::Down => {
            by_pitch.reverse();
            by_pitch
        }
        ArpDirection::UpDownExclusive => {
            let mut out = by_pitch.clone();
            if by_pitch.len() > 2 {
                let mid = &by_pitch[1..by_pitch.len() - 1];
                for item in mid.iter().rev() {
                    out.push(*item);
                }
            }
            out
        }
        ArpDirection::UpDownInclusive => {
            let mut out = by_pitch.clone();
            for item in by_pitch.iter().rev() {
                out.push(*item);
            }
            out
        }
        ArpDirection::DownUpExclusive => {
            let mut desc = by_pitch;
            desc.reverse();
            let mut out = desc.clone();
            if desc.len() > 2 {
                let mid = &desc[1..desc.len() - 1];
                for item in mid.iter().rev() {
                    out.push(*item);
                }
            }
            out
        }
        ArpDirection::DownUpInclusive => {
            let mut desc = by_pitch;
            desc.reverse();
            let mut out = desc.clone();
            for item in desc.iter().rev() {
                out.push(*item);
            }
            out
        }
        ArpDirection::OrderPressed => by_press,
        ArpDirection::OrderReversed => {
            by_press.reverse();
            by_press
        }
        ArpDirection::Converge => {
            let mut out = Vec::with_capacity(by_pitch.len());
            let mut left = 0usize;
            let mut right = by_pitch.len();
            let mut take_left = true;
            while left < right {
                if take_left {
                    out.push(by_pitch[left]);
                    left += 1;
                } else {
                    right -= 1;
                    out.push(by_pitch[right]);
                }
                take_left = !take_left;
            }
            out
        }
        ArpDirection::Diverge => {
            let mut out = Vec::with_capacity(by_pitch.len());
            if !by_pitch.is_empty() {
                let mid = by_pitch.len() / 2;
                let mut left = mid;
                let mut right = mid;
                out.push(by_pitch[mid]);
                let mut go_right = true;
                while out.len() < by_pitch.len() {
                    if go_right && right + 1 < by_pitch.len() {
                        right += 1;
                        out.push(by_pitch[right]);
                    } else if left > 0 {
                        left -= 1;
                        out.push(by_pitch[left]);
                    } else if right + 1 < by_pitch.len() {
                        right += 1;
                        out.push(by_pitch[right]);
                    }
                    go_right = !go_right;
                }
            }
            out
        }
        ArpDirection::AsPlayedPingPong => {
            let mut out = by_press.clone();
            if by_press.len() > 2 {
                for item in by_press[1..by_press.len() - 1].iter().rev() {
                    out.push(*item);
                }
            }
            out
        }
        ArpDirection::DeterministicShuffle => {
            let mut rng = seed ^ 0x243f_6a88_85a3_08d3;
            let mut out = by_pitch;
            if out.len() > 1 {
                for i in (1..out.len()).rev() {
                    let j = (splitmix64_next(&mut rng) as usize) % (i + 1);
                    out.swap(i, j);
                }
            }
            out
        }
    };

    if seq.is_empty() {
        seq = notes.to_vec();
    }
    seq
}

fn build_octave_offsets(mode: OctaveMode, span: u8, base_offset: i8) -> Vec<i8> {
    let span_i = match i8::try_from(span) {
        Ok(v) => v,
        Err(_) => 1,
    };
    let mut raw: Vec<i8> = Vec::new();
    match mode {
        OctaveMode::SequentialUp => {
            for oct in 0..span_i {
                raw.push(oct);
            }
        }
        OctaveMode::SequentialDown => {
            for oct in (0..span_i).rev() {
                raw.push(oct);
            }
        }
        OctaveMode::InterleavedUpDown => {
            for oct in 0..span_i {
                raw.push(oct);
            }
        }
        OctaveMode::MirrorAroundRoot => {
            raw.push(0);
            for oct in 1..span_i {
                raw.push(oct);
                raw.push(-oct);
            }
        }
        OctaveMode::Bounce => {
            for oct in 0..span_i {
                raw.push(oct);
            }
            if span_i > 2 {
                for oct in (1..span_i - 1).rev() {
                    raw.push(oct);
                }
            }
        }
        OctaveMode::DropSecondToSub => {
            raw.push(0);
            for oct in 1..span_i {
                raw.push(-oct);
            }
        }
    }
    raw.into_iter()
        .map(|offset| offset.saturating_add(base_offset))
        .collect()
}

fn resolve_pitch(
    raw_pitch: i16,
    policy: OutOfRangePolicy,
    step_index: usize,
) -> Result<Option<u8>, ArpLatchError> {
    if (0..=i16::from(MIDI_MAX_VALUE)).contains(&raw_pitch) {
        return Ok(Some(raw_pitch as u8));
    }
    match policy {
        OutOfRangePolicy::Clamp => Ok(Some(raw_pitch.clamp(0, i16::from(MIDI_MAX_VALUE)) as u8)),
        OutOfRangePolicy::FoldOctave => {
            let mut folded = raw_pitch;
            while folded < 0 {
                folded += 12;
            }
            while folded > i16::from(MIDI_MAX_VALUE) {
                folded -= 12;
            }
            Ok(Some(folded as u8))
        }
        OutOfRangePolicy::Skip => Ok(None),
        OutOfRangePolicy::Reject => Err(ArpLatchError::PitchOutOfRange {
            raw_pitch,
            step_index,
        }),
    }
}

pub fn expand_octave_sequence(
    notes: &[HeldNote],
    config: &ArpConfig,
) -> Result<Vec<ExpandedEntry>, ArpLatchError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(ArpLatchError::EmptyNotePool);
    }
    for note in notes {
        note.validate()?;
    }

    let ordered = order_notes(notes, config.direction, config.humanize.seed);
    let octaves = build_octave_offsets(
        config.octave_mode,
        config.octave_span,
        config.octave_base_offset,
    );

    let mut entries = Vec::new();
    let mut seen_pitches = BTreeSet::new();

    if config.octave_mode == OctaveMode::InterleavedUpDown {
        for (source_index, note) in ordered.iter().enumerate() {
            for oct_offset in octaves.iter().copied() {
                let raw_pitch = i16::from(note.pitch) + i16::from(oct_offset) * 12;
                if let Some(pitch) = resolve_pitch(raw_pitch, config.out_of_range, entries.len())?
                    && (!config.dedupe_octaves || seen_pitches.insert(pitch))
                {
                    entries.push(ExpandedEntry {
                        pitch,
                        velocity: note.velocity,
                        channel: note.channel,
                        octave_offset: oct_offset,
                        source_index,
                    });
                }
            }
        }
    } else {
        for oct_offset in octaves {
            for (source_index, note) in ordered.iter().enumerate() {
                let raw_pitch = i16::from(note.pitch) + i16::from(oct_offset) * 12;
                if let Some(pitch) = resolve_pitch(raw_pitch, config.out_of_range, entries.len())?
                    && (!config.dedupe_octaves || seen_pitches.insert(pitch))
                {
                    entries.push(ExpandedEntry {
                        pitch,
                        velocity: note.velocity,
                        channel: note.channel,
                        octave_offset: oct_offset,
                        source_index,
                    });
                }
            }
        }
    }

    if entries.is_empty() {
        return Err(ArpLatchError::EmptyNotePool);
    }
    Ok(entries)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeneratedMidiNote {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub step_index: usize,
    pub octave_offset: i8,
    pub is_accent: bool,
    pub ratchet_index: u8,
    pub ratchet_total: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpMotifPlan {
    pub start_tick: u64,
    pub end_tick: u64,
    pub step_ticks: u64,
    pub total_steps: usize,
    pub rest_steps: usize,
    pub tie_steps: usize,
    pub skipped_by_probability: usize,
    pub expanded_cycle_len: usize,
    pub notes: Vec<GeneratedMidiNote>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpAuditReport {
    pub is_valid: bool,
    pub total_notes: usize,
    pub accent_notes: usize,
    pub ratchet_notes: usize,
    pub unique_pitches: usize,
    pub min_pitch: Option<u8>,
    pub max_pitch: Option<u8>,
    pub same_pitch_overlaps: usize,
    pub monotonic_starts: bool,
    pub rest_ratio_bps: u16,
    pub fingerprint: u64,
    pub issues_zh: Vec<String>,
}

fn compute_step_start_offset(step_index: usize, step_ticks: u64, swing: SwingConfig) -> u64 {
    let base = (step_index as u64).saturating_mul(step_ticks);
    let stride = swing.pair_stride.max(1);
    let pair_pos = (step_index / stride) % 2;
    if pair_pos == 1 && swing.amount_bps > 5_000 {
        let delta_bps = u64::from(swing.amount_bps - 5_000);
        let shift = (step_ticks.saturating_mul(delta_bps)) / u64::from(BPS_BASE / 2);
        base.saturating_add(shift)
    } else {
        base
    }
}

fn compute_note_velocity(
    source_velocity: u8,
    step: MotifStep,
    config: &ArpConfig,
    is_accent: bool,
    rng: &mut u64,
) -> u8 {
    let base_vel: u32 = match config.velocity_mode {
        VelocityMode::Source => u32::from(source_velocity),
        VelocityMode::Fixed(v) => u32::from(v),
        VelocityMode::SourceScaledBps(bps) => {
            (u32::from(source_velocity) * u32::from(bps)) / BPS_BASE
        }
        VelocityMode::AccentBoost { base, boost } => {
            if is_accent {
                u32::from(base).saturating_add(u32::from(boost))
            } else {
                u32::from(base)
            }
        }
    };
    let weighted = (base_vel.saturating_mul(u32::from(step.velocity_weight_bps))) / BPS_BASE;
    let mut final_vel = weighted as i32;
    if config.humanize.velocity_jitter > 0 {
        let span = i32::from(config.humanize.velocity_jitter) * 2 + 1;
        let sample = (splitmix64_next(rng) % (span as u64)) as i32;
        final_vel += sample - i32::from(config.humanize.velocity_jitter);
    }
    final_vel.clamp(
        i32::from(config.min_velocity),
        i32::from(config.max_velocity),
    ) as u8
}

fn apply_overlap_policy(notes: &mut [GeneratedMidiNote], policy: OverlapPolicy) {
    match policy {
        OverlapPolicy::AllowOverlap => {}
        OverlapPolicy::TrimSamePitch => {
            let mut last_by_pitch: BTreeMap<(u8, u8), usize> = BTreeMap::new();
            for idx in 0..notes.len() {
                let key = (notes[idx].channel, notes[idx].pitch);
                if let Some(&prev_idx) = last_by_pitch.get(&key) {
                    let prev_end = notes[prev_idx]
                        .start_tick
                        .saturating_add(notes[prev_idx].duration_ticks);
                    if prev_end > notes[idx].start_tick {
                        let trimmed = notes[idx]
                            .start_tick
                            .saturating_sub(notes[prev_idx].start_tick)
                            .max(1);
                        notes[prev_idx].duration_ticks = trimmed;
                    }
                }
                last_by_pitch.insert(key, idx);
            }
        }
        OverlapPolicy::MonoLegato => {
            for idx in 1..notes.len() {
                let prev_end = notes[idx - 1]
                    .start_tick
                    .saturating_add(notes[idx - 1].duration_ticks);
                if prev_end > notes[idx].start_tick {
                    let trimmed = notes[idx]
                        .start_tick
                        .saturating_sub(notes[idx - 1].start_tick)
                        .max(1);
                    notes[idx - 1].duration_ticks = trimmed;
                }
            }
        }
    }
}

pub fn compute_plan_fingerprint(
    notes: &[GeneratedMidiNote],
    start_tick: u64,
    end_tick: u64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let feed_u64 = |h: &mut u64, val: u64| {
        for b in val.to_le_bytes() {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(FNV_PRIME);
        }
    };
    feed_u64(&mut hash, start_tick);
    feed_u64(&mut hash, end_tick);
    feed_u64(&mut hash, notes.len() as u64);
    for note in notes {
        feed_u64(&mut hash, u64::from(note.pitch));
        feed_u64(&mut hash, u64::from(note.velocity));
        feed_u64(&mut hash, u64::from(note.channel));
        feed_u64(&mut hash, note.start_tick);
        feed_u64(&mut hash, note.duration_ticks);
        feed_u64(&mut hash, note.step_index as u64);
        feed_u64(&mut hash, u64::from(note.octave_offset as u8));
        feed_u64(&mut hash, u64::from(note.is_accent));
        feed_u64(&mut hash, u64::from(note.ratchet_index));
        feed_u64(&mut hash, u64::from(note.ratchet_total));
    }
    hash
}

pub fn generate_motif_plan(
    notes: &[HeldNote],
    config: &ArpConfig,
    start_tick: u64,
    total_steps: usize,
) -> Result<ArpMotifPlan, ArpLatchError> {
    if total_steps == 0 || total_steps > MAX_PLAN_STEPS {
        return Err(ArpLatchError::InvalidStepCount { count: total_steps });
    }
    let expanded = expand_octave_sequence(notes, config)?;
    let step_ticks = config.division.ticks_ppq960();
    let motif_len = config.motif.steps.len();
    let mut rng = config.humanize.seed ^ 0xa5a5_5a5a_f0f0_0f0f;

    let mut generated: Vec<GeneratedMidiNote> = Vec::new();
    let mut rest_steps = 0usize;
    let mut tie_steps = 0usize;
    let mut skipped_by_probability = 0usize;
    let mut last_note_idx: Option<usize> = None;

    for step_index in 0..total_steps {
        let step = config.motif.steps[step_index % motif_len];
        let step_start = start_tick.saturating_add(compute_step_start_offset(
            step_index,
            step_ticks,
            config.swing,
        ));

        if step.action == StepAction::Rest {
            rest_steps += 1;
            last_note_idx = None;
            continue;
        }

        if step.action == StepAction::Tie {
            tie_steps += 1;
            if let Some(prev_idx) = last_note_idx {
                let extra = step_ticks;
                generated[prev_idx].duration_ticks =
                    generated[prev_idx].duration_ticks.saturating_add(extra);
                continue;
            }
        }

        if step.probability_bps < BPS_BASE as u16 {
            let roll = (splitmix64_next(&mut rng) % u64::from(BPS_BASE)) as u16;
            if roll >= step.probability_bps {
                skipped_by_probability += 1;
                last_note_idx = None;
                continue;
            }
        }

        let entry = expanded[step_index % expanded.len()];
        let (extra_octave, ratchet_total, is_accent) = match step.action {
            StepAction::Normal => (0i8, 1u8, false),
            StepAction::Accent => (0i8, 1u8, true),
            StepAction::Tie => (0i8, 1u8, false),
            StepAction::Rest => (0i8, 1u8, false),
            StepAction::OctaveJump(off) => (off, 1u8, true),
            StepAction::Ratchet(count) => (0i8, count.max(1), false),
        };

        let raw_pitch = i16::from(entry.pitch)
            + i16::from(extra_octave) * 12
            + i16::from(step.transpose_semitones);
        let Some(pitch) = resolve_pitch(raw_pitch, config.out_of_range, step_index)? else {
            last_note_idx = None;
            continue;
        };

        let combined_gate = (u64::from(step.gate_permille)
            .saturating_mul(u64::from(config.global_gate_permille)))
            / u64::from(PERMILLE_BASE);
        let total_step_dur =
            ((step_ticks.saturating_mul(combined_gate)) / u64::from(PERMILLE_BASE)).max(1);
        let sub_step = (step_ticks / u64::from(ratchet_total)).max(1);
        let sub_dur = (total_step_dur / u64::from(ratchet_total)).max(1);

        for ratchet_index in 0..ratchet_total {
            let mut note_start = step_start.saturating_add(sub_step * u64::from(ratchet_index));
            if config.humanize.timing_jitter_ticks > 0 {
                let jitter = i64::from(config.humanize.timing_jitter_ticks);
                let span = (jitter * 2 + 1) as u64;
                let offset = (splitmix64_next(&mut rng) % span) as i64 - jitter;
                if offset < 0 {
                    note_start = note_start
                        .saturating_sub(offset.unsigned_abs())
                        .max(start_tick);
                } else {
                    note_start = note_start.saturating_add(offset as u64);
                }
            }
            let velocity = compute_note_velocity(entry.velocity, step, config, is_accent, &mut rng);
            let note = GeneratedMidiNote {
                pitch,
                velocity,
                channel: entry.channel,
                start_tick: note_start,
                duration_ticks: sub_dur,
                step_index,
                octave_offset: entry.octave_offset.saturating_add(extra_octave),
                is_accent,
                ratchet_index,
                ratchet_total,
            };
            last_note_idx = Some(generated.len());
            generated.push(note);
        }
    }

    generated.sort_by_key(|n| (n.start_tick, n.step_index, n.ratchet_index, n.pitch));
    apply_overlap_policy(&mut generated, config.overlap_policy);

    let grid_end = start_tick.saturating_add((total_steps as u64).saturating_mul(step_ticks));
    let notes_end = generated
        .iter()
        .map(|n| n.start_tick.saturating_add(n.duration_ticks))
        .max()
        .map_or(grid_end, |v| v);
    let end_tick = grid_end.max(notes_end);
    let fingerprint = compute_plan_fingerprint(&generated, start_tick, end_tick);

    Ok(ArpMotifPlan {
        start_tick,
        end_tick,
        step_ticks,
        total_steps,
        rest_steps,
        tie_steps,
        skipped_by_probability,
        expanded_cycle_len: expanded.len(),
        notes: generated,
        fingerprint,
    })
}

pub fn generate_for_bars(
    notes: &[HeldNote],
    config: &ArpConfig,
    start_tick: u64,
    bars: u16,
    beats_per_bar: u8,
) -> Result<ArpMotifPlan, ArpLatchError> {
    if bars == 0 {
        return Err(ArpLatchError::InvalidRepeatBars { bars });
    }
    let bar_ticks = u64::from(INTERNAL_PPQ).saturating_mul(u64::from(beats_per_bar.max(1)));
    let total_ticks = bar_ticks.saturating_mul(u64::from(bars));
    let step_ticks = config.division.ticks_ppq960().max(1);
    let total_steps = (total_ticks / step_ticks) as usize;
    generate_motif_plan(notes, config, start_tick, total_steps)
}

pub fn audit_motif_plan(plan: &ArpMotifPlan) -> ArpAuditReport {
    let mut issues_zh = Vec::new();
    let mut accent_notes = 0usize;
    let mut ratchet_notes = 0usize;
    let mut unique = BTreeSet::new();
    let mut min_pitch: Option<u8> = None;
    let mut max_pitch: Option<u8> = None;
    let mut monotonic_starts = true;
    let mut prev_start: Option<u64> = None;
    let mut last_end_by_pitch: BTreeMap<(u8, u8), u64> = BTreeMap::new();
    let mut same_pitch_overlaps = 0usize;

    for note in &plan.notes {
        if note.pitch > MIDI_MAX_VALUE {
            issues_zh.push(format!("发现越界音高：{}", note.pitch));
        }
        if note.velocity > MIDI_MAX_VALUE {
            issues_zh.push(format!("发现越界力度：{}", note.velocity));
        }
        if note.channel > MIDI_MAX_CHANNEL {
            issues_zh.push(format!("发现越界通道：{}", note.channel));
        }
        if note.duration_ticks == 0 {
            issues_zh.push(format!("第 {} 步存在零时值音符", note.step_index));
        }
        if note.is_accent {
            accent_notes += 1;
        }
        if note.ratchet_total > 1 {
            ratchet_notes += 1;
        }
        unique.insert(note.pitch);
        min_pitch = Some(min_pitch.map_or(note.pitch, |p| p.min(note.pitch)));
        max_pitch = Some(max_pitch.map_or(note.pitch, |p| p.max(note.pitch)));

        if let Some(ps) = prev_start
            && note.start_tick < ps
        {
            monotonic_starts = false;
            issues_zh.push(format!(
                "音符起点未按单调非递减排序：{} < {}",
                note.start_tick, ps
            ));
        }
        prev_start = Some(note.start_tick);

        let key = (note.channel, note.pitch);
        if let Some(&prev_end) = last_end_by_pitch.get(&key)
            && prev_end > note.start_tick
        {
            same_pitch_overlaps += 1;
        }
        let end = note.start_tick.saturating_add(note.duration_ticks);
        last_end_by_pitch
            .entry(key)
            .and_modify(|e| *e = (*e).max(end))
            .or_insert(end);
    }

    let recomputed = compute_plan_fingerprint(&plan.notes, plan.start_tick, plan.end_tick);
    if recomputed != plan.fingerprint {
        issues_zh.push(String::from("计划校验指纹与实际音符序列不一致"));
    }

    let rest_ratio_bps = if plan.total_steps == 0 {
        0
    } else {
        ((plan.rest_steps as u64 * u64::from(BPS_BASE)) / (plan.total_steps as u64)) as u16
    };

    ArpAuditReport {
        is_valid: issues_zh.is_empty(),
        total_notes: plan.notes.len(),
        accent_notes,
        ratchet_notes,
        unique_pitches: unique.len(),
        min_pitch,
        max_pitch,
        same_pitch_overlaps,
        monotonic_starts,
        rest_ratio_bps,
        fingerprint: recomputed,
        issues_zh,
    }
}

#[cfg(test)]
mod tests;
