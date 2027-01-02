use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_STRENGTH_PCT: u8 = 100;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrooveSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidGridTicks {
        grid_ticks: u64,
    },
    InvalidCycleTicks {
        cycle_ticks: u64,
        grid_ticks: u64,
    },
    InvalidCaptureWindow {
        capture_window_ticks: u64,
        max_window_ticks: u64,
    },
    InvalidTimingStrength {
        timing_strength_pct: u8,
    },
    InvalidVelocityStrength {
        velocity_strength_pct: u8,
    },
    InvalidVelocityBounds {
        floor: u8,
        ceil: u8,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidBaselineVelocity {
        baseline_velocity: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    SlotOutOfRange {
        slot_index: u64,
        slot_count: u64,
    },
    InvalidSlotCount {
        slot_count: u64,
        expected: u64,
    },
    InvalidSlotVelocity {
        slot_index: u64,
        velocity: u8,
    },
    SlotKeyMismatch {
        key: u64,
        slot_index: u64,
    },
    IncompatibleConfig {
        reason: &'static str,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for GrooveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(f, "无效的每四分音符脉冲数：{ppq}，必须大于 0"),
            Self::InvalidGridTicks { grid_ticks } => {
                write!(f, "无效的网格步长：{grid_ticks}，必须大于 0")
            }
            Self::InvalidCycleTicks {
                cycle_ticks,
                grid_ticks,
            } => write!(
                f,
                "无效的周期长度：{cycle_ticks}，必须大于 0 且为网格步长 {grid_ticks} 的整数倍"
            ),
            Self::InvalidCaptureWindow {
                capture_window_ticks,
                max_window_ticks,
            } => write!(
                f,
                "无效的捕获窗口：{capture_window_ticks}，不能超过半个网格步长 {max_window_ticks}"
            ),
            Self::InvalidTimingStrength {
                timing_strength_pct,
            } => write!(
                f,
                "无效的时值强度百分比：{timing_strength_pct}，范围必须为 0 到 100"
            ),
            Self::InvalidVelocityStrength {
                velocity_strength_pct,
            } => write!(
                f,
                "无效的力度强度百分比：{velocity_strength_pct}，范围必须为 0 到 100"
            ),
            Self::InvalidVelocityBounds { floor, ceil } => {
                write!(
                    f,
                    "无效的力度上下界：[{floor}, {ceil}]，需满足 1 <= 下界 <= 上界 <= 127"
                )
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度无效：{velocity}，范围必须为 1 到 127"
                )
            }
            Self::InvalidBaselineVelocity { baseline_velocity } => {
                write!(
                    f,
                    "无效的基准力度：{baseline_velocity}，范围必须为 1 到 127"
                )
            }
            Self::DuplicateNoteId { note_id } => write!(f, "存在重复的音符标识：{note_id}"),
            Self::SlotOutOfRange {
                slot_index,
                slot_count,
            } => write!(f, "槽位索引 {slot_index} 超出范围，总槽位数为 {slot_count}"),
            Self::InvalidSlotCount {
                slot_count,
                expected,
            } => write!(f, "模板槽位数无效：{slot_count}，期望为 {expected}"),
            Self::InvalidSlotVelocity {
                slot_index,
                velocity,
            } => write!(
                f,
                "槽位 {slot_index} 的目标力度无效：{velocity}，范围必须为 1 到 127"
            ),
            Self::SlotKeyMismatch { key, slot_index } => {
                write!(f, "槽位映射键 {key} 与槽位索引 {slot_index} 不一致")
            }
            Self::IncompatibleConfig { reason } => write!(f, "配置与模板不兼容：{reason}"),
            Self::ArithmeticOverflow { context } => write!(f, "数值计算溢出：{context}"),
        }
    }
}

impl std::error::Error for GrooveSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveConfig {
    pub ppq: u32,
    pub grid_ticks: u64,
    pub cycle_ticks: u64,
    pub capture_window_ticks: u64,
    pub timing_strength_pct: u8,
    pub velocity_strength_pct: u8,
    pub velocity_floor: u8,
    pub velocity_ceil: u8,
}

impl GrooveConfig {
    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        if self.ppq == 0 {
            return Err(GrooveSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.grid_ticks == 0 {
            return Err(GrooveSpecError::InvalidGridTicks {
                grid_ticks: self.grid_ticks,
            });
        }
        if self.cycle_ticks == 0 || !self.cycle_ticks.is_multiple_of(self.grid_ticks) {
            return Err(GrooveSpecError::InvalidCycleTicks {
                cycle_ticks: self.cycle_ticks,
                grid_ticks: self.grid_ticks,
            });
        }
        let max_window_ticks = self.grid_ticks / 2;
        if self.capture_window_ticks > max_window_ticks {
            return Err(GrooveSpecError::InvalidCaptureWindow {
                capture_window_ticks: self.capture_window_ticks,
                max_window_ticks,
            });
        }
        if self.timing_strength_pct > MAX_STRENGTH_PCT {
            return Err(GrooveSpecError::InvalidTimingStrength {
                timing_strength_pct: self.timing_strength_pct,
            });
        }
        if self.velocity_strength_pct > MAX_STRENGTH_PCT {
            return Err(GrooveSpecError::InvalidVelocityStrength {
                velocity_strength_pct: self.velocity_strength_pct,
            });
        }
        if self.velocity_floor < MIN_VELOCITY
            || self.velocity_ceil > MAX_VELOCITY
            || self.velocity_floor > self.velocity_ceil
        {
            return Err(GrooveSpecError::InvalidVelocityBounds {
                floor: self.velocity_floor,
                ceil: self.velocity_ceil,
            });
        }
        Ok(())
    }

    pub fn slot_count(&self) -> Result<u64, GrooveSpecError> {
        self.validate()?;
        Ok(self.cycle_ticks / self.grid_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveSlot {
    pub slot_index: u64,
    pub timing_offset_ticks: i64,
    pub velocity_delta: i16,
    pub target_velocity: u8,
    pub sample_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveTemplate {
    pub ppq: u32,
    pub grid_ticks: u64,
    pub cycle_ticks: u64,
    pub slot_count: u64,
    pub baseline_velocity: u8,
    pub slots: BTreeMap<u64, GrooveSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroovedNote {
    pub id: u64,
    pub original_tick: u64,
    pub quantized_tick: u64,
    pub original_velocity: u8,
    pub applied_velocity: u8,
    pub cycle_index: u64,
    pub slot_index: u64,
    pub timing_delta_ticks: i64,
    pub velocity_delta: i16,
    pub matched_slot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveApplyReport {
    pub notes: Vec<GroovedNote>,
    pub matched_count: usize,
    pub unmatched_count: usize,
    pub max_abs_timing_shift_ticks: u64,
    pub clamped_velocity_count: usize,
    pub clamped_tick_zero_count: usize,
}

#[derive(Debug, Clone, Copy, Default)]
struct SlotAccumulator {
    timing_offset_sum: i128,
    velocity_sum: u64,
    count: u32,
}

impl GrooveTemplate {
    pub fn empty(
        ppq: u32,
        grid_ticks: u64,
        cycle_ticks: u64,
        baseline_velocity: u8,
    ) -> Result<Self, GrooveSpecError> {
        if ppq == 0 {
            return Err(GrooveSpecError::InvalidPpq { ppq });
        }
        if grid_ticks == 0 {
            return Err(GrooveSpecError::InvalidGridTicks { grid_ticks });
        }
        if cycle_ticks == 0 || !cycle_ticks.is_multiple_of(grid_ticks) {
            return Err(GrooveSpecError::InvalidCycleTicks {
                cycle_ticks,
                grid_ticks,
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&baseline_velocity) {
            return Err(GrooveSpecError::InvalidBaselineVelocity { baseline_velocity });
        }
        Ok(Self {
            ppq,
            grid_ticks,
            cycle_ticks,
            slot_count: cycle_ticks / grid_ticks,
            baseline_velocity,
            slots: BTreeMap::new(),
        })
    }

    pub fn validate(&self) -> Result<(), GrooveSpecError> {
        if self.ppq == 0 {
            return Err(GrooveSpecError::InvalidPpq { ppq: self.ppq });
        }
        if self.grid_ticks == 0 {
            return Err(GrooveSpecError::InvalidGridTicks {
                grid_ticks: self.grid_ticks,
            });
        }
        if self.cycle_ticks == 0 || !self.cycle_ticks.is_multiple_of(self.grid_ticks) {
            return Err(GrooveSpecError::InvalidCycleTicks {
                cycle_ticks: self.cycle_ticks,
                grid_ticks: self.grid_ticks,
            });
        }
        let expected_slots = self.cycle_ticks / self.grid_ticks;
        if self.slot_count != expected_slots {
            return Err(GrooveSpecError::InvalidSlotCount {
                slot_count: self.slot_count,
                expected: expected_slots,
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&self.baseline_velocity) {
            return Err(GrooveSpecError::InvalidBaselineVelocity {
                baseline_velocity: self.baseline_velocity,
            });
        }
        for (&key, slot) in &self.slots {
            if key != slot.slot_index {
                return Err(GrooveSpecError::SlotKeyMismatch {
                    key,
                    slot_index: slot.slot_index,
                });
            }
            if slot.slot_index >= self.slot_count {
                return Err(GrooveSpecError::SlotOutOfRange {
                    slot_index: slot.slot_index,
                    slot_count: self.slot_count,
                });
            }
            if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&slot.target_velocity) {
                return Err(GrooveSpecError::InvalidSlotVelocity {
                    slot_index: slot.slot_index,
                    velocity: slot.target_velocity,
                });
            }
        }
        Ok(())
    }

    pub fn slot_for_tick(
        &self,
        tick: u64,
    ) -> Result<Option<(u64, u64, &GrooveSlot)>, GrooveSpecError> {
        self.validate()?;
        let (cycle_index, slot_index, _) =
            nearest_grid_slot(tick, self.grid_ticks, self.cycle_ticks)?;
        Ok(self
            .slots
            .get(&slot_index)
            .map(|slot| (cycle_index, slot_index, slot)))
    }

    pub fn rebase_to_ppq(&self, target_ppq: u32) -> Result<Self, GrooveSpecError> {
        self.validate()?;
        if target_ppq == 0 {
            return Err(GrooveSpecError::InvalidPpq { ppq: target_ppq });
        }
        if target_ppq == self.ppq {
            return Ok(self.clone());
        }
        let scale_num = i128::from(target_ppq);
        let scale_den = i128::from(self.ppq);
        let scaled_grid = scale_u64(self.grid_ticks, scale_num, scale_den, "缩放网格步长")?;
        if scaled_grid == 0 {
            return Err(GrooveSpecError::InvalidGridTicks {
                grid_ticks: scaled_grid,
            });
        }
        let scaled_cycle = scaled_grid.checked_mul(self.slot_count).ok_or(
            GrooveSpecError::ArithmeticOverflow {
                context: "缩放周期长度",
            },
        )?;
        let mut new_slots = BTreeMap::new();
        for (&slot_index, slot) in &self.slots {
            let scaled_offset = scale_i64(
                slot.timing_offset_ticks,
                scale_num,
                scale_den,
                "缩放时值偏移",
            )?;
            new_slots.insert(
                slot_index,
                GrooveSlot {
                    slot_index,
                    timing_offset_ticks: scaled_offset,
                    velocity_delta: slot.velocity_delta,
                    target_velocity: slot.target_velocity,
                    sample_count: slot.sample_count,
                },
            );
        }
        Ok(Self {
            ppq: target_ppq,
            grid_ticks: scaled_grid,
            cycle_ticks: scaled_cycle,
            slot_count: self.slot_count,
            baseline_velocity: self.baseline_velocity,
            slots: new_slots,
        })
    }

    pub fn compute_signature(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_mix_u64(hash, u64::from(self.ppq));
        hash = fnv_mix_u64(hash, self.grid_ticks);
        hash = fnv_mix_u64(hash, self.cycle_ticks);
        hash = fnv_mix_u64(hash, self.slot_count);
        hash = fnv_mix_u64(hash, u64::from(self.baseline_velocity));
        for slot in self.slots.values() {
            hash = fnv_mix_u64(hash, slot.slot_index);
            hash = fnv_mix_u64(hash, slot.timing_offset_ticks as u64);
            hash = fnv_mix_u64(hash, slot.velocity_delta as u64);
            hash = fnv_mix_u64(hash, u64::from(slot.target_velocity));
            hash = fnv_mix_u64(hash, u64::from(slot.sample_count));
        }
        hash
    }
}

pub fn round_div_half_away(numerator: i128, denominator: i128) -> Result<i128, GrooveSpecError> {
    if denominator == 0 {
        return Err(GrooveSpecError::ArithmeticOverflow {
            context: "整数舍入除法分母为 0",
        });
    }
    let sign = if (numerator < 0) ^ (denominator < 0) {
        -1_i128
    } else {
        1_i128
    };
    let abs_num = numerator.unsigned_abs();
    let abs_den = denominator.unsigned_abs();
    let half = abs_den / 2;
    let rounded_abs = abs_num
        .checked_add(half)
        .ok_or(GrooveSpecError::ArithmeticOverflow {
            context: "整数舍入加法溢出",
        })?
        / abs_den;
    let magnitude =
        i128::try_from(rounded_abs).map_err(|_| GrooveSpecError::ArithmeticOverflow {
            context: "整数舍入结果超出范围",
        })?;
    Ok(sign * magnitude)
}

pub fn nearest_grid_slot(
    tick: u64,
    grid_ticks: u64,
    cycle_ticks: u64,
) -> Result<(u64, u64, i64), GrooveSpecError> {
    if grid_ticks == 0 {
        return Err(GrooveSpecError::InvalidGridTicks { grid_ticks });
    }
    if cycle_ticks == 0 || !cycle_ticks.is_multiple_of(grid_ticks) {
        return Err(GrooveSpecError::InvalidCycleTicks {
            cycle_ticks,
            grid_ticks,
        });
    }
    let slot_count = cycle_ticks / grid_ticks;
    let raw_grid_index = round_div_half_away(i128::from(tick), i128::from(grid_ticks))?;
    let grid_index =
        u64::try_from(raw_grid_index).map_err(|_| GrooveSpecError::ArithmeticOverflow {
            context: "网格索引超出范围",
        })?;
    let grid_tick =
        grid_index
            .checked_mul(grid_ticks)
            .ok_or(GrooveSpecError::ArithmeticOverflow {
                context: "网格拍点计算溢出",
            })?;
    let signed_offset = i128::from(tick) - i128::from(grid_tick);
    let offset_i64 =
        i64::try_from(signed_offset).map_err(|_| GrooveSpecError::ArithmeticOverflow {
            context: "时值偏移超出范围",
        })?;
    let cycle_index = grid_index / slot_count;
    let slot_index = grid_index % slot_count;
    Ok((cycle_index, slot_index, offset_i64))
}

pub fn extract_groove_template(
    reference_notes: &[MidiNoteEvent],
    config: &GrooveConfig,
    baseline_velocity: u8,
) -> Result<GrooveTemplate, GrooveSpecError> {
    let slot_count = config.slot_count()?;
    if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&baseline_velocity) {
        return Err(GrooveSpecError::InvalidBaselineVelocity { baseline_velocity });
    }
    validate_notes(reference_notes)?;

    let mut accumulators: BTreeMap<u64, SlotAccumulator> = BTreeMap::new();
    for note in reference_notes {
        let (_, slot_index, offset_ticks) =
            nearest_grid_slot(note.tick, config.grid_ticks, config.cycle_ticks)?;
        if offset_ticks.unsigned_abs() > config.capture_window_ticks {
            continue;
        }
        let entry = accumulators.entry(slot_index).or_default();
        entry.timing_offset_sum = entry
            .timing_offset_sum
            .checked_add(i128::from(offset_ticks))
            .ok_or(GrooveSpecError::ArithmeticOverflow {
                context: "累计时值偏移溢出",
            })?;
        entry.velocity_sum = entry
            .velocity_sum
            .checked_add(u64::from(note.velocity))
            .ok_or(GrooveSpecError::ArithmeticOverflow {
                context: "累计力度溢出",
            })?;
        entry.count = entry
            .count
            .checked_add(1)
            .ok_or(GrooveSpecError::ArithmeticOverflow {
                context: "累计样本数溢出",
            })?;
    }

    let mut slots = BTreeMap::new();
    for (slot_index, acc) in accumulators {
        if acc.count == 0 {
            continue;
        }
        let denom = i128::from(acc.count);
        let avg_offset_i128 = round_div_half_away(acc.timing_offset_sum, denom)?;
        let avg_offset =
            i64::try_from(avg_offset_i128).map_err(|_| GrooveSpecError::ArithmeticOverflow {
                context: "平均时值偏移超出范围",
            })?;
        let avg_velocity_i128 = round_div_half_away(i128::from(acc.velocity_sum), denom)?;
        let target_velocity = clamp_velocity(avg_velocity_i128, MIN_VELOCITY, MAX_VELOCITY);
        let velocity_delta = i16::from(target_velocity) - i16::from(baseline_velocity);
        slots.insert(
            slot_index,
            GrooveSlot {
                slot_index,
                timing_offset_ticks: avg_offset,
                velocity_delta,
                target_velocity,
                sample_count: acc.count,
            },
        );
    }

    let template = GrooveTemplate {
        ppq: config.ppq,
        grid_ticks: config.grid_ticks,
        cycle_ticks: config.cycle_ticks,
        slot_count,
        baseline_velocity,
        slots,
    };
    template.validate()?;
    Ok(template)
}

pub fn apply_groove_template(
    notes: &[MidiNoteEvent],
    template: &GrooveTemplate,
    config: &GrooveConfig,
) -> Result<GrooveApplyReport, GrooveSpecError> {
    config.validate()?;
    template.validate()?;
    validate_notes(notes)?;

    if config.ppq != template.ppq {
        return Err(GrooveSpecError::IncompatibleConfig {
            reason: "配置与模板的每四分音符脉冲数不一致",
        });
    }
    if config.grid_ticks != template.grid_ticks {
        return Err(GrooveSpecError::IncompatibleConfig {
            reason: "配置与模板的网格步长不一致",
        });
    }
    if config.cycle_ticks != template.cycle_ticks {
        return Err(GrooveSpecError::IncompatibleConfig {
            reason: "配置与模板的周期长度不一致",
        });
    }

    let mut grooved_notes = Vec::with_capacity(notes.len());
    let mut matched_count = 0usize;
    let mut unmatched_count = 0usize;
    let mut max_abs_timing_shift_ticks = 0u64;
    let mut clamped_velocity_count = 0usize;
    let mut clamped_tick_zero_count = 0usize;

    for note in notes {
        let (cycle_index, slot_index, _) =
            nearest_grid_slot(note.tick, config.grid_ticks, config.cycle_ticks)?;
        if let Some(slot) = template.slots.get(&slot_index) {
            matched_count += 1;
            let cycle_base = i128::from(cycle_index) * i128::from(config.cycle_ticks);
            let slot_base = cycle_base + i128::from(slot_index) * i128::from(config.grid_ticks);
            let raw_target_tick = slot_base + i128::from(slot.timing_offset_ticks);
            let timing_diff = raw_target_tick - i128::from(note.tick);
            let scaled_timing_shift = round_div_half_away(
                timing_diff * i128::from(config.timing_strength_pct),
                i128::from(MAX_STRENGTH_PCT),
            )?;
            let raw_quantized_tick = i128::from(note.tick) + scaled_timing_shift;
            let quantized_tick = if raw_quantized_tick < 0 {
                clamped_tick_zero_count += 1;
                0
            } else {
                u64::try_from(raw_quantized_tick).map_err(|_| {
                    GrooveSpecError::ArithmeticOverflow {
                        context: "量化拍点超出范围",
                    }
                })?
            };
            let timing_delta_i128 = i128::from(quantized_tick) - i128::from(note.tick);
            let timing_delta_ticks = i64::try_from(timing_delta_i128).map_err(|_| {
                GrooveSpecError::ArithmeticOverflow {
                    context: "应用时值偏移超出范围",
                }
            })?;
            let abs_shift = timing_delta_ticks.unsigned_abs();
            if abs_shift > max_abs_timing_shift_ticks {
                max_abs_timing_shift_ticks = abs_shift;
            }

            let vel_diff = i128::from(slot.target_velocity) - i128::from(note.velocity);
            let scaled_vel_shift = round_div_half_away(
                vel_diff * i128::from(config.velocity_strength_pct),
                i128::from(MAX_STRENGTH_PCT),
            )?;
            let raw_velocity = i128::from(note.velocity) + scaled_vel_shift;
            let applied_velocity =
                clamp_velocity(raw_velocity, config.velocity_floor, config.velocity_ceil);
            if i128::from(applied_velocity) != raw_velocity {
                clamped_velocity_count += 1;
            }
            let velocity_delta = i16::from(applied_velocity) - i16::from(note.velocity);

            grooved_notes.push(GroovedNote {
                id: note.id,
                original_tick: note.tick,
                quantized_tick,
                original_velocity: note.velocity,
                applied_velocity,
                cycle_index,
                slot_index,
                timing_delta_ticks,
                velocity_delta,
                matched_slot: true,
            });
        } else {
            unmatched_count += 1;
            grooved_notes.push(GroovedNote {
                id: note.id,
                original_tick: note.tick,
                quantized_tick: note.tick,
                original_velocity: note.velocity,
                applied_velocity: note.velocity,
                cycle_index,
                slot_index,
                timing_delta_ticks: 0,
                velocity_delta: 0,
                matched_slot: false,
            });
        }
    }

    grooved_notes.sort_by_key(|note| (note.quantized_tick, note.id));

    Ok(GrooveApplyReport {
        notes: grooved_notes,
        matched_count,
        unmatched_count,
        max_abs_timing_shift_ticks,
        clamped_velocity_count,
        clamped_tick_zero_count,
    })
}

fn validate_notes(notes: &[MidiNoteEvent]) -> Result<(), GrooveSpecError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.velocity) {
            return Err(GrooveSpecError::InvalidNoteVelocity {
                note_id: note.id,
                velocity: note.velocity,
            });
        }
        if !seen_ids.insert(note.id) {
            return Err(GrooveSpecError::DuplicateNoteId { note_id: note.id });
        }
    }
    Ok(())
}

fn clamp_velocity(value: i128, floor: u8, ceil: u8) -> u8 {
    let lower = i128::from(floor);
    let upper = i128::from(ceil);
    if value < lower {
        floor
    } else if value > upper {
        ceil
    } else {
        value as u8
    }
}

fn scale_u64(
    value: u64,
    numerator: i128,
    denominator: i128,
    context: &'static str,
) -> Result<u64, GrooveSpecError> {
    let scaled_product = i128::from(value)
        .checked_mul(numerator)
        .ok_or(GrooveSpecError::ArithmeticOverflow { context })?;
    let rounded = round_div_half_away(scaled_product, denominator)?;
    u64::try_from(rounded).map_err(|_| GrooveSpecError::ArithmeticOverflow { context })
}

fn scale_i64(
    value: i64,
    numerator: i128,
    denominator: i128,
    context: &'static str,
) -> Result<i64, GrooveSpecError> {
    let scaled_product = i128::from(value)
        .checked_mul(numerator)
        .ok_or(GrooveSpecError::ArithmeticOverflow { context })?;
    let rounded = round_div_half_away(scaled_product, denominator)?;
    i64::try_from(rounded).map_err(|_| GrooveSpecError::ArithmeticOverflow { context })
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
