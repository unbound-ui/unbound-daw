use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9_600;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 300_000;
const PERMILLE_SCALE: u32 = 1_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidCustomQuantTicks {
        ticks: u64,
    },
    InvalidOriginTick {
        origin_tick: u64,
        trigger_tick: u64,
    },
    NumericOverflow {
        context: String,
    },
    EmptySceneId,
    EmptySceneName {
        scene_id: String,
    },
    DuplicateSceneId {
        scene_id: String,
    },
    DuplicateOrderIndex {
        order_index: usize,
        first_scene_id: String,
        second_scene_id: String,
    },
    NonContiguousOrderIndex {
        expected: usize,
        actual: usize,
        scene_id: String,
    },
    EmptySceneList,
    SceneNotFound {
        scene_id: String,
    },
    InvalidTempoBpmMilli {
        scene_id: String,
        bpm_milli: u32,
    },
    InvalidFollowActionSlots {
        scene_id: String,
    },
    ZeroFollowActionWeightSum {
        scene_id: String,
    },
    InvalidFollowActionTiming {
        scene_id: String,
    },
    InvalidProbabilityRoll {
        roll_permille: u32,
    },
    InvalidFollowChainDepth {
        depth: usize,
    },
}

impl SceneSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq { ppq } => {
                format!("每四分音符刻度值（PPQ）越界：{ppq}，有效范围为 {MIN_PPQ}..={MAX_PPQ}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号非法：{numerator}/{denominator}，分子需在 1..=32 且分母需为 1/2/4/8/16/32"
                )
            }
            Self::InvalidCustomQuantTicks { ticks } => {
                format!("自定义量化网格刻度非法：{ticks}，必须大于 0")
            }
            Self::InvalidOriginTick {
                origin_tick,
                trigger_tick,
            } => {
                format!("触发刻度 {trigger_tick} 早于网格基准刻度 {origin_tick}")
            }
            Self::NumericOverflow { context } => {
                format!("数值计算溢出：{context}")
            }
            Self::EmptySceneId => String::from("场景标识不能为空"),
            Self::EmptySceneName { scene_id } => {
                format!("场景「{scene_id}」的显示名称不能为空")
            }
            Self::DuplicateSceneId { scene_id } => {
                format!("存在重复的场景标识：「{scene_id}」")
            }
            Self::DuplicateOrderIndex {
                order_index,
                first_scene_id,
                second_scene_id,
            } => {
                format!(
                    "场景排序索引 {order_index} 重复：「{first_scene_id}」与「{second_scene_id}」"
                )
            }
            Self::NonContiguousOrderIndex {
                expected,
                actual,
                scene_id,
            } => {
                format!("场景「{scene_id}」排序索引不连续：期望 {expected}，实际 {actual}")
            }
            Self::EmptySceneList => String::from("场景列表不能为空"),
            Self::SceneNotFound { scene_id } => {
                format!("未找到场景：「{scene_id}」")
            }
            Self::InvalidTempoBpmMilli {
                scene_id,
                bpm_milli,
            } => {
                format!(
                    "场景「{scene_id}」速度值（毫 BPM）越界：{bpm_milli}，有效范围为 {MIN_BPM_MILLI}..={MAX_BPM_MILLI}"
                )
            }
            Self::InvalidFollowActionSlots { scene_id } => {
                format!("场景「{scene_id}」启用了跟进动作，但未配置任何候选动作槽位")
            }
            Self::ZeroFollowActionWeightSum { scene_id } => {
                format!("场景「{scene_id}」的跟进动作概率权重总和必须大于 0")
            }
            Self::InvalidFollowActionTiming { scene_id } => {
                format!("场景「{scene_id}」启用了跟进动作，但触发时长不能为 0")
            }
            Self::InvalidProbabilityRoll { roll_permille } => {
                format!(
                    "随机抽取千分比越界：{roll_permille}，有效范围为 0..={}",
                    PERMILLE_SCALE - 1
                )
            }
            Self::InvalidFollowChainDepth { depth } => {
                format!("最大跟进跳转链深度非法：{depth}，必须大于 0")
            }
        }
    }
}

impl fmt::Display for SceneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for SceneSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub scene_id: Option<String>,
    pub field: String,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), SceneSpecError> {
        let valid_denominator = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denominator {
            return Err(SceneSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn beat_ticks(&self, ppq: u32) -> Result<u64, SceneSpecError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let quarter_ticks = u64::from(ppq);
        let scaled =
            quarter_ticks
                .checked_mul(4)
                .ok_or_else(|| SceneSpecError::NumericOverflow {
                    context: String::from("计算单拍刻度"),
                })?;
        Ok(scaled / u64::from(self.denominator))
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, SceneSpecError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or_else(|| SceneSpecError::NumericOverflow {
                context: String::from("计算小节刻度"),
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchQuantization {
    None,
    EightBars,
    FourBars,
    TwoBars,
    OneBar,
    HalfNote,
    QuarterNote,
    EighthNote,
    SixteenthNote,
    TripletQuarter,
    TripletEighth,
    CustomTicks { ticks: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchRoundingMode {
    NextGrid,
    NearestGrid,
    Immediate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchGridAlignment {
    pub trigger_tick: u64,
    pub scheduled_tick: u64,
    pub wait_ticks: u64,
    pub wait_bars_floor: u64,
    pub step_ticks: u64,
}

pub fn validate_ppq(ppq: u32) -> Result<(), SceneSpecError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(SceneSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

pub fn quantization_step_ticks(
    quant: LaunchQuantization,
    time_sig: TimeSignature,
    ppq: u32,
) -> Result<u64, SceneSpecError> {
    validate_ppq(ppq)?;
    time_sig.validate()?;
    let quarter = u64::from(ppq);
    let bar = time_sig.bar_ticks(ppq)?;
    let step = match quant {
        LaunchQuantization::None => 0,
        LaunchQuantization::EightBars => {
            bar.checked_mul(8)
                .ok_or_else(|| SceneSpecError::NumericOverflow {
                    context: String::from("八小节量化步长"),
                })?
        }
        LaunchQuantization::FourBars => {
            bar.checked_mul(4)
                .ok_or_else(|| SceneSpecError::NumericOverflow {
                    context: String::from("四小节量化步长"),
                })?
        }
        LaunchQuantization::TwoBars => {
            bar.checked_mul(2)
                .ok_or_else(|| SceneSpecError::NumericOverflow {
                    context: String::from("两小节量化步长"),
                })?
        }
        LaunchQuantization::OneBar => bar,
        LaunchQuantization::HalfNote => {
            quarter
                .checked_mul(2)
                .ok_or_else(|| SceneSpecError::NumericOverflow {
                    context: String::from("二分音符量化步长"),
                })?
        }
        LaunchQuantization::QuarterNote => quarter,
        LaunchQuantization::EighthNote => (quarter / 2).max(1),
        LaunchQuantization::SixteenthNote => (quarter / 4).max(1),
        LaunchQuantization::TripletQuarter => {
            let two_quarters =
                quarter
                    .checked_mul(2)
                    .ok_or_else(|| SceneSpecError::NumericOverflow {
                        context: String::from("四分三连音量化步长"),
                    })?;
            (two_quarters / 3).max(1)
        }
        LaunchQuantization::TripletEighth => (quarter / 3).max(1),
        LaunchQuantization::CustomTicks { ticks } => {
            if ticks == 0 {
                return Err(SceneSpecError::InvalidCustomQuantTicks { ticks });
            }
            ticks
        }
    };
    Ok(step)
}

pub fn align_launch_tick(
    trigger_tick: u64,
    origin_tick: u64,
    quant: LaunchQuantization,
    rounding: LaunchRoundingMode,
    time_sig: TimeSignature,
    ppq: u32,
) -> Result<LaunchGridAlignment, SceneSpecError> {
    if trigger_tick < origin_tick {
        return Err(SceneSpecError::InvalidOriginTick {
            origin_tick,
            trigger_tick,
        });
    }
    let step_ticks = quantization_step_ticks(quant, time_sig, ppq)?;
    let bar_ticks = time_sig.bar_ticks(ppq)?;
    if step_ticks == 0 || matches!(rounding, LaunchRoundingMode::Immediate) {
        return Ok(LaunchGridAlignment {
            trigger_tick,
            scheduled_tick: trigger_tick,
            wait_ticks: 0,
            wait_bars_floor: 0,
            step_ticks,
        });
    }
    let elapsed = trigger_tick - origin_tick;
    let remainder = elapsed % step_ticks;
    let scheduled_offset = if remainder == 0 {
        elapsed
    } else {
        match rounding {
            LaunchRoundingMode::NextGrid => {
                let delta = step_ticks - remainder;
                elapsed
                    .checked_add(delta)
                    .ok_or_else(|| SceneSpecError::NumericOverflow {
                        context: String::from("下一网格点对齐"),
                    })?
            }
            LaunchRoundingMode::NearestGrid => {
                let half = step_ticks / 2;
                if remainder < half {
                    elapsed - remainder
                } else {
                    let delta = step_ticks - remainder;
                    elapsed
                        .checked_add(delta)
                        .ok_or_else(|| SceneSpecError::NumericOverflow {
                            context: String::from("最近网格点对齐"),
                        })?
                }
            }
            LaunchRoundingMode::Immediate => elapsed,
        }
    };
    let scheduled_tick = origin_tick.checked_add(scheduled_offset).ok_or_else(|| {
        SceneSpecError::NumericOverflow {
            context: String::from("目标触发刻度计算"),
        }
    })?;
    let wait_ticks = scheduled_tick.saturating_sub(trigger_tick);
    let wait_bars_floor = if bar_ticks > 0 {
        wait_ticks / bar_ticks
    } else {
        0
    };
    Ok(LaunchGridAlignment {
        trigger_tick,
        scheduled_tick,
        wait_ticks,
        wait_bars_floor,
        step_ticks,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionTarget {
    NoAction,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    AnyOther,
    JumpToScene { target_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionSlot {
    pub target: FollowActionTarget,
    pub weight: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowActionTiming {
    pub bars: u32,
    pub beats: u32,
    pub sixteenths: u32,
}

impl FollowActionTiming {
    pub fn is_zero(&self) -> bool {
        self.bars == 0 && self.beats == 0 && self.sixteenths == 0
    }

    pub fn to_ticks(&self, time_sig: TimeSignature, ppq: u32) -> Result<u64, SceneSpecError> {
        let bar_ticks = time_sig.bar_ticks(ppq)?;
        let beat_ticks = time_sig.beat_ticks(ppq)?;
        let sixteenth_ticks = (u64::from(ppq) / 4).max(1);
        let bars_part = bar_ticks.checked_mul(u64::from(self.bars)).ok_or_else(|| {
            SceneSpecError::NumericOverflow {
                context: String::from("跟进动作小节时长"),
            }
        })?;
        let beats_part = beat_ticks
            .checked_mul(u64::from(self.beats))
            .ok_or_else(|| SceneSpecError::NumericOverflow {
                context: String::from("跟进动作拍数时长"),
            })?;
        let sixteenths_part = sixteenth_ticks
            .checked_mul(u64::from(self.sixteenths))
            .ok_or_else(|| SceneSpecError::NumericOverflow {
                context: String::from("跟进动作十六分音符时长"),
            })?;
        bars_part
            .checked_add(beats_part)
            .and_then(|v| v.checked_add(sixteenths_part))
            .ok_or_else(|| SceneSpecError::NumericOverflow {
                context: String::from("跟进动作总时长"),
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionRule {
    pub enabled: bool,
    pub timing: FollowActionTiming,
    pub slots: Vec<FollowActionSlot>,
    pub require_valid_target: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionProbability {
    pub slot_index: usize,
    pub target: FollowActionTarget,
    pub weight: u32,
    pub probability_permille: u32,
    pub cumulative_permille: u32,
}

pub fn normalize_follow_action_weights(
    scene_id: &str,
    rule: &FollowActionRule,
) -> Result<Vec<FollowActionProbability>, SceneSpecError> {
    if !rule.enabled {
        return Ok(Vec::new());
    }
    if rule.slots.is_empty() {
        return Err(SceneSpecError::InvalidFollowActionSlots {
            scene_id: String::from(scene_id),
        });
    }
    let mut total_weight: u128 = 0;
    for slot in &rule.slots {
        total_weight = total_weight
            .checked_add(u128::from(slot.weight))
            .ok_or_else(|| SceneSpecError::NumericOverflow {
                context: String::from("跟进动作权重求和"),
            })?;
    }
    if total_weight == 0 {
        return Err(SceneSpecError::ZeroFollowActionWeightSum {
            scene_id: String::from(scene_id),
        });
    }
    let scale = u128::from(PERMILLE_SCALE);
    let mut base_permilles: Vec<u32> = Vec::with_capacity(rule.slots.len());
    let mut remainders: Vec<(u128, usize)> = Vec::with_capacity(rule.slots.len());
    let mut assigned_sum: u32 = 0;
    for (idx, slot) in rule.slots.iter().enumerate() {
        let numerator = u128::from(slot.weight) * scale;
        let base = (numerator / total_weight) as u32;
        let rem = numerator % total_weight;
        base_permilles.push(base);
        remainders.push((rem, idx));
        assigned_sum = assigned_sum.saturating_add(base);
    }
    let mut missing = PERMILLE_SCALE.saturating_sub(assigned_sum) as usize;
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut cursor = 0;
    while missing > 0 && !remainders.is_empty() {
        let target_idx = remainders[cursor].1;
        if rule.slots[target_idx].weight > 0 {
            base_permilles[target_idx] = base_permilles[target_idx].saturating_add(1);
            missing -= 1;
        }
        cursor = (cursor + 1) % remainders.len();
    }
    let mut result = Vec::with_capacity(rule.slots.len());
    let mut cumulative: u32 = 0;
    for (idx, slot) in rule.slots.iter().enumerate() {
        let permille = base_permilles[idx];
        cumulative = cumulative.saturating_add(permille);
        result.push(FollowActionProbability {
            slot_index: idx,
            target: slot.target.clone(),
            weight: slot.weight,
            probability_permille: permille,
            cumulative_permille: cumulative,
        });
    }
    Ok(result)
}

pub fn select_follow_action_deterministic(
    scene_id: &str,
    rule: &FollowActionRule,
    roll_permille: u32,
) -> Result<Option<FollowActionTarget>, SceneSpecError> {
    if roll_permille >= PERMILLE_SCALE {
        return Err(SceneSpecError::InvalidProbabilityRoll { roll_permille });
    }
    if !rule.enabled {
        return Ok(None);
    }
    let probs = normalize_follow_action_weights(scene_id, rule)?;
    for item in probs {
        if item.probability_permille > 0 && roll_permille < item.cumulative_permille {
            return Ok(Some(item.target));
        }
    }
    Ok(None)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneStatus {
    Active,
    Standby,
    Disabled,
    Archived,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneEntry {
    pub id: String,
    pub name: String,
    pub order_index: usize,
    pub status: SceneStatus,
    pub quant_override: Option<LaunchQuantization>,
    pub tempo_bpm_milli: Option<u32>,
    pub time_sig_override: Option<TimeSignature>,
    pub follow_action: Option<FollowActionRule>,
    pub lock_jump_source: bool,
    pub max_auto_repeats: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneGridSpec {
    pub spec_version: u32,
    pub ppq: u32,
    pub default_time_sig: TimeSignature,
    pub global_quant: LaunchQuantization,
    pub default_rounding: LaunchRoundingMode,
    pub allow_cross_disabled_jump: bool,
    pub allow_self_loop: bool,
    pub max_follow_chain_depth: usize,
    pub scenes: Vec<SceneEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneJumpEdge {
    pub from_scene_id: String,
    pub to_scene_id: String,
    pub probability_permille: u32,
    pub legal: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneValidationReport {
    pub is_valid: bool,
    pub scene_count: usize,
    pub active_scene_count: usize,
    pub issues: Vec<ValidationIssue>,
    pub jump_edges: Vec<SceneJumpEdge>,
    pub reachable_scene_ids: BTreeSet<String>,
    pub unreachable_scene_ids: BTreeSet<String>,
    pub has_absorbing_cycle: bool,
    pub spec_fingerprint_fnv1a64: u64,
}

pub fn resolve_scene_target(
    spec: &SceneGridSpec,
    source_index: usize,
    target: &FollowActionTarget,
) -> Result<Vec<String>, SceneSpecError> {
    if source_index >= spec.scenes.len() {
        return Err(SceneSpecError::SceneNotFound {
            scene_id: format!("索引#{source_index}"),
        });
    }
    let resolved = match target {
        FollowActionTarget::NoAction | FollowActionTarget::Stop => Vec::new(),
        FollowActionTarget::PlayAgain => vec![spec.scenes[source_index].id.clone()],
        FollowActionTarget::Previous => {
            if source_index > 0 {
                vec![spec.scenes[source_index - 1].id.clone()]
            } else {
                Vec::new()
            }
        }
        FollowActionTarget::Next => {
            if source_index + 1 < spec.scenes.len() {
                vec![spec.scenes[source_index + 1].id.clone()]
            } else {
                Vec::new()
            }
        }
        FollowActionTarget::First => match spec.scenes.first() {
            Some(scene) => vec![scene.id.clone()],
            None => Vec::new(),
        },
        FollowActionTarget::Last => match spec.scenes.last() {
            Some(scene) => vec![scene.id.clone()],
            None => Vec::new(),
        },
        FollowActionTarget::AnyOther => spec
            .scenes
            .iter()
            .enumerate()
            .filter(|(idx, s)| *idx != source_index && s.status == SceneStatus::Active)
            .map(|(_, s)| s.id.clone())
            .collect(),
        FollowActionTarget::JumpToScene { target_id } => vec![target_id.clone()],
    };
    Ok(resolved)
}

pub fn validate_scene_jump(
    spec: &SceneGridSpec,
    from_id: &str,
    to_id: &str,
) -> Result<SceneJumpEdge, SceneSpecError> {
    let from_scene = spec
        .scenes
        .iter()
        .find(|s| s.id == from_id)
        .ok_or_else(|| SceneSpecError::SceneNotFound {
            scene_id: String::from(from_id),
        })?;
    let to_scene = spec.scenes.iter().find(|s| s.id == to_id);
    let (legal, reason) = match to_scene {
        None => (false, format!("目标场景「{to_id}」不存在")),
        Some(target) => {
            if from_scene.lock_jump_source && from_scene.id != target.id {
                (
                    false,
                    format!("源场景「{from_id}」已锁定跳转来源，不允许跳出"),
                )
            } else if from_scene.id == target.id && !spec.allow_self_loop {
                (false, format!("策略禁止场景「{from_id}」自循环跳转"))
            } else if target.status == SceneStatus::Archived {
                (false, format!("目标场景「{to_id}」已归档，禁止跳转"))
            } else if target.status == SceneStatus::Disabled && !spec.allow_cross_disabled_jump {
                (
                    false,
                    format!("目标场景「{to_id}」已禁用，且策略禁止跨禁用场景跳转"),
                )
            } else if target.status == SceneStatus::Disabled {
                (true, format!("策略允许临时跳转至已禁用场景「{to_id}」"))
            } else {
                (true, String::from("跳转合法"))
            }
        }
    };
    Ok(SceneJumpEdge {
        from_scene_id: String::from(from_id),
        to_scene_id: String::from(to_id),
        probability_permille: PERMILLE_SCALE,
        legal,
        reason,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn status_code(status: SceneStatus) -> u8 {
    match status {
        SceneStatus::Active => 1,
        SceneStatus::Standby => 2,
        SceneStatus::Disabled => 3,
        SceneStatus::Archived => 4,
    }
}

fn compute_spec_fingerprint(spec: &SceneGridSpec) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, b"LIVE_INT_SCENE_QUANT_SPEC_V1");
    fnv1a_update(&mut hash, &spec.spec_version.to_le_bytes());
    fnv1a_update(&mut hash, &spec.ppq.to_le_bytes());
    fnv1a_update(&mut hash, &[spec.default_time_sig.numerator]);
    fnv1a_update(&mut hash, &[spec.default_time_sig.denominator]);
    fnv1a_update(&mut hash, &[u8::from(spec.allow_cross_disabled_jump)]);
    fnv1a_update(&mut hash, &[u8::from(spec.allow_self_loop)]);
    fnv1a_update(
        &mut hash,
        &(spec.max_follow_chain_depth as u64).to_le_bytes(),
    );
    for scene in &spec.scenes {
        fnv1a_update(&mut hash, scene.id.as_bytes());
        fnv1a_update(&mut hash, &[0xff]);
        fnv1a_update(&mut hash, &(scene.order_index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &[status_code(scene.status)]);
        fnv1a_update(&mut hash, &[u8::from(scene.lock_jump_source)]);
        if let Some(bpm) = scene.tempo_bpm_milli {
            fnv1a_update(&mut hash, &bpm.to_le_bytes());
        }
        if let Some(rule) = &scene.follow_action {
            fnv1a_update(&mut hash, &[u8::from(rule.enabled)]);
            fnv1a_update(&mut hash, &rule.timing.bars.to_le_bytes());
            fnv1a_update(&mut hash, &rule.timing.beats.to_le_bytes());
            fnv1a_update(&mut hash, &rule.timing.sixteenths.to_le_bytes());
            for slot in &rule.slots {
                fnv1a_update(&mut hash, &slot.weight.to_le_bytes());
            }
        }
    }
    hash
}

fn detect_absorbing_cycle(
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    terminal_nodes: &BTreeSet<String>,
) -> bool {
    let mut state_map: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut cycle_members: Vec<BTreeSet<String>> = Vec::new();

    fn dfs(
        node: &str,
        adjacency: &BTreeMap<String, BTreeSet<String>>,
        state_map: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
        cycle_members: &mut Vec<BTreeSet<String>>,
    ) {
        state_map.insert(String::from(node), 1);
        stack.push(String::from(node));
        if let Some(neighbors) = adjacency.get(node) {
            for next in neighbors {
                match state_map.get(next).copied() {
                    None => dfs(next, adjacency, state_map, stack, cycle_members),
                    Some(1) => {
                        let mut members = BTreeSet::new();
                        let mut found = false;
                        for entry in stack.iter() {
                            if entry == next {
                                found = true;
                            }
                            if found {
                                members.insert(entry.clone());
                            }
                        }
                        if !members.is_empty() {
                            cycle_members.push(members);
                        }
                    }
                    _ => {}
                }
            }
        }
        stack.pop();
        state_map.insert(String::from(node), 2);
    }

    for node in adjacency.keys() {
        if !state_map.contains_key(node) {
            dfs(
                node,
                adjacency,
                &mut state_map,
                &mut stack,
                &mut cycle_members,
            );
        }
    }

    for cycle in &cycle_members {
        let mut has_exit = false;
        for member in cycle {
            if terminal_nodes.contains(member) {
                has_exit = true;
                break;
            }
            if let Some(neighbors) = adjacency.get(member) {
                for next in neighbors {
                    if !cycle.contains(next) {
                        has_exit = true;
                        break;
                    }
                }
            }
            if has_exit {
                break;
            }
        }
        if !has_exit {
            return true;
        }
    }
    false
}

pub fn validate_scene_grid(spec: &SceneGridSpec) -> Result<SceneValidationReport, SceneSpecError> {
    validate_ppq(spec.ppq)?;
    spec.default_time_sig.validate()?;
    let _ = quantization_step_ticks(spec.global_quant, spec.default_time_sig, spec.ppq)?;
    if spec.max_follow_chain_depth == 0 {
        return Err(SceneSpecError::InvalidFollowChainDepth {
            depth: spec.max_follow_chain_depth,
        });
    }
    if spec.scenes.is_empty() {
        return Err(SceneSpecError::EmptySceneList);
    }

    let mut id_set: BTreeSet<String> = BTreeSet::new();
    let mut order_map: BTreeMap<usize, String> = BTreeMap::new();
    let mut issues: Vec<ValidationIssue> = Vec::new();
    let mut active_scene_count = 0usize;

    for scene in &spec.scenes {
        if scene.id.trim().is_empty() {
            return Err(SceneSpecError::EmptySceneId);
        }
        if scene.name.trim().is_empty() {
            return Err(SceneSpecError::EmptySceneName {
                scene_id: scene.id.clone(),
            });
        }
        if !id_set.insert(scene.id.clone()) {
            return Err(SceneSpecError::DuplicateSceneId {
                scene_id: scene.id.clone(),
            });
        }
        if let Some(existing) = order_map.insert(scene.order_index, scene.id.clone()) {
            return Err(SceneSpecError::DuplicateOrderIndex {
                order_index: scene.order_index,
                first_scene_id: existing,
                second_scene_id: scene.id.clone(),
            });
        }
        if scene.status == SceneStatus::Active {
            active_scene_count += 1;
        }
        if let Some(bpm) = scene.tempo_bpm_milli
            && !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm)
        {
            return Err(SceneSpecError::InvalidTempoBpmMilli {
                scene_id: scene.id.clone(),
                bpm_milli: bpm,
            });
        }
        let eff_sig = match scene.time_sig_override {
            Some(sig) => {
                sig.validate()?;
                sig
            }
            None => spec.default_time_sig,
        };
        if let Some(q) = scene.quant_override {
            let _ = quantization_step_ticks(q, eff_sig, spec.ppq)?;
        }
    }

    for (expected, (actual, scene_id)) in order_map.iter().enumerate() {
        if *actual != expected {
            return Err(SceneSpecError::NonContiguousOrderIndex {
                expected,
                actual: *actual,
                scene_id: scene_id.clone(),
            });
        }
    }

    let mut jump_edges: Vec<SceneJumpEdge> = Vec::new();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut terminal_nodes: BTreeSet<String> = BTreeSet::new();

    for (idx, scene) in spec.scenes.iter().enumerate() {
        adjacency.entry(scene.id.clone()).or_default();
        let eff_sig = scene.time_sig_override.unwrap_or(spec.default_time_sig);
        let Some(rule) = &scene.follow_action else {
            terminal_nodes.insert(scene.id.clone());
            continue;
        };
        if !rule.enabled {
            terminal_nodes.insert(scene.id.clone());
            continue;
        }
        if rule.timing.is_zero() {
            return Err(SceneSpecError::InvalidFollowActionTiming {
                scene_id: scene.id.clone(),
            });
        }
        let _ = rule.timing.to_ticks(eff_sig, spec.ppq)?;
        let probs = normalize_follow_action_weights(&scene.id, rule)?;
        for prob in probs {
            if prob.probability_permille == 0 {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Info,
                    scene_id: Some(scene.id.clone()),
                    field: format!("follow_action.slots[{}]", prob.slot_index),
                    message: String::from("该跟进动作槽位归一化后概率为 0‰，运行期不会被选中"),
                });
                continue;
            }
            if matches!(
                prob.target,
                FollowActionTarget::NoAction | FollowActionTarget::Stop
            ) {
                terminal_nodes.insert(scene.id.clone());
                continue;
            }
            let targets = resolve_scene_target(spec, idx, &prob.target)?;
            if targets.is_empty() {
                if rule.require_valid_target {
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Error,
                        scene_id: Some(scene.id.clone()),
                        field: format!("follow_action.slots[{}]", prob.slot_index),
                        message: String::from("跟进动作无法解析出任何合法目标场景"),
                    });
                } else {
                    terminal_nodes.insert(scene.id.clone());
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        scene_id: Some(scene.id.clone()),
                        field: format!("follow_action.slots[{}]", prob.slot_index),
                        message: String::from("跟进动作目标超出边界，将按停止或保持当前处理"),
                    });
                }
                continue;
            }
            let per_target_permille = (prob.probability_permille / targets.len() as u32).max(1);
            for target_id in targets {
                let mut edge = validate_scene_jump(spec, &scene.id, &target_id)?;
                edge.probability_permille = per_target_permille;
                if !edge.legal {
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Error,
                        scene_id: Some(scene.id.clone()),
                        field: format!("follow_action.slots[{}]", prob.slot_index),
                        message: edge.reason.clone(),
                    });
                } else if let Some(entry) = adjacency.get_mut(&scene.id) {
                    entry.insert(target_id);
                }
                jump_edges.push(edge);
            }
        }
    }

    let mut reachable_scene_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(start) = spec
        .scenes
        .iter()
        .find(|s| s.status == SceneStatus::Active)
        .or_else(|| spec.scenes.first())
    {
        let mut queue: VecDeque<String> = VecDeque::new();
        reachable_scene_ids.insert(start.id.clone());
        queue.push_back(start.id.clone());
        while let Some(current) = queue.pop_front() {
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    if reachable_scene_ids.insert(next.clone()) {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
    }

    let mut unreachable_scene_ids: BTreeSet<String> = BTreeSet::new();
    for scene in &spec.scenes {
        if scene.status == SceneStatus::Active && !reachable_scene_ids.contains(&scene.id) {
            unreachable_scene_ids.insert(scene.id.clone());
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                scene_id: Some(scene.id.clone()),
                field: String::from("reachability"),
                message: format!("激活场景「{}」无法从首场景通过自动跟进链路到达", scene.id),
            });
        }
    }

    let has_absorbing_cycle = detect_absorbing_cycle(&adjacency, &terminal_nodes);
    if has_absorbing_cycle {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            scene_id: None,
            field: String::from("follow_action.cycle"),
            message: String::from("检测到无外部退出路径的闭环跟进跳转，演出可能陷入无限循环"),
        });
    }

    let is_valid = !issues
        .iter()
        .any(|issue| issue.severity == ValidationSeverity::Error);

    Ok(SceneValidationReport {
        is_valid,
        scene_count: spec.scenes.len(),
        active_scene_count,
        issues,
        jump_edges,
        reachable_scene_ids,
        unreachable_scene_ids,
        has_absorbing_cycle,
        spec_fingerprint_fnv1a64: compute_spec_fingerprint(spec),
    })
}

#[cfg(test)]
mod tests;
