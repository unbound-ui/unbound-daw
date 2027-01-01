use std::collections::BTreeMap;
use std::fmt;

const BASE_PPQ: u64 = 960;
const MIN_ZOOM_PX_PER_BEAT: f64 = 2.0;
const MAX_ZOOM_PX_PER_BEAT: f64 = 4096.0;
const DEFAULT_MIN_GRID_SPACING_PX: f64 = 12.0;
const MAX_MIN_GRID_SPACING_PX: f64 = 512.0;
const MAX_MAGNET_RADIUS_PX: f64 = 64.0;
const MAX_BEATS_PER_BAR: u8 = 32;
const MAX_CANDIDATES: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapGridError {
    InvalidPpq {
        ppq: u64,
    },
    InvalidBeatsPerBar {
        beats: u8,
    },
    InvalidZoom {
        px_per_beat: String,
    },
    InvalidMinSpacing {
        spacing_px: String,
    },
    InvalidMagnetRadius {
        radius_px: String,
    },
    NonDivisibleStep {
        ppq: u64,
        division: &'static str,
        mode: &'static str,
    },
    TooManyCandidates {
        count: usize,
        limit: usize,
    },
    EmptyCandidateId,
    OffsetUnderflow {
        anchor_tick: u64,
        offset_ticks: i128,
    },
    TickOverflow,
}

impl SnapGridError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq { ppq } => format!("无效的每拍脉冲数（PPQ）：{ppq}，必须大于 0"),
            Self::InvalidBeatsPerBar { beats } => {
                format!("无效的每小节拍数：{beats}，有效范围为 1..={MAX_BEATS_PER_BAR}")
            }
            Self::InvalidZoom { px_per_beat } => {
                format!(
                    "无效的时间线缩放倍率：{px_per_beat} px/拍，有效范围为 {MIN_ZOOM_PX_PER_BEAT}..={MAX_ZOOM_PX_PER_BEAT}"
                )
            }
            Self::InvalidMinSpacing { spacing_px } => {
                format!(
                    "无效的最小网格像素间距：{spacing_px} px，必须为有限数值且位于 (0, {MAX_MIN_GRID_SPACING_PX}]"
                )
            }
            Self::InvalidMagnetRadius { radius_px } => {
                format!(
                    "无效的磁力吸附半径：{radius_px} px，必须为有限数值且位于 [0, {MAX_MAGNET_RADIUS_PX}]"
                )
            }
            Self::NonDivisibleStep {
                ppq,
                division,
                mode,
            } => {
                format!("当前 PPQ（{ppq}）无法整除 {mode} 模式下的 {division} 网格")
            }
            Self::TooManyCandidates { count, limit } => {
                format!("吸附候选点数量超出上限：{count} > {limit}")
            }
            Self::EmptyCandidateId => "吸附候选点标识符不能为空".to_string(),
            Self::OffsetUnderflow {
                anchor_tick,
                offset_ticks,
            } => {
                format!("相对偏移保持导致时间位置下溢：锚点={anchor_tick}，偏移={offset_ticks}")
            }
            Self::TickOverflow => "网格步长或时间位置计算发生整数溢出".to_string(),
        }
    }
}

impl fmt::Display for SnapGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for SnapGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridSubdivisionMode {
    Straight,
    Triplet,
    Dotted,
}

impl GridSubdivisionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "直拍",
            Self::Triplet => "三连音",
            Self::Dotted => "附点",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Straight => 0,
            Self::Triplet => 1,
            Self::Dotted => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapDivision {
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl SnapDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bar => "小节",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Bar => 0,
            Self::Half => 1,
            Self::Quarter => 2,
            Self::Eighth => 3,
            Self::Sixteenth => 4,
            Self::ThirtySecond => 5,
        }
    }

    pub fn all_finest_first() -> [SnapDivision; 6] {
        [
            Self::ThirtySecond,
            Self::Sixteenth,
            Self::Eighth,
            Self::Quarter,
            Self::Half,
            Self::Bar,
        ]
    }

    pub fn step_ticks(
        self,
        ppq: u64,
        beats_per_bar: u8,
        mode: GridSubdivisionMode,
    ) -> Result<u64, SnapGridError> {
        validate_ppq(ppq)?;
        validate_beats(beats_per_bar)?;
        let base_ticks = match self {
            Self::Bar => ppq
                .checked_mul(u64::from(beats_per_bar))
                .ok_or(SnapGridError::TickOverflow)?,
            Self::Half => ppq.checked_mul(2).ok_or(SnapGridError::TickOverflow)?,
            Self::Quarter => ppq,
            Self::Eighth => exact_div(ppq, 2, self, mode)?,
            Self::Sixteenth => exact_div(ppq, 4, self, mode)?,
            Self::ThirtySecond => exact_div(ppq, 8, self, mode)?,
        };
        if self == Self::Bar {
            return Ok(base_ticks);
        }
        match mode {
            GridSubdivisionMode::Straight => Ok(base_ticks),
            GridSubdivisionMode::Triplet => {
                let scaled = base_ticks
                    .checked_mul(2)
                    .ok_or(SnapGridError::TickOverflow)?;
                exact_div(scaled, 3, self, mode)
            }
            GridSubdivisionMode::Dotted => {
                let scaled = base_ticks
                    .checked_mul(3)
                    .ok_or(SnapGridError::TickOverflow)?;
                exact_div(scaled, 2, self, mode)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveGridConfig {
    pub ppq: u64,
    pub beats_per_bar: u8,
    pub px_per_beat: f64,
    pub min_spacing_px: f64,
    pub mode: GridSubdivisionMode,
    pub manual_override: Option<SnapDivision>,
}

impl Default for AdaptiveGridConfig {
    fn default() -> Self {
        Self {
            ppq: BASE_PPQ,
            beats_per_bar: 4,
            px_per_beat: 96.0,
            min_spacing_px: DEFAULT_MIN_GRID_SPACING_PX,
            mode: GridSubdivisionMode::Straight,
            manual_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveGridPlan {
    pub ppq: u64,
    pub beats_per_bar: u8,
    pub division: SnapDivision,
    pub mode: GridSubdivisionMode,
    pub step_ticks: u64,
    pub spacing_px: f64,
    pub is_manual_override: bool,
    pub digest_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapTargetKind {
    Playhead,
    LoopBoundary,
    Marker,
    ClipEdge,
    Transient,
    GridLine,
}

impl SnapTargetKind {
    pub fn default_priority(self) -> u8 {
        match self {
            Self::Playhead => 10,
            Self::LoopBoundary => 20,
            Self::Marker => 30,
            Self::ClipEdge => 40,
            Self::Transient => 50,
            Self::GridLine => 60,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Playhead => 0,
            Self::LoopBoundary => 1,
            Self::Marker => 2,
            Self::ClipEdge => 3,
            Self::Transient => 4,
            Self::GridLine => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapCandidate {
    pub id: String,
    pub tick: u64,
    pub kind: SnapTargetKind,
    pub priority_bias: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagnetPolicy {
    pub enabled: bool,
    pub radius_px: f64,
    pub px_per_beat: f64,
    pub allow_grid_fallback: bool,
    pub relative_offset_mode: bool,
    pub priority_overrides: BTreeMap<SnapTargetKind, u8>,
}

impl Default for MagnetPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            radius_px: 8.0,
            px_per_beat: 96.0,
            allow_grid_fallback: true,
            relative_offset_mode: false,
            priority_overrides: BTreeMap::new(),
        }
    }
}

impl MagnetPolicy {
    pub fn effective_priority(&self, kind: SnapTargetKind, bias: i16) -> i32 {
        let base = match self.priority_overrides.get(&kind).copied() {
            Some(value) => value,
            None => kind.default_priority(),
        };
        i32::from(base).saturating_add(i32::from(bias))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapOutcome {
    pub snapped: bool,
    pub pointer_tick: u64,
    pub anchor_tick: u64,
    pub applied_tick: u64,
    pub delta_ticks: i128,
    pub distance_px: f64,
    pub matched_kind: Option<SnapTargetKind>,
    pub matched_id: Option<String>,
    pub preserved_offset_ticks: i128,
    pub digest_hex: String,
}

pub fn plan_adaptive_grid(config: &AdaptiveGridConfig) -> Result<AdaptiveGridPlan, SnapGridError> {
    validate_ppq(config.ppq)?;
    validate_beats(config.beats_per_bar)?;
    validate_zoom(config.px_per_beat)?;
    validate_min_spacing(config.min_spacing_px)?;

    let (division, step_ticks, is_manual_override) = match config.manual_override {
        Some(manual) => {
            let ticks = manual.step_ticks(config.ppq, config.beats_per_bar, config.mode)?;
            (manual, ticks, true)
        }
        None => {
            let mut chosen = None;
            for candidate in SnapDivision::all_finest_first() {
                let ticks = candidate.step_ticks(config.ppq, config.beats_per_bar, config.mode)?;
                let spacing = ticks_to_px(ticks, config.ppq, config.px_per_beat);
                if spacing >= config.min_spacing_px {
                    chosen = Some((candidate, ticks));
                    break;
                }
            }
            match chosen {
                Some((div, ticks)) => (div, ticks, false),
                None => {
                    let bar_ticks = SnapDivision::Bar.step_ticks(
                        config.ppq,
                        config.beats_per_bar,
                        config.mode,
                    )?;
                    (SnapDivision::Bar, bar_ticks, false)
                }
            }
        }
    };

    let spacing_px = ticks_to_px(step_ticks, config.ppq, config.px_per_beat);
    let digest_hex = compute_grid_digest(
        config.ppq,
        config.beats_per_bar,
        division,
        config.mode,
        step_ticks,
        is_manual_override,
    );

    Ok(AdaptiveGridPlan {
        ppq: config.ppq,
        beats_per_bar: config.beats_per_bar,
        division,
        mode: config.mode,
        step_ticks,
        spacing_px,
        is_manual_override,
        digest_hex,
    })
}

pub fn switch_grid_mode(
    config: &AdaptiveGridConfig,
    next_mode: GridSubdivisionMode,
) -> Result<AdaptiveGridPlan, SnapGridError> {
    let mut updated = config.clone();
    updated.mode = next_mode;
    plan_adaptive_grid(&updated)
}

pub fn resolve_magnet_snap(
    pointer_tick: u64,
    drag_grab_offset_ticks: i128,
    grid_plan: &AdaptiveGridPlan,
    candidates: &[SnapCandidate],
    policy: &MagnetPolicy,
) -> Result<SnapOutcome, SnapGridError> {
    validate_ppq(grid_plan.ppq)?;
    validate_zoom(policy.px_per_beat)?;
    validate_magnet_radius(policy.radius_px)?;
    if candidates.len() > MAX_CANDIDATES {
        return Err(SnapGridError::TooManyCandidates {
            count: candidates.len(),
            limit: MAX_CANDIDATES,
        });
    }
    for item in candidates {
        if item.id.trim().is_empty() {
            return Err(SnapGridError::EmptyCandidateId);
        }
    }

    let preserved_offset_ticks = if policy.relative_offset_mode {
        drag_grab_offset_ticks
    } else {
        0
    };

    if !policy.enabled {
        let applied_tick = apply_relative_offset(pointer_tick, preserved_offset_ticks)?;
        let digest_hex = compute_outcome_digest(
            false,
            pointer_tick,
            pointer_tick,
            applied_tick,
            None,
            None,
            preserved_offset_ticks,
        );
        return Ok(SnapOutcome {
            snapped: false,
            pointer_tick,
            anchor_tick: pointer_tick,
            applied_tick,
            delta_ticks: 0,
            distance_px: 0.0,
            matched_kind: None,
            matched_id: None,
            preserved_offset_ticks,
            digest_hex,
        });
    }

    let mut best: Option<(i32, u64, u64, String, SnapTargetKind, f64)> = None;

    for candidate in candidates {
        let abs_delta = abs_tick_diff(pointer_tick, candidate.tick);
        let distance_px = ticks_to_px(abs_delta, grid_plan.ppq, policy.px_per_beat);
        if distance_px <= policy.radius_px {
            let priority = policy.effective_priority(candidate.kind, candidate.priority_bias);
            let tuple = (
                priority,
                abs_delta,
                candidate.tick,
                candidate.id.clone(),
                candidate.kind,
                distance_px,
            );
            consider_best(&mut best, tuple);
        }
    }

    if policy.allow_grid_fallback && grid_plan.step_ticks > 0 {
        let grid_ticks = nearby_grid_ticks(
            pointer_tick,
            grid_plan.step_ticks,
            policy.relative_offset_mode,
            preserved_offset_ticks,
        )?;
        for tick in grid_ticks {
            let abs_delta = abs_tick_diff(pointer_tick, tick);
            let distance_px = ticks_to_px(abs_delta, grid_plan.ppq, policy.px_per_beat);
            if distance_px <= policy.radius_px {
                let priority = policy.effective_priority(SnapTargetKind::GridLine, 0);
                let id = format!("grid:{tick}");
                let tuple = (
                    priority,
                    abs_delta,
                    tick,
                    id,
                    SnapTargetKind::GridLine,
                    distance_px,
                );
                consider_best(&mut best, tuple);
            }
        }
    }

    match best {
        Some((_priority, _abs_delta, anchor_tick, matched_id, matched_kind, distance_px)) => {
            let applied_tick = apply_relative_offset(anchor_tick, preserved_offset_ticks)?;
            let delta_ticks = i128::from(anchor_tick) - i128::from(pointer_tick);
            let digest_hex = compute_outcome_digest(
                true,
                pointer_tick,
                anchor_tick,
                applied_tick,
                Some(matched_kind),
                Some(&matched_id),
                preserved_offset_ticks,
            );
            Ok(SnapOutcome {
                snapped: true,
                pointer_tick,
                anchor_tick,
                applied_tick,
                delta_ticks,
                distance_px,
                matched_kind: Some(matched_kind),
                matched_id: Some(matched_id),
                preserved_offset_ticks,
                digest_hex,
            })
        }
        None => {
            let applied_tick = apply_relative_offset(pointer_tick, preserved_offset_ticks)?;
            let digest_hex = compute_outcome_digest(
                false,
                pointer_tick,
                pointer_tick,
                applied_tick,
                None,
                None,
                preserved_offset_ticks,
            );
            Ok(SnapOutcome {
                snapped: false,
                pointer_tick,
                anchor_tick: pointer_tick,
                applied_tick,
                delta_ticks: 0,
                distance_px: 0.0,
                matched_kind: None,
                matched_id: None,
                preserved_offset_ticks,
                digest_hex,
            })
        }
    }
}

pub fn batch_outcomes_digest(outcomes: &[SnapOutcome]) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for outcome in outcomes {
        hash = fnv_update(hash, outcome.digest_hex.as_bytes());
        hash = fnv_update(hash, b";");
    }
    format!("{hash:016x}")
}

fn validate_ppq(ppq: u64) -> Result<(), SnapGridError> {
    if ppq == 0 {
        return Err(SnapGridError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_beats(beats: u8) -> Result<(), SnapGridError> {
    if beats == 0 || beats > MAX_BEATS_PER_BAR {
        return Err(SnapGridError::InvalidBeatsPerBar { beats });
    }
    Ok(())
}

fn validate_zoom(px_per_beat: f64) -> Result<(), SnapGridError> {
    if !px_per_beat.is_finite()
        || px_per_beat < MIN_ZOOM_PX_PER_BEAT
        || px_per_beat > MAX_ZOOM_PX_PER_BEAT
    {
        return Err(SnapGridError::InvalidZoom {
            px_per_beat: format!("{px_per_beat:.3}"),
        });
    }
    Ok(())
}

fn validate_min_spacing(spacing_px: f64) -> Result<(), SnapGridError> {
    if !spacing_px.is_finite() || spacing_px <= 0.0 || spacing_px > MAX_MIN_GRID_SPACING_PX {
        return Err(SnapGridError::InvalidMinSpacing {
            spacing_px: format!("{spacing_px:.3}"),
        });
    }
    Ok(())
}

fn validate_magnet_radius(radius_px: f64) -> Result<(), SnapGridError> {
    if !radius_px.is_finite() || radius_px < 0.0 || radius_px > MAX_MAGNET_RADIUS_PX {
        return Err(SnapGridError::InvalidMagnetRadius {
            radius_px: format!("{radius_px:.3}"),
        });
    }
    Ok(())
}

fn exact_div(
    numerator: u64,
    denominator: u64,
    division: SnapDivision,
    mode: GridSubdivisionMode,
) -> Result<u64, SnapGridError> {
    if numerator % denominator != 0 {
        return Err(SnapGridError::NonDivisibleStep {
            ppq: numerator,
            division: division.label_zh(),
            mode: mode.label_zh(),
        });
    }
    Ok(numerator / denominator)
}

fn ticks_to_px(ticks: u64, ppq: u64, px_per_beat: f64) -> f64 {
    (ticks as f64 / ppq as f64) * px_per_beat
}

fn abs_tick_diff(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

fn apply_relative_offset(anchor_tick: u64, offset_ticks: i128) -> Result<u64, SnapGridError> {
    let shifted = i128::from(anchor_tick)
        .checked_sub(offset_ticks)
        .ok_or(SnapGridError::TickOverflow)?;
    if shifted < 0 {
        return Err(SnapGridError::OffsetUnderflow {
            anchor_tick,
            offset_ticks,
        });
    }
    u64::try_from(shifted).map_err(|_| SnapGridError::TickOverflow)
}

fn nearby_grid_ticks(
    pointer_tick: u64,
    step_ticks: u64,
    relative_offset_mode: bool,
    preserved_offset_ticks: i128,
) -> Result<Vec<u64>, SnapGridError> {
    let phase = if relative_offset_mode {
        let step_i = i128::from(step_ticks);
        preserved_offset_ticks.rem_euclid(step_i) as u64
    } else {
        0
    };

    let mut ticks = Vec::with_capacity(2);
    if pointer_tick < phase {
        ticks.push(phase);
        return Ok(ticks);
    }

    let shifted = pointer_tick - phase;
    let index = shifted / step_ticks;
    let lower = index
        .checked_mul(step_ticks)
        .and_then(|v| v.checked_add(phase))
        .ok_or(SnapGridError::TickOverflow)?;
    ticks.push(lower);
    if let Some(upper) = lower.checked_add(step_ticks) {
        ticks.push(upper);
    }
    Ok(ticks)
}

fn consider_best(
    best: &mut Option<(i32, u64, u64, String, SnapTargetKind, f64)>,
    challenger: (i32, u64, u64, String, SnapTargetKind, f64),
) {
    let replace = match best {
        None => true,
        Some(current) => {
            (
                challenger.0,
                challenger.1,
                challenger.2,
                challenger.3.as_str(),
            ) < (current.0, current.1, current.2, current.3.as_str())
        }
    };
    if replace {
        *best = Some(challenger);
    }
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_grid_digest(
    ppq: u64,
    beats_per_bar: u8,
    division: SnapDivision,
    mode: GridSubdivisionMode,
    step_ticks: u64,
    is_manual_override: bool,
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update(hash, &ppq.to_le_bytes());
    hash = fnv_update(hash, &[beats_per_bar, division.code(), mode.code()]);
    hash = fnv_update(hash, &step_ticks.to_le_bytes());
    hash = fnv_update(hash, &[u8::from(is_manual_override)]);
    format!("{hash:016x}")
}

fn compute_outcome_digest(
    snapped: bool,
    pointer_tick: u64,
    anchor_tick: u64,
    applied_tick: u64,
    matched_kind: Option<SnapTargetKind>,
    matched_id: Option<&str>,
    preserved_offset_ticks: i128,
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update(hash, &[u8::from(snapped)]);
    hash = fnv_update(hash, &pointer_tick.to_le_bytes());
    hash = fnv_update(hash, &anchor_tick.to_le_bytes());
    hash = fnv_update(hash, &applied_tick.to_le_bytes());
    hash = fnv_update(hash, &[matched_kind.map_or(255, SnapTargetKind::code)]);
    if let Some(id) = matched_id {
        hash = fnv_update(hash, id.as_bytes());
    }
    hash = fnv_update(hash, &preserved_offset_ticks.to_le_bytes());
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
