use std::error::Error;
use std::fmt;

pub const CANONICAL_PPQ: u32 = 960;
pub const LEGACY_PPQ_480: u32 = 480;
pub const LEGACY_TO_CANONICAL_FACTOR: u32 = 2;
pub const MIN_SUPPORTED_PPQ: u32 = 24;
pub const MAX_SUPPORTED_PPQ: u32 = 9600;
pub const GROOVE_STEP_COUNT: usize = 16;
pub const MAX_MICRO_OFFSET_TICKS: i64 = 480;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MIN_PERCENT: u8 = 0;
pub const MAX_PERCENT: u8 = 100;
pub const MAX_PITCH_CLASS: u8 = 11;
pub const TWELVE_BIT_MASK: u16 = 0x0FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiGrooveSpecError {
    UnsupportedSourcePpq {
        actual: u32,
    },
    InvalidTargetPpq {
        actual: u32,
    },
    RatioMismatch {
        source_ppq: u32,
        canonical_ppq: u32,
    },
    OffsetOutOfRange {
        offset_ticks: i64,
        limit_ticks: i64,
    },
    InvalidSwingPercent {
        value: u8,
    },
    InvalidStrengthPercent {
        value: u8,
    },
    InvalidVelocityRetainPercent {
        value: u8,
    },
    InvalidActiveSteps {
        steps: usize,
    },
    InvalidVelocityOffset {
        step: usize,
        offset: i16,
    },
    InvalidTimingOffset {
        step: usize,
        offset_ticks: i64,
    },
    InvalidMidiNote {
        note_id: u64,
        pitch: u8,
    },
    InvalidMidiDuration {
        note_id: u64,
    },
    InvalidMidiVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidPitchClass {
        value: u8,
    },
    InvalidSegmentRange {
        start_tick: u64,
        end_tick: u64,
    },
    UnsortedOrOverlappingSegments {
        index: usize,
        prev_end: u64,
        next_start: u64,
    },
    EmptyConstraintMask {
        mode_label: &'static str,
    },
    NumericOverflow,
}

impl fmt::Display for MidiGrooveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSourcePpq { actual } => write!(
                f,
                "不支持的源每四分音符刻度数（PPQ）：{actual}，合法范围为 {MIN_SUPPORTED_PPQ}..={MAX_SUPPORTED_PPQ}"
            ),
            Self::InvalidTargetPpq { actual } => {
                write!(f, "目标 PPQ 必须统一为 {CANONICAL_PPQ}，当前传入：{actual}")
            }
            Self::RatioMismatch {
                source_ppq,
                canonical_ppq,
            } => write!(
                f,
                "历史 PPQ={source_ppq} 与标准 PPQ={canonical_ppq} 无法执行无损整数倍换算"
            ),
            Self::OffsetOutOfRange {
                offset_ticks,
                limit_ticks,
            } => write!(
                f,
                "时序偏移超出允许范围：{offset_ticks} 刻度，合法范围为 -{limit_ticks}..={limit_ticks}"
            ),
            Self::InvalidSwingPercent { value } => write!(
                f,
                "摇摆百分比无效：{value}%，合法范围为 {MIN_PERCENT}%..={MAX_PERCENT}%"
            ),
            Self::InvalidStrengthPercent { value } => write!(
                f,
                "网格吸附强度无效：{value}%，合法范围为 {MIN_PERCENT}%..={MAX_PERCENT}%"
            ),
            Self::InvalidVelocityRetainPercent { value } => write!(
                f,
                "力度保留百分比无效：{value}%，合法范围为 {MIN_PERCENT}%..={MAX_PERCENT}%"
            ),
            Self::InvalidActiveSteps { steps } => write!(
                f,
                "律动模板有效步数无效：{steps}，合法范围为 1..={GROOVE_STEP_COUNT}"
            ),
            Self::InvalidVelocityOffset { step, offset } => write!(
                f,
                "第 {step} 步力度偏移量超出范围：{offset}，合法范围为 -127..=127"
            ),
            Self::InvalidTimingOffset { step, offset_ticks } => write!(
                f,
                "第 {step} 步微时序偏移超出范围：{offset_ticks} 刻度，合法范围为 -{MAX_MICRO_OFFSET_TICKS}..={MAX_MICRO_OFFSET_TICKS}"
            ),
            Self::InvalidMidiNote { note_id, pitch } => write!(
                f,
                "音符 {note_id} 音高无效：{pitch}，合法范围为 0..={MAX_MIDI_NOTE}"
            ),
            Self::InvalidMidiDuration { note_id } => {
                write!(f, "音符 {note_id} 时值无效，必须大于或等于 1 刻度")
            }
            Self::InvalidMidiVelocity { note_id, velocity } => write!(
                f,
                "音符 {note_id} 力度无效：{velocity}，合法范围为 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}"
            ),
            Self::InvalidPitchClass { value } => {
                write!(f, "音高类别无效：{value}，合法范围为 0..={MAX_PITCH_CLASS}")
            }
            Self::InvalidSegmentRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "和弦段刻度区间无效：起始 {start_tick} 必须严格小于结束 {end_tick}"
            ),
            Self::UnsortedOrOverlappingSegments {
                index,
                prev_end,
                next_start,
            } => write!(
                f,
                "第 {index} 个和弦段存在乱序或重叠：前段结束 {prev_end}，当前起始 {next_start}"
            ),
            Self::EmptyConstraintMask { mode_label } => {
                write!(f, "约束模式「{mode_label}」下的目标音高集合掩码不能为空")
            }
            Self::NumericOverflow => write!(f, "PPQ=960 律动与和弦轨计算发生数值溢出"),
        }
    }
}

impl Error for MidiGrooveSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PpqConflictReport {
    pub legacy_ppq: u32,
    pub canonical_ppq: u32,
    pub scale_factor_num: u32,
    pub scale_factor_den: u32,
    pub lossless_integer_scale: bool,
}

pub fn inspect_ppq_conflict(source_ppq: u32) -> Result<PpqConflictReport, MidiGrooveSpecError> {
    validate_source_ppq(source_ppq)?;
    let lossless = CANONICAL_PPQ % source_ppq == 0;
    let factor_num = if lossless {
        CANONICAL_PPQ / source_ppq
    } else {
        CANONICAL_PPQ
    };
    let factor_den = if lossless { 1 } else { source_ppq };
    Ok(PpqConflictReport {
        legacy_ppq: source_ppq,
        canonical_ppq: CANONICAL_PPQ,
        scale_factor_num: factor_num,
        scale_factor_den: factor_den,
        lossless_integer_scale: lossless,
    })
}

pub const fn validate_source_ppq(source_ppq: u32) -> Result<(), MidiGrooveSpecError> {
    if source_ppq < MIN_SUPPORTED_PPQ || source_ppq > MAX_SUPPORTED_PPQ {
        return Err(MidiGrooveSpecError::UnsupportedSourcePpq { actual: source_ppq });
    }
    Ok(())
}

pub const fn assert_canonical_ppq(ppq: u32) -> Result<(), MidiGrooveSpecError> {
    if ppq != CANONICAL_PPQ {
        return Err(MidiGrooveSpecError::InvalidTargetPpq { actual: ppq });
    }
    Ok(())
}

pub fn scale_legacy_480_to_960(raw_tick: u64) -> Result<u64, MidiGrooveSpecError> {
    raw_tick
        .checked_mul(u64::from(LEGACY_TO_CANONICAL_FACTOR))
        .ok_or(MidiGrooveSpecError::NumericOverflow)
}

pub fn scale_960_to_legacy_480_exact(canonical_tick: u64) -> Result<u64, MidiGrooveSpecError> {
    if canonical_tick % u64::from(LEGACY_TO_CANONICAL_FACTOR) != 0 {
        return Err(MidiGrooveSpecError::RatioMismatch {
            source_ppq: LEGACY_PPQ_480,
            canonical_ppq: CANONICAL_PPQ,
        });
    }
    Ok(canonical_tick / u64::from(LEGACY_TO_CANONICAL_FACTOR))
}

pub fn normalize_legacy_tick_signed(
    raw_tick: i64,
    source_ppq: u32,
) -> Result<i64, MidiGrooveSpecError> {
    validate_source_ppq(source_ppq)?;
    if CANONICAL_PPQ % source_ppq == 0 {
        let factor = i64::from(CANONICAL_PPQ / source_ppq);
        return raw_tick
            .checked_mul(factor)
            .ok_or(MidiGrooveSpecError::NumericOverflow);
    }
    let numerator = i128::from(raw_tick)
        .checked_mul(i128::from(CANONICAL_PPQ))
        .ok_or(MidiGrooveSpecError::NumericOverflow)?;
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| MidiGrooveSpecError::NumericOverflow)
}

pub fn normalize_legacy_tick_unsigned(
    raw_tick: u64,
    source_ppq: u32,
) -> Result<u64, MidiGrooveSpecError> {
    validate_source_ppq(source_ppq)?;
    if CANONICAL_PPQ % source_ppq == 0 {
        let factor = u64::from(CANONICAL_PPQ / source_ppq);
        return raw_tick
            .checked_mul(factor)
            .ok_or(MidiGrooveSpecError::NumericOverflow);
    }
    let numerator = u128::from(raw_tick)
        .checked_mul(u128::from(CANONICAL_PPQ))
        .ok_or(MidiGrooveSpecError::NumericOverflow)?;
    let denom = u128::from(source_ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| MidiGrooveSpecError::NumericOverflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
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

impl QuantizeGrid {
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

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::QuarterTriplet => "1/4T",
            Self::Eighth => "1/8",
            Self::EighthTriplet => "1/8T",
            Self::Sixteenth => "1/16",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
            Self::ThirtySecondTriplet => "1/32T",
            Self::SixtyFourth => "1/64",
            Self::SixtyFourthTriplet => "1/64T",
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

    pub const fn steps_per_bar(self) -> u8 {
        match self {
            Self::Quarter => 4,
            Self::QuarterTriplet => 6,
            Self::Eighth => 8,
            Self::EighthTriplet => 12,
            Self::Sixteenth => 16,
            Self::SixteenthTriplet => 24,
            Self::ThirtySecond => 32,
            Self::ThirtySecondTriplet => 48,
            Self::SixtyFourth => 64,
            Self::SixtyFourthTriplet => 96,
        }
    }

    pub const fn canonical_ticks(self) -> u64 {
        match self {
            Self::Quarter => 960,
            Self::QuarterTriplet => 640,
            Self::Eighth => 480,
            Self::EighthTriplet => 320,
            Self::Sixteenth => 240,
            Self::SixteenthTriplet => 160,
            Self::ThirtySecond => 120,
            Self::ThirtySecondTriplet => 80,
            Self::SixtyFourth => 60,
            Self::SixtyFourthTriplet => 40,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnifiedGrooveGridSpec {
    pub ppq: u32,
    pub step_ticks: u64,
    pub triplet: bool,
    pub cycle_steps: u8,
}

impl UnifiedGrooveGridSpec {
    pub const fn from_grid(grid: QuantizeGrid) -> Self {
        Self {
            ppq: CANONICAL_PPQ,
            step_ticks: grid.canonical_ticks(),
            triplet: grid.is_triplet(),
            cycle_steps: grid.steps_per_bar(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveTemplateSpec {
    pub active_steps: usize,
    pub timing_offsets_ticks: [i64; GROOVE_STEP_COUNT],
    pub velocity_offsets: [i16; GROOVE_STEP_COUNT],
}

impl GrooveTemplateSpec {
    pub const fn straight() -> Self {
        Self {
            active_steps: GROOVE_STEP_COUNT,
            timing_offsets_ticks: [0; GROOVE_STEP_COUNT],
            velocity_offsets: [0; GROOVE_STEP_COUNT],
        }
    }

    pub const fn classic_swing_16th_ppq960() -> Self {
        Self {
            active_steps: GROOVE_STEP_COUNT,
            timing_offsets_ticks: [0, 36, 0, 36, 0, 36, 0, 36, 0, 36, 0, 36, 0, 36, 0, 36],
            velocity_offsets: [
                16, -12, 4, -10, 12, -12, 4, -10, 14, -12, 4, -10, 12, -12, 6, -8,
            ],
        }
    }

    pub fn from_legacy_480_offsets(
        active_steps: usize,
        legacy_timing_offsets: [i64; GROOVE_STEP_COUNT],
        velocity_offsets: [i16; GROOVE_STEP_COUNT],
    ) -> Result<Self, MidiGrooveSpecError> {
        let mut scaled = [0_i64; GROOVE_STEP_COUNT];
        for (idx, value) in legacy_timing_offsets.into_iter().enumerate() {
            scaled[idx] = normalize_legacy_tick_signed(value, LEGACY_PPQ_480)?;
        }
        let spec = Self {
            active_steps,
            timing_offsets_ticks: scaled,
            velocity_offsets,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), MidiGrooveSpecError> {
        if self.active_steps == 0 || self.active_steps > GROOVE_STEP_COUNT {
            return Err(MidiGrooveSpecError::InvalidActiveSteps {
                steps: self.active_steps,
            });
        }
        for (step, &offset_ticks) in self.timing_offsets_ticks.iter().enumerate() {
            if !(-MAX_MICRO_OFFSET_TICKS..=MAX_MICRO_OFFSET_TICKS).contains(&offset_ticks) {
                return Err(MidiGrooveSpecError::InvalidTimingOffset { step, offset_ticks });
            }
        }
        for (step, &offset) in self.velocity_offsets.iter().enumerate() {
            if !(-127..=127).contains(&offset) {
                return Err(MidiGrooveSpecError::InvalidVelocityOffset { step, offset });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeParams {
    pub grid: QuantizeGrid,
    pub swing_percent: u8,
    pub strength_percent: u8,
    pub velocity_retain_percent: u8,
    pub template: GrooveTemplateSpec,
}

impl QuantizeParams {
    pub fn validate(&self) -> Result<(), MidiGrooveSpecError> {
        if self.swing_percent > MAX_PERCENT {
            return Err(MidiGrooveSpecError::InvalidSwingPercent {
                value: self.swing_percent,
            });
        }
        if self.strength_percent > MAX_PERCENT {
            return Err(MidiGrooveSpecError::InvalidStrengthPercent {
                value: self.strength_percent,
            });
        }
        if self.velocity_retain_percent > MAX_PERCENT {
            return Err(MidiGrooveSpecError::InvalidVelocityRetainPercent {
                value: self.velocity_retain_percent,
            });
        }
        self.template.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), MidiGrooveSpecError> {
        if self.pitch > MAX_MIDI_NOTE {
            return Err(MidiGrooveSpecError::InvalidMidiNote {
                note_id: self.id,
                pitch: self.pitch,
            });
        }
        if self.duration_ticks == 0 {
            return Err(MidiGrooveSpecError::InvalidMidiDuration { note_id: self.id });
        }
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(MidiGrooveSpecError::InvalidMidiVelocity {
                note_id: self.id,
                velocity: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedNoteResult {
    pub original: MidiNoteEvent,
    pub note: MidiNoteEvent,
    pub timing_delta_ticks: i64,
    pub velocity_delta: i16,
    pub grid_step_index: usize,
}

pub fn quantize_note_ppq960(
    note: MidiNoteEvent,
    params: &QuantizeParams,
) -> Result<QuantizedNoteResult, MidiGrooveSpecError> {
    note.validate()?;
    params.validate()?;

    let step_ticks = params.grid.canonical_ticks();
    let half_step = step_ticks / 2;
    let grid_index = note
        .start_tick
        .checked_add(half_step)
        .ok_or(MidiGrooveSpecError::NumericOverflow)?
        / step_ticks;
    let snapped_tick = grid_index
        .checked_mul(step_ticks)
        .ok_or(MidiGrooveSpecError::NumericOverflow)?;

    let swing_offset_ticks = if grid_index % 2 == 1 {
        let num = u128::from(step_ticks)
            .checked_mul(u128::from(params.swing_percent))
            .ok_or(MidiGrooveSpecError::NumericOverflow)?;
        i64::try_from((num + 100) / 200).map_err(|_| MidiGrooveSpecError::NumericOverflow)?
    } else {
        0
    };

    let active_steps = params.template.active_steps;
    let step_index = (grid_index as usize) % active_steps;
    let template_offset_ticks = params.template.timing_offsets_ticks[step_index];

    let target_tick_signed = i128::from(snapped_tick)
        + i128::from(swing_offset_ticks)
        + i128::from(template_offset_ticks);
    let clamped_target = if target_tick_signed < 0 {
        0_i128
    } else {
        target_tick_signed
    };

    let original_tick_signed = i128::from(note.start_tick);
    let tick_diff = clamped_target - original_tick_signed;
    let blended_diff = div_round_i128(tick_diff * i128::from(params.strength_percent), 100);
    let final_tick_i128 = (original_tick_signed + blended_diff).max(0);
    let final_tick =
        u64::try_from(final_tick_i128).map_err(|_| MidiGrooveSpecError::NumericOverflow)?;
    let timing_delta_ticks =
        i64::try_from(final_tick_i128 - original_tick_signed).map_err(|_| {
            MidiGrooveSpecError::OffsetOutOfRange {
                offset_ticks: i64::MAX,
                limit_ticks: i64::MAX,
            }
        })?;

    let apply_percent = u8::MAX.min(MAX_PERCENT - params.velocity_retain_percent);
    let vel_offset = i128::from(params.template.velocity_offsets[step_index]);
    let vel_delta_raw = div_round_i128(vel_offset * i128::from(apply_percent), 100);
    let final_vel_i128 = (i128::from(note.velocity) + vel_delta_raw)
        .clamp(i128::from(MIN_MIDI_VELOCITY), i128::from(MAX_MIDI_VELOCITY));
    let final_velocity = final_vel_i128 as u8;
    let velocity_delta = (i16::from(final_velocity)) - (i16::from(note.velocity));

    let quantized = MidiNoteEvent {
        id: note.id,
        pitch: note.pitch,
        start_tick: final_tick,
        duration_ticks: note.duration_ticks,
        velocity: final_velocity,
    };

    Ok(QuantizedNoteResult {
        original: note,
        note: quantized,
        timing_delta_ticks,
        velocity_delta,
        grid_step_index: step_index,
    })
}

pub fn splitmix64_hash(seed: u64, note_id: u64, step_index: u64, channel_tag: u64) -> u64 {
    let mut z = seed
        .wrapping_add(note_id.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(step_index.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(channel_tag.wrapping_mul(0x94D0_49BB_1331_11EB));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordTrackSegment {
    pub segment_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub bass_pc: u8,
    pub chord_mask: u16,
    pub scale_mask: u16,
}

impl ChordTrackSegment {
    pub fn validate(&self) -> Result<(), MidiGrooveSpecError> {
        if self.start_tick >= self.end_tick {
            return Err(MidiGrooveSpecError::InvalidSegmentRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.root_pc > MAX_PITCH_CLASS {
            return Err(MidiGrooveSpecError::InvalidPitchClass {
                value: self.root_pc,
            });
        }
        if self.bass_pc > MAX_PITCH_CLASS {
            return Err(MidiGrooveSpecError::InvalidPitchClass {
                value: self.bass_pc,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowConstraintMode {
    Off,
    HighlightOnly,
    SnapToScale,
    ChordToneFollow,
}

impl FollowConstraintMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "关闭约束",
            Self::HighlightOnly => "仅高亮提示",
            Self::SnapToScale => "吸附至音阶",
            Self::ChordToneFollow => "贴合和弦音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceScaleDirection {
    Nearest,
    Up,
    Down,
}

pub fn validate_chord_track(segments: &[ChordTrackSegment]) -> Result<(), MidiGrooveSpecError> {
    let mut prev_end: Option<u64> = None;
    for (index, seg) in segments.iter().enumerate() {
        seg.validate()?;
        if let Some(end) = prev_end
            && seg.start_tick < end
        {
            return Err(MidiGrooveSpecError::UnsortedOrOverlappingSegments {
                index,
                prev_end: end,
                next_start: seg.start_tick,
            });
        }
        prev_end = Some(seg.end_tick);
    }
    Ok(())
}

pub fn lookup_active_segment(
    segments: &[ChordTrackSegment],
    tick: u64,
) -> Option<&ChordTrackSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn pitch_class_allowed(
    segment: &ChordTrackSegment,
    midi_note: u8,
    mode: FollowConstraintMode,
) -> bool {
    let pc = midi_note % 12;
    let bit = 1_u16 << pc;
    match mode {
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => true,
        FollowConstraintMode::SnapToScale => (segment.scale_mask & bit) != 0,
        FollowConstraintMode::ChordToneFollow => (segment.chord_mask & bit) != 0,
    }
}

pub fn constrain_note_to_chord_track(
    segments: &[ChordTrackSegment],
    note: MidiNoteEvent,
    mode: FollowConstraintMode,
    direction: ForceScaleDirection,
) -> Result<MidiNoteEvent, MidiGrooveSpecError> {
    note.validate()?;
    match mode {
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => return Ok(note),
        FollowConstraintMode::SnapToScale | FollowConstraintMode::ChordToneFollow => {}
    }

    let Some(segment) = lookup_active_segment(segments, note.start_tick) else {
        return Ok(note);
    };
    segment.validate()?;

    let raw_mask = match mode {
        FollowConstraintMode::SnapToScale => segment.scale_mask,
        FollowConstraintMode::ChordToneFollow => segment.chord_mask,
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => TWELVE_BIT_MASK,
    } & TWELVE_BIT_MASK;

    if raw_mask == 0 {
        return Err(MidiGrooveSpecError::EmptyConstraintMask {
            mode_label: mode.label(),
        });
    }

    if pitch_class_allowed(segment, note.pitch, mode) {
        return Ok(note);
    }

    let pitch_i16 = i16::from(note.pitch);
    let mut best_pitch: Option<u8> = None;

    for offset in 1_i16..=12_i16 {
        match direction {
            ForceScaleDirection::Nearest => {
                let down = pitch_i16 - offset;
                if (0..=i16::from(MAX_MIDI_NOTE)).contains(&down) {
                    let cand = down as u8;
                    if (raw_mask & (1_u16 << (cand % 12))) != 0 {
                        best_pitch = Some(cand);
                        break;
                    }
                }
                let up = pitch_i16 + offset;
                if (0..=i16::from(MAX_MIDI_NOTE)).contains(&up) {
                    let cand = up as u8;
                    if (raw_mask & (1_u16 << (cand % 12))) != 0 {
                        best_pitch = Some(cand);
                        break;
                    }
                }
            }
            ForceScaleDirection::Up => {
                let up = pitch_i16 + offset;
                if (0..=i16::from(MAX_MIDI_NOTE)).contains(&up) {
                    let cand = up as u8;
                    if (raw_mask & (1_u16 << (cand % 12))) != 0 {
                        best_pitch = Some(cand);
                        break;
                    }
                }
            }
            ForceScaleDirection::Down => {
                let down = pitch_i16 - offset;
                if (0..=i16::from(MAX_MIDI_NOTE)).contains(&down) {
                    let cand = down as u8;
                    if (raw_mask & (1_u16 << (cand % 12))) != 0 {
                        best_pitch = Some(cand);
                        break;
                    }
                }
            }
        }
    }

    let resolved = if let Some(found) = best_pitch {
        found
    } else {
        let mut fallback: Option<u8> = None;
        for offset in 1_i16..=12_i16 {
            let alt = match direction {
                ForceScaleDirection::Up => pitch_i16 - offset,
                ForceScaleDirection::Down => pitch_i16 + offset,
                ForceScaleDirection::Nearest => pitch_i16,
            };
            if (0..=i16::from(MAX_MIDI_NOTE)).contains(&alt) {
                let cand = alt as u8;
                if (raw_mask & (1_u16 << (cand % 12))) != 0 {
                    fallback = Some(cand);
                    break;
                }
            }
        }
        match fallback {
            Some(v) => v,
            None => note.pitch,
        }
    };

    Ok(MidiNoteEvent {
        id: note.id,
        pitch: resolved,
        start_tick: note.start_tick,
        duration_ticks: note.duration_ticks,
        velocity: note.velocity,
    })
}

fn div_round_i128(numerator: i128, denominator: i128) -> i128 {
    if numerator >= 0 {
        (numerator + denominator / 2) / denominator
    } else {
        (numerator - denominator / 2) / denominator
    }
}

#[cfg(test)]
mod tests;
