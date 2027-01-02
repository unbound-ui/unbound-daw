use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_BARS: u32 = 999;
const MAX_BEATS_PER_BAR: u8 = 16;
const SIXTEENTHS_PER_BEAT: u64 = 4;
const MAX_WEIGHT: u16 = 1000;
const PERMILLE_BASE: u32 = 1000;
const DEFAULT_GROUP_NAME: &str = "默认组";
const MAX_HISTORY_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionError {
    InvalidBeatsPerBar {
        value: u8,
    },
    InvalidDuration {
        bars: u32,
        beats: u8,
        sixteenths: u8,
    },
    InvalidWeight {
        field: &'static str,
        value: u16,
    },
    ZeroProbabilityWeight,
    EmptyClipId,
    EmptyGroupName,
    SlotNotFound {
        slot_index: usize,
    },
    SlotEmpty {
        slot_index: usize,
    },
    SlotAlreadyOccupied {
        slot_index: usize,
    },
    GroupNotFound {
        group: String,
    },
    EmptyGroup {
        group: String,
    },
    NoOtherClipInGroup {
        group: String,
        current_slot: usize,
    },
    TargetSlotNotInGroup {
        group: String,
        target_slot: usize,
    },
    NoActiveClip,
    TargetExceedsClipLength,
    ArithmeticOverflow,
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBeatsPerBar { value } => {
                write!(
                    f,
                    "每小节拍数无效：{value}，允许范围为 1 至 {MAX_BEATS_PER_BAR}"
                )
            }
            Self::InvalidDuration {
                bars,
                beats,
                sixteenths,
            } => {
                write!(
                    f,
                    "后续动作触发时长无效：bars={bars}, beats={beats}, sixteenths={sixteenths}"
                )
            }
            Self::InvalidWeight { field, value } => {
                write!(
                    f,
                    "概率权重字段 {field} 超出范围：{value}，允许范围为 0 至 {MAX_WEIGHT}"
                )
            }
            Self::ZeroProbabilityWeight => {
                write!(f, "双动作概率权重之和不能为零")
            }
            Self::EmptyClipId => {
                write!(f, "片段标识不能为空")
            }
            Self::EmptyGroupName => {
                write!(f, "片段组名称不能为空")
            }
            Self::SlotNotFound { slot_index } => {
                write!(f, "未找到槽位索引：{slot_index}")
            }
            Self::SlotEmpty { slot_index } => {
                write!(f, "槽位 {slot_index} 当前为空，无法触发或跳转")
            }
            Self::SlotAlreadyOccupied { slot_index } => {
                write!(f, "槽位 {slot_index} 已被占用")
            }
            Self::GroupNotFound { group } => {
                write!(f, "未找到片段组：{group}")
            }
            Self::EmptyGroup { group } => {
                write!(f, "片段组 {group} 内没有可用片段")
            }
            Self::NoOtherClipInGroup {
                group,
                current_slot,
            } => {
                write!(
                    f,
                    "片段组 {group} 中除当前槽位 {current_slot} 外没有其他可用片段"
                )
            }
            Self::TargetSlotNotInGroup { group, target_slot } => {
                write!(f, "目标槽位 {target_slot} 不属于片段组 {group}")
            }
            Self::NoActiveClip => {
                write!(f, "当前没有正在播放的激活片段")
            }
            Self::TargetExceedsClipLength => {
                write!(f, "触发时长必须大于零且与片段长度匹配")
            }
            Self::ArithmeticOverflow => {
                write!(f, "小节计数运算发生溢出")
            }
        }
    }
}

impl std::error::Error for FollowActionError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FollowActionDuration {
    pub bars: u32,
    pub beats: u8,
    pub sixteenths: u8,
}

impl FollowActionDuration {
    pub fn new(bars: u32, beats: u8, sixteenths: u8) -> Result<Self, FollowActionError> {
        if bars > MAX_BARS || beats >= MAX_BEATS_PER_BAR || sixteenths >= SIXTEENTHS_PER_BEAT as u8
        {
            return Err(FollowActionError::InvalidDuration {
                bars,
                beats,
                sixteenths,
            });
        }
        if bars == 0 && beats == 0 && sixteenths == 0 {
            return Err(FollowActionError::InvalidDuration {
                bars,
                beats,
                sixteenths,
            });
        }
        Ok(Self {
            bars,
            beats,
            sixteenths,
        })
    }

    pub fn bars_only(bars: u32) -> Result<Self, FollowActionError> {
        Self::new(bars, 0, 0)
    }

    pub fn to_sixteenths(self, beats_per_bar: u8) -> Result<u64, FollowActionError> {
        validate_beats_per_bar(beats_per_bar)?;
        let sixteenths_per_bar = u64::from(beats_per_bar)
            .checked_mul(SIXTEENTHS_PER_BEAT)
            .ok_or(FollowActionError::ArithmeticOverflow)?;
        let bar_part = u64::from(self.bars)
            .checked_mul(sixteenths_per_bar)
            .ok_or(FollowActionError::ArithmeticOverflow)?;
        let beat_part = u64::from(self.beats)
            .checked_mul(SIXTEENTHS_PER_BEAT)
            .ok_or(FollowActionError::ArithmeticOverflow)?;
        bar_part
            .checked_add(beat_part)
            .and_then(|v| v.checked_add(u64::from(self.sixteenths)))
            .ok_or(FollowActionError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionTriggerMode {
    Disabled,
    LinkedClipEnd,
    FixedDuration(FollowActionDuration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToIndex(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectedBranch {
    ActionA,
    ActionB,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub action_a: FollowActionKind,
    pub chance_a: u16,
    pub action_b: FollowActionKind,
    pub chance_b: u16,
    pub trigger_mode: FollowActionTriggerMode,
    pub group_name: String,
    pub wrap_around: bool,
}

impl FollowActionSpec {
    pub fn new(
        action_a: FollowActionKind,
        chance_a: u16,
        action_b: FollowActionKind,
        chance_b: u16,
        trigger_mode: FollowActionTriggerMode,
        group_name: impl Into<String>,
        wrap_around: bool,
    ) -> Result<Self, FollowActionError> {
        let group = group_name.into();
        if group.trim().is_empty() {
            return Err(FollowActionError::EmptyGroupName);
        }
        if chance_a > MAX_WEIGHT {
            return Err(FollowActionError::InvalidWeight {
                field: "chance_a",
                value: chance_a,
            });
        }
        if chance_b > MAX_WEIGHT {
            return Err(FollowActionError::InvalidWeight {
                field: "chance_b",
                value: chance_b,
            });
        }
        if trigger_mode != FollowActionTriggerMode::Disabled
            && u32::from(chance_a) + u32::from(chance_b) == 0
        {
            return Err(FollowActionError::ZeroProbabilityWeight);
        }
        Ok(Self {
            action_a,
            chance_a,
            action_b,
            chance_b,
            trigger_mode,
            group_name: group,
            wrap_around,
        })
    }

    pub fn single(
        action: FollowActionKind,
        trigger_mode: FollowActionTriggerMode,
    ) -> Result<Self, FollowActionError> {
        Self::new(
            action,
            MAX_WEIGHT,
            FollowActionKind::NoAction,
            0,
            trigger_mode,
            DEFAULT_GROUP_NAME,
            true,
        )
    }

    pub fn total_weight(&self) -> u32 {
        u32::from(self.chance_a) + u32::from(self.chance_b)
    }

    pub fn normalized_permille(&self) -> Result<(u16, u16), FollowActionError> {
        let total = self.total_weight();
        if total == 0 {
            return Err(FollowActionError::ZeroProbabilityWeight);
        }
        let a = (u32::from(self.chance_a) * PERMILLE_BASE) / total;
        let b = PERMILLE_BASE.saturating_sub(a);
        Ok((a as u16, b as u16))
    }

    pub fn select_branch(
        &self,
        seed: u64,
    ) -> Result<(SelectedBranch, FollowActionKind), FollowActionError> {
        let total = self.total_weight();
        if total == 0 {
            return Err(FollowActionError::ZeroProbabilityWeight);
        }
        let mixed = mix_u64(seed);
        let roll = (mixed % u64::from(total)) as u32;
        if roll < u32::from(self.chance_a) {
            Ok((SelectedBranch::ActionA, self.action_a))
        } else {
            Ok((SelectedBranch::ActionB, self.action_b))
        }
    }

    pub fn target_sixteenths(
        &self,
        beats_per_bar: u8,
        clip_length_sixteenths: u64,
    ) -> Result<Option<u64>, FollowActionError> {
        validate_beats_per_bar(beats_per_bar)?;
        match self.trigger_mode {
            FollowActionTriggerMode::Disabled => Ok(None),
            FollowActionTriggerMode::LinkedClipEnd => {
                if clip_length_sixteenths == 0 {
                    return Err(FollowActionError::TargetExceedsClipLength);
                }
                Ok(Some(clip_length_sixteenths))
            }
            FollowActionTriggerMode::FixedDuration(duration) => {
                let target = duration.to_sixteenths(beats_per_bar)?;
                Ok(Some(target))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerEvaluation {
    pub triggered: bool,
    pub elapsed_sixteenths: u64,
    pub overshoot_sixteenths: u64,
}

pub fn evaluate_trigger(
    current_elapsed: u64,
    delta_sixteenths: u64,
    target_sixteenths: u64,
) -> Result<TriggerEvaluation, FollowActionError> {
    if target_sixteenths == 0 {
        return Err(FollowActionError::TargetExceedsClipLength);
    }
    let next_elapsed = current_elapsed
        .checked_add(delta_sixteenths)
        .ok_or(FollowActionError::ArithmeticOverflow)?;
    if next_elapsed >= target_sixteenths {
        Ok(TriggerEvaluation {
            triggered: true,
            elapsed_sixteenths: next_elapsed,
            overshoot_sixteenths: next_elapsed - target_sixteenths,
        })
    } else {
        Ok(TriggerEvaluation {
            triggered: false,
            elapsed_sixteenths: next_elapsed,
            overshoot_sixteenths: 0,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotState {
    pub slot_index: usize,
    pub clip_id: String,
    pub length_sixteenths: u64,
    pub occupied: bool,
    pub follow_action: Option<FollowActionSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionOutcome {
    ContinueCurrent {
        slot_index: usize,
    },
    StopTrack {
        from_slot: usize,
    },
    LaunchClip {
        from_slot: usize,
        target_slot: usize,
        wrapped: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionResolutionRecord {
    pub sequence: u64,
    pub from_slot: usize,
    pub branch: SelectedBranch,
    pub action: FollowActionKind,
    pub outcome: FollowActionOutcome,
    pub seed_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionSummary {
    pub beats_per_bar: u8,
    pub clip_count: usize,
    pub occupied_clip_count: usize,
    pub group_count: usize,
    pub active_slot: Option<usize>,
    pub elapsed_sixteenths: u64,
    pub trigger_count: u64,
}

#[derive(Debug, Clone)]
pub struct FollowActionEngine {
    beats_per_bar: u8,
    clips: BTreeMap<usize, ClipSlotState>,
    groups: BTreeMap<String, BTreeSet<usize>>,
    active_slot: Option<usize>,
    elapsed_sixteenths: u64,
    trigger_count: u64,
    rng_state: u64,
    history: Vec<FollowActionResolutionRecord>,
}

impl FollowActionEngine {
    pub fn new(beats_per_bar: u8, seed: u64) -> Result<Self, FollowActionError> {
        validate_beats_per_bar(beats_per_bar)?;
        Ok(Self {
            beats_per_bar,
            clips: BTreeMap::new(),
            groups: BTreeMap::new(),
            active_slot: None,
            elapsed_sixteenths: 0,
            trigger_count: 0,
            rng_state: seed,
            history: Vec::new(),
        })
    }

    pub fn beats_per_bar(&self) -> u8 {
        self.beats_per_bar
    }

    pub fn default_group_name() -> &'static str {
        DEFAULT_GROUP_NAME
    }

    pub fn register_clip(
        &mut self,
        slot_index: usize,
        clip_id: impl Into<String>,
        length_sixteenths: u64,
        group_name: impl Into<String>,
        follow_action: Option<FollowActionSpec>,
    ) -> Result<(), FollowActionError> {
        let id = clip_id.into();
        if id.trim().is_empty() {
            return Err(FollowActionError::EmptyClipId);
        }
        let group = group_name.into();
        if group.trim().is_empty() {
            return Err(FollowActionError::EmptyGroupName);
        }
        if length_sixteenths == 0 {
            return Err(FollowActionError::TargetExceedsClipLength);
        }
        if self
            .clips
            .get(&slot_index)
            .is_some_and(|slot| slot.occupied)
        {
            return Err(FollowActionError::SlotAlreadyOccupied { slot_index });
        }
        let slot = ClipSlotState {
            slot_index,
            clip_id: id,
            length_sixteenths,
            occupied: true,
            follow_action,
        };
        self.clips.insert(slot_index, slot);
        self.groups.entry(group).or_default().insert(slot_index);
        Ok(())
    }

    pub fn set_slot_occupied(
        &mut self,
        slot_index: usize,
        occupied: bool,
    ) -> Result<(), FollowActionError> {
        let slot = self
            .clips
            .get_mut(&slot_index)
            .ok_or(FollowActionError::SlotNotFound { slot_index })?;
        slot.occupied = occupied;
        Ok(())
    }

    pub fn update_follow_action(
        &mut self,
        slot_index: usize,
        follow_action: Option<FollowActionSpec>,
    ) -> Result<(), FollowActionError> {
        let slot = self
            .clips
            .get_mut(&slot_index)
            .ok_or(FollowActionError::SlotNotFound { slot_index })?;
        slot.follow_action = follow_action;
        Ok(())
    }

    pub fn launch_slot(&mut self, slot_index: usize) -> Result<(), FollowActionError> {
        let slot = self
            .clips
            .get(&slot_index)
            .ok_or(FollowActionError::SlotNotFound { slot_index })?;
        if !slot.occupied {
            return Err(FollowActionError::SlotEmpty { slot_index });
        }
        self.active_slot = Some(slot_index);
        self.elapsed_sixteenths = 0;
        Ok(())
    }

    pub fn stop(&mut self) {
        self.active_slot = None;
        self.elapsed_sixteenths = 0;
    }

    pub fn active_slot(&self) -> Option<usize> {
        self.active_slot
    }

    pub fn elapsed_sixteenths(&self) -> u64 {
        self.elapsed_sixteenths
    }

    pub fn trigger_count(&self) -> u64 {
        self.trigger_count
    }

    pub fn history(&self) -> &[FollowActionResolutionRecord] {
        &self.history
    }

    pub fn group_occupied_slots(&self, group_name: &str) -> Result<Vec<usize>, FollowActionError> {
        let slots =
            self.groups
                .get(group_name)
                .ok_or_else(|| FollowActionError::GroupNotFound {
                    group: group_name.to_owned(),
                })?;
        let occupied: Vec<usize> = slots
            .iter()
            .copied()
            .filter(|idx| self.clips.get(idx).is_some_and(|c| c.occupied))
            .collect();
        Ok(occupied)
    }

    pub fn resolve_action_target(
        &self,
        from_slot: usize,
        group_name: &str,
        action: FollowActionKind,
        wrap_around: bool,
        seed: u64,
    ) -> Result<FollowActionOutcome, FollowActionError> {
        let occupied = self.group_occupied_slots(group_name)?;
        match action {
            FollowActionKind::NoAction => Ok(FollowActionOutcome::ContinueCurrent {
                slot_index: from_slot,
            }),
            FollowActionKind::Stop => Ok(FollowActionOutcome::StopTrack { from_slot }),
            FollowActionKind::PlayAgain => Ok(FollowActionOutcome::LaunchClip {
                from_slot,
                target_slot: from_slot,
                wrapped: false,
            }),
            FollowActionKind::First => {
                let target =
                    occupied
                        .first()
                        .copied()
                        .ok_or_else(|| FollowActionError::EmptyGroup {
                            group: group_name.to_owned(),
                        })?;
                Ok(FollowActionOutcome::LaunchClip {
                    from_slot,
                    target_slot: target,
                    wrapped: false,
                })
            }
            FollowActionKind::Last => {
                let target =
                    occupied
                        .last()
                        .copied()
                        .ok_or_else(|| FollowActionError::EmptyGroup {
                            group: group_name.to_owned(),
                        })?;
                Ok(FollowActionOutcome::LaunchClip {
                    from_slot,
                    target_slot: target,
                    wrapped: false,
                })
            }
            FollowActionKind::Next => {
                if occupied.is_empty() {
                    return Err(FollowActionError::EmptyGroup {
                        group: group_name.to_owned(),
                    });
                }
                if let Some(pos) = occupied.iter().position(|idx| *idx == from_slot) {
                    if pos + 1 < occupied.len() {
                        Ok(FollowActionOutcome::LaunchClip {
                            from_slot,
                            target_slot: occupied[pos + 1],
                            wrapped: false,
                        })
                    } else if wrap_around {
                        Ok(FollowActionOutcome::LaunchClip {
                            from_slot,
                            target_slot: occupied[0],
                            wrapped: true,
                        })
                    } else {
                        Ok(FollowActionOutcome::StopTrack { from_slot })
                    }
                } else {
                    Err(FollowActionError::TargetSlotNotInGroup {
                        group: group_name.to_owned(),
                        target_slot: from_slot,
                    })
                }
            }
            FollowActionKind::Previous => {
                if occupied.is_empty() {
                    return Err(FollowActionError::EmptyGroup {
                        group: group_name.to_owned(),
                    });
                }
                if let Some(pos) = occupied.iter().position(|idx| *idx == from_slot) {
                    if pos > 0 {
                        Ok(FollowActionOutcome::LaunchClip {
                            from_slot,
                            target_slot: occupied[pos - 1],
                            wrapped: false,
                        })
                    } else if wrap_around {
                        Ok(FollowActionOutcome::LaunchClip {
                            from_slot,
                            target_slot: occupied[occupied.len() - 1],
                            wrapped: true,
                        })
                    } else {
                        Ok(FollowActionOutcome::StopTrack { from_slot })
                    }
                } else {
                    Err(FollowActionError::TargetSlotNotInGroup {
                        group: group_name.to_owned(),
                        target_slot: from_slot,
                    })
                }
            }
            FollowActionKind::Any => {
                if occupied.is_empty() {
                    return Err(FollowActionError::EmptyGroup {
                        group: group_name.to_owned(),
                    });
                }
                let index = (mix_u64(seed) as usize) % occupied.len();
                Ok(FollowActionOutcome::LaunchClip {
                    from_slot,
                    target_slot: occupied[index],
                    wrapped: false,
                })
            }
            FollowActionKind::Other => {
                let others: Vec<usize> = occupied
                    .into_iter()
                    .filter(|idx| *idx != from_slot)
                    .collect();
                if others.is_empty() {
                    return Err(FollowActionError::NoOtherClipInGroup {
                        group: group_name.to_owned(),
                        current_slot: from_slot,
                    });
                }
                let index = (mix_u64(seed) as usize) % others.len();
                Ok(FollowActionOutcome::LaunchClip {
                    from_slot,
                    target_slot: others[index],
                    wrapped: false,
                })
            }
            FollowActionKind::JumpToIndex(target_slot) => {
                if !occupied.contains(&target_slot) {
                    return Err(FollowActionError::TargetSlotNotInGroup {
                        group: group_name.to_owned(),
                        target_slot,
                    });
                }
                Ok(FollowActionOutcome::LaunchClip {
                    from_slot,
                    target_slot,
                    wrapped: false,
                })
            }
        }
    }

    pub fn step_sixteenths(
        &mut self,
        delta_sixteenths: u64,
    ) -> Result<Option<FollowActionResolutionRecord>, FollowActionError> {
        let from_slot = self.active_slot.ok_or(FollowActionError::NoActiveClip)?;
        let slot = self
            .clips
            .get(&from_slot)
            .ok_or(FollowActionError::SlotNotFound {
                slot_index: from_slot,
            })?;
        let Some(spec) = slot.follow_action.clone() else {
            self.elapsed_sixteenths = self
                .elapsed_sixteenths
                .checked_add(delta_sixteenths)
                .ok_or(FollowActionError::ArithmeticOverflow)?;
            return Ok(None);
        };
        let Some(target) = spec.target_sixteenths(self.beats_per_bar, slot.length_sixteenths)?
        else {
            self.elapsed_sixteenths = self
                .elapsed_sixteenths
                .checked_add(delta_sixteenths)
                .ok_or(FollowActionError::ArithmeticOverflow)?;
            return Ok(None);
        };

        let eval = evaluate_trigger(self.elapsed_sixteenths, delta_sixteenths, target)?;
        if !eval.triggered {
            self.elapsed_sixteenths = eval.elapsed_sixteenths;
            return Ok(None);
        }

        let branch_seed = self.next_seed();
        let (branch, action) = spec.select_branch(branch_seed)?;
        let jump_seed = self.next_seed();
        let outcome = self.resolve_action_target(
            from_slot,
            &spec.group_name,
            action,
            spec.wrap_around,
            jump_seed,
        )?;

        match outcome {
            FollowActionOutcome::ContinueCurrent { slot_index } => {
                self.active_slot = Some(slot_index);
                self.elapsed_sixteenths = eval.overshoot_sixteenths;
            }
            FollowActionOutcome::StopTrack { .. } => {
                self.active_slot = None;
                self.elapsed_sixteenths = 0;
            }
            FollowActionOutcome::LaunchClip { target_slot, .. } => {
                self.active_slot = Some(target_slot);
                self.elapsed_sixteenths = eval.overshoot_sixteenths;
            }
        }

        self.trigger_count = self
            .trigger_count
            .checked_add(1)
            .ok_or(FollowActionError::ArithmeticOverflow)?;

        let record = FollowActionResolutionRecord {
            sequence: self.trigger_count,
            from_slot,
            branch,
            action,
            outcome,
            seed_used: branch_seed,
        };
        if self.history.len() >= MAX_HISTORY_LEN {
            self.history.remove(0);
        }
        self.history.push(record.clone());
        Ok(Some(record))
    }

    pub fn summary(&self) -> FollowActionSummary {
        let occupied_clip_count = self.clips.values().filter(|c| c.occupied).count();
        FollowActionSummary {
            beats_per_bar: self.beats_per_bar,
            clip_count: self.clips.len(),
            occupied_clip_count,
            group_count: self.groups.len(),
            active_slot: self.active_slot,
            elapsed_sixteenths: self.elapsed_sixteenths,
            trigger_count: self.trigger_count,
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.rng_state = mix_u64(self.rng_state.wrapping_add(0x9e37_79b9_7f4a_7c15));
        self.rng_state
    }
}

fn validate_beats_per_bar(beats_per_bar: u8) -> Result<(), FollowActionError> {
    if beats_per_bar == 0 || beats_per_bar > MAX_BEATS_PER_BAR {
        return Err(FollowActionError::InvalidBeatsPerBar {
            value: beats_per_bar,
        });
    }
    Ok(())
}

fn mix_u64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests;
