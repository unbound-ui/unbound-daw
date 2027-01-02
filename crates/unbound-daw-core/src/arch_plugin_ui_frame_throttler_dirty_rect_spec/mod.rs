use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_DPI_SCALE_MILLI: u32 = 500;
const MAX_DPI_SCALE_MILLI: u32 = 4_000;
const SCALE_BASE_MILLI: i64 = 1_000;
const PERMILLE_BASE: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginWindowId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpiScale {
    scale_milli: u32,
}

impl DpiScale {
    pub fn new(scale_milli: u32) -> Result<Self, SpecError> {
        if !(MIN_DPI_SCALE_MILLI..=MAX_DPI_SCALE_MILLI).contains(&scale_milli) {
            return Err(SpecError::InvalidDpiScale { scale_milli });
        }
        Ok(Self { scale_milli })
    }

    pub fn standard_1x() -> Self {
        Self { scale_milli: 1_000 }
    }

    pub fn scale_milli(self) -> u32 {
        self.scale_milli
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl LogicalRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysicalRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(self) -> u64 {
        u64::from(self.x) + u64::from(self.width)
    }

    pub fn bottom(self) -> u64 {
        u64::from(self.y) + u64::from(self.height)
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn intersects_or_within_gap(self, other: Self, gap_px: u32) -> bool {
        let gap = u64::from(gap_px);
        let a_left = u64::from(self.x);
        let a_right = self.right();
        let a_top = u64::from(self.y);
        let a_bottom = self.bottom();
        let b_left = u64::from(other.x);
        let b_right = other.right();
        let b_top = u64::from(other.y);
        let b_bottom = other.bottom();

        let x_overlap =
            a_left <= b_right.saturating_add(gap) && b_left <= a_right.saturating_add(gap);
        let y_overlap =
            a_top <= b_bottom.saturating_add(gap) && b_top <= a_bottom.saturating_add(gap);
        x_overlap && y_overlap
    }

    pub fn union_aabb(self, other: Self) -> Self {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        let width = match u32::try_from(right.saturating_sub(u64::from(left))) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        let height = match u32::try_from(bottom.saturating_sub(u64::from(top))) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        Self {
            x: left,
            y: top,
            width,
            height,
        }
    }

    pub fn clip_to_viewport(self, viewport: PhysicalViewport) -> Option<Self> {
        if self.is_empty() {
            return None;
        }
        let max_w = u64::from(viewport.width);
        let max_h = u64::from(viewport.height);
        let left = u64::from(self.x).min(max_w);
        let top = u64::from(self.y).min(max_h);
        let right = self.right().min(max_w);
        let bottom = self.bottom().min(max_h);
        if right <= left || bottom <= top {
            return None;
        }
        let x = u32::try_from(left).ok()?;
        let y = u32::try_from(top).ok()?;
        let width = u32::try_from(right - left).ok()?;
        let height = u32::try_from(bottom - top).ok()?;
        Some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalViewport {
    pub width: u32,
    pub height: u32,
}

impl PhysicalViewport {
    pub fn from_logical(
        logical_width: u32,
        logical_height: u32,
        dpi: DpiScale,
    ) -> Result<Self, SpecError> {
        if logical_width == 0 || logical_height == 0 {
            return Err(SpecError::InvalidViewport {
                width: logical_width,
                height: logical_height,
            });
        }
        let scale = i64::from(dpi.scale_milli());
        let width_i64 = ceil_div_i64(i64::from(logical_width) * scale, SCALE_BASE_MILLI);
        let height_i64 = ceil_div_i64(i64::from(logical_height) * scale, SCALE_BASE_MILLI);
        let width = u32::try_from(width_i64).map_err(|_| SpecError::InvalidViewport {
            width: logical_width,
            height: logical_height,
        })?;
        let height = u32::try_from(height_i64).map_err(|_| SpecError::InvalidViewport {
            width: logical_width,
            height: logical_height,
        })?;
        if width == 0 || height == 0 {
            return Err(SpecError::InvalidViewport { width, height });
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn full_rect(self) -> PhysicalRect {
        PhysicalRect::new(0, 0, self.width, self.height)
    }
}

fn floor_div_i64(numerator: i64, denominator: i64) -> i64 {
    numerator.div_euclid(denominator)
}

fn ceil_div_i64(numerator: i64, denominator: i64) -> i64 {
    let q = numerator.div_euclid(denominator);
    let r = numerator.rem_euclid(denominator);
    if r == 0 { q } else { q + 1 }
}

pub fn align_logical_rect_to_physical(
    rect: LogicalRect,
    dpi: DpiScale,
    viewport: PhysicalViewport,
    align_quantum_px: u32,
) -> Option<PhysicalRect> {
    if rect.width == 0 || rect.height == 0 {
        return None;
    }
    let scale = i64::from(dpi.scale_milli());
    let lx0 = i64::from(rect.x);
    let ly0 = i64::from(rect.y);
    let lx1 = lx0 + i64::from(rect.width);
    let ly1 = ly0 + i64::from(rect.height);

    let mut px0 = floor_div_i64(lx0 * scale, SCALE_BASE_MILLI);
    let mut py0 = floor_div_i64(ly0 * scale, SCALE_BASE_MILLI);
    let mut px1 = ceil_div_i64(lx1 * scale, SCALE_BASE_MILLI);
    let mut py1 = ceil_div_i64(ly1 * scale, SCALE_BASE_MILLI);

    let quantum = i64::from(align_quantum_px.max(1));
    if quantum > 1 {
        px0 = floor_div_i64(px0, quantum) * quantum;
        py0 = floor_div_i64(py0, quantum) * quantum;
        px1 = ceil_div_i64(px1, quantum) * quantum;
        py1 = ceil_div_i64(py1, quantum) * quantum;
    }

    let max_w = i64::from(viewport.width);
    let max_h = i64::from(viewport.height);
    let cx0 = px0.clamp(0, max_w);
    let cy0 = py0.clamp(0, max_h);
    let cx1 = px1.clamp(0, max_w);
    let cy1 = py1.clamp(0, max_h);

    if cx1 <= cx0 || cy1 <= cy0 {
        return None;
    }

    let x = u32::try_from(cx0).ok()?;
    let y = u32::try_from(cy0).ok()?;
    let width = u32::try_from(cx1 - cx0).ok()?;
    let height = u32::try_from(cy1 - cy0).ok()?;
    Some(PhysicalRect::new(x, y, width, height))
}

pub fn compute_union_area_px(rects: &[PhysicalRect]) -> u64 {
    if rects.is_empty() {
        return 0;
    }
    let mut x_coords = BTreeSet::new();
    for rect in rects {
        if !rect.is_empty() {
            x_coords.insert(u64::from(rect.x));
            x_coords.insert(rect.right());
        }
    }
    let xs: Vec<u64> = x_coords.into_iter().collect();
    if xs.len() < 2 {
        return 0;
    }

    let mut total_area: u64 = 0;
    for pair in xs.windows(2) {
        let x0 = pair[0];
        let x1 = pair[1];
        if x1 <= x0 {
            continue;
        }
        let mut y_intervals: Vec<(u64, u64)> = Vec::new();
        for rect in rects {
            if !rect.is_empty() && u64::from(rect.x) <= x0 && rect.right() >= x1 {
                y_intervals.push((u64::from(rect.y), rect.bottom()));
            }
        }
        if y_intervals.is_empty() {
            continue;
        }
        y_intervals.sort_unstable();
        let mut covered_y: u64 = 0;
        let mut cur_start = y_intervals[0].0;
        let mut cur_end = y_intervals[0].1;
        for &(start, end) in &y_intervals[1..] {
            if start <= cur_end {
                if end > cur_end {
                    cur_end = end;
                }
            } else {
                covered_y = covered_y.saturating_add(cur_end.saturating_sub(cur_start));
                cur_start = start;
                cur_end = end;
            }
        }
        covered_y = covered_y.saturating_add(cur_end.saturating_sub(cur_start));
        total_area = total_area.saturating_add((x1 - x0).saturating_mul(covered_y));
    }
    total_area
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirtyRectPolicy {
    pub max_dirty_rects: usize,
    pub merge_gap_px: u32,
    pub merge_waste_ratio_permille: u32,
    pub full_frame_area_threshold_permille: u32,
    pub pixel_align_quantum: u32,
}

impl DirtyRectPolicy {
    pub fn default_policy() -> Self {
        Self {
            max_dirty_rects: 8,
            merge_gap_px: 8,
            merge_waste_ratio_permille: 250,
            full_frame_area_threshold_permille: 600,
            pixel_align_quantum: 2,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.max_dirty_rects == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("脏矩形最大保留数量必须大于 0"),
            });
        }
        if self.full_frame_area_threshold_permille == 0
            || self.full_frame_area_threshold_permille > 1_000
        {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("全帧回退面积阈值千分比必须位于 1..=1000 范围内"),
            });
        }
        if self.pixel_align_quantum == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("高 DPI 像素对齐步长必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullFrameFallbackReason {
    AreaThresholdExceeded {
        dirty_area_px: u64,
        viewport_area_px: u64,
        ratio_permille: u32,
    },
    RectCountOverflow {
        rect_count: usize,
        limit: usize,
    },
    ResumeFromSuspension,
    DpiOrViewportChanged,
    ExplicitInvalidation,
}

impl FullFrameFallbackReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::AreaThresholdExceeded { .. } => "脏矩形合并面积超过视口阈值，回退全帧重绘",
            Self::RectCountOverflow { .. } => "脏矩形数量超过上限且合并浪费超标，回退全帧重绘",
            Self::ResumeFromSuspension => "窗口从遮挡或最小化挂起态恢复，首帧强制全帧刷新",
            Self::DpiOrViewportChanged => "窗口尺寸或高 DPI 缩放发生变化，触发全帧刷新",
            Self::ExplicitInvalidation => "收到显式全帧失效请求，执行全帧刷新",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirtyRegionPlan {
    Clean,
    Partial(Vec<PhysicalRect>),
    FullFrame {
        bounds: PhysicalRect,
        reason: FullFrameFallbackReason,
    },
}

pub fn merge_dirty_rects(
    rects: &[PhysicalRect],
    viewport: PhysicalViewport,
    policy: &DirtyRectPolicy,
) -> Result<DirtyRegionPlan, SpecError> {
    policy.validate()?;
    let viewport_area = viewport.area();
    if viewport_area == 0 {
        return Err(SpecError::InvalidViewport {
            width: viewport.width,
            height: viewport.height,
        });
    }

    let mut active: Vec<PhysicalRect> = Vec::new();
    for &rect in rects {
        if let Some(clipped) = rect.clip_to_viewport(viewport) {
            active.push(clipped);
        }
    }
    if active.is_empty() {
        return Ok(DirtyRegionPlan::Clean);
    }

    loop {
        let mut merged_any = false;
        let len = active.len();
        'outer: for i in 0..len {
            for j in (i + 1)..len {
                if active[i].intersects_or_within_gap(active[j], policy.merge_gap_px) {
                    let combined = active[i].union_aabb(active[j]);
                    active[i] = combined;
                    active.remove(j);
                    merged_any = true;
                    break 'outer;
                }
            }
        }
        if !merged_any {
            break;
        }
    }

    while active.len() > policy.max_dirty_rects {
        let mut best_pair: Option<(usize, usize, u64, PhysicalRect)> = None;
        for i in 0..active.len() {
            for j in (i + 1)..active.len() {
                let candidate = active[i].union_aabb(active[j]);
                let sum_area = active[i].area().saturating_add(active[j].area());
                let waste = candidate.area().saturating_sub(sum_area);
                let better = match best_pair {
                    None => true,
                    Some((_, _, best_waste, _)) => waste < best_waste,
                };
                if better {
                    best_pair = Some((i, j, waste, candidate));
                }
            }
        }
        match best_pair {
            Some((i, j, waste, candidate)) => {
                let candidate_area = candidate.area().max(1);
                let waste_permille = waste.saturating_mul(PERMILLE_BASE) / candidate_area;
                if waste_permille > u64::from(policy.merge_waste_ratio_permille) {
                    return Ok(DirtyRegionPlan::FullFrame {
                        bounds: viewport.full_rect(),
                        reason: FullFrameFallbackReason::RectCountOverflow {
                            rect_count: active.len(),
                            limit: policy.max_dirty_rects,
                        },
                    });
                }
                active[i] = candidate;
                active.remove(j);
            }
            None => break,
        }
    }

    let dirty_area = compute_union_area_px(&active);
    let ratio_u64 = dirty_area.saturating_mul(PERMILLE_BASE) / viewport_area;
    let ratio_permille = match u32::try_from(ratio_u64.min(PERMILLE_BASE)) {
        Ok(v) => v,
        Err(_) => 1_000,
    };
    if ratio_permille >= policy.full_frame_area_threshold_permille {
        return Ok(DirtyRegionPlan::FullFrame {
            bounds: viewport.full_rect(),
            reason: FullFrameFallbackReason::AreaThresholdExceeded {
                dirty_area_px: dirty_area,
                viewport_area_px: viewport_area,
                ratio_permille,
            },
        });
    }

    active.sort_by_key(|r| (r.y, r.x, r.width, r.height));
    Ok(DirtyRegionPlan::Partial(active))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowPriority {
    BackgroundVisible,
    VisibleStandard,
    Pinned,
    Focused,
}

impl WindowPriority {
    pub fn budget_weight(self) -> u64 {
        match self {
            Self::BackgroundVisible => 1,
            Self::VisibleStandard => 2,
            Self::Pinned => 3,
            Self::Focused => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowVisibility {
    Visible,
    PartiallyOccluded,
    FullyOccluded,
    Minimized,
    Hidden,
}

impl WindowVisibility {
    pub fn is_suspended(self) -> bool {
        matches!(self, Self::FullyOccluded | Self::Minimized | Self::Hidden)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowSuspensionState {
    Active,
    Suspended {
        since_vsync_tick: u64,
        suppressed_invalidation_count: u64,
    },
    PendingResumeFullRefresh {
        resumed_at_vsync_tick: u64,
        suppressed_invalidation_count: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefreshTier {
    Hz15,
    Hz30,
    Hz60,
}

impl RefreshTier {
    pub fn hz(self) -> u32 {
        match self {
            Self::Hz60 => 60,
            Self::Hz30 => 30,
            Self::Hz15 => 15,
        }
    }

    pub fn vsync_interval_ticks(self) -> u64 {
        match self {
            Self::Hz60 => 1,
            Self::Hz30 => 2,
            Self::Hz15 => 4,
        }
    }

    pub fn step_down(self) -> Option<Self> {
        match self {
            Self::Hz60 => Some(Self::Hz30),
            Self::Hz30 => Some(Self::Hz15),
            Self::Hz15 => None,
        }
    }

    pub fn step_up(self) -> Option<Self> {
        match self {
            Self::Hz15 => Some(Self::Hz30),
            Self::Hz30 => Some(Self::Hz60),
            Self::Hz60 => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptivePacingPolicy {
    pub base_vsync_hz: u32,
    pub frame_budget_us: u64,
    pub drop_threshold_consecutive: u32,
    pub recover_threshold_consecutive: u32,
    pub recover_headroom_permille: u32,
}

impl AdaptivePacingPolicy {
    pub fn default_60hz() -> Self {
        Self {
            base_vsync_hz: 60,
            frame_budget_us: 6_000,
            drop_threshold_consecutive: 3,
            recover_threshold_consecutive: 12,
            recover_headroom_permille: 750,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.base_vsync_hz == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("基础垂直同步刷新率必须大于 0"),
            });
        }
        if self.frame_budget_us == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("自适应降频帧预算微秒值必须大于 0"),
            });
        }
        if self.drop_threshold_consecutive == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("连续掉帧降频阈值必须大于 0"),
            });
        }
        if self.recover_threshold_consecutive == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("连续稳定升频阈值必须大于 0"),
            });
        }
        if self.recover_headroom_permille == 0 || self.recover_headroom_permille > 1_000 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("升频恢复余量千分比必须位于 1..=1000 范围内"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacingTransition {
    Unchanged {
        tier: RefreshTier,
    },
    Downgraded {
        from: RefreshTier,
        to: RefreshTier,
        reason_zh: String,
    },
    Upgraded {
        from: RefreshTier,
        to: RefreshTier,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdaptivePacingState {
    policy: AdaptivePacingPolicy,
    current_tier: RefreshTier,
    consecutive_dropped_frames: u32,
    consecutive_healthy_frames: u32,
    total_dropped_frames: u64,
    total_tier_downgrades: u64,
    total_tier_upgrades: u64,
}

impl AdaptivePacingState {
    pub fn new(policy: AdaptivePacingPolicy) -> Result<Self, SpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            current_tier: RefreshTier::Hz60,
            consecutive_dropped_frames: 0,
            consecutive_healthy_frames: 0,
            total_dropped_frames: 0,
            total_tier_downgrades: 0,
            total_tier_upgrades: 0,
        })
    }

    pub fn current_tier(&self) -> RefreshTier {
        self.current_tier
    }

    pub fn consecutive_dropped_frames(&self) -> u32 {
        self.consecutive_dropped_frames
    }

    pub fn consecutive_healthy_frames(&self) -> u32 {
        self.consecutive_healthy_frames
    }

    pub fn total_dropped_frames(&self) -> u64 {
        self.total_dropped_frames
    }

    pub fn total_tier_downgrades(&self) -> u64 {
        self.total_tier_downgrades
    }

    pub fn total_tier_upgrades(&self) -> u64 {
        self.total_tier_upgrades
    }

    pub fn record_frame_telemetry(
        &mut self,
        render_time_us: u64,
        missed_vsync: bool,
    ) -> PacingTransition {
        let over_budget = missed_vsync || render_time_us > self.policy.frame_budget_us;
        if over_budget {
            self.total_dropped_frames = self.total_dropped_frames.saturating_add(1);
            self.consecutive_healthy_frames = 0;
            self.consecutive_dropped_frames = self.consecutive_dropped_frames.saturating_add(1);

            if self.consecutive_dropped_frames >= self.policy.drop_threshold_consecutive {
                if let Some(next_tier) = self.current_tier.step_down() {
                    let from = self.current_tier;
                    self.current_tier = next_tier;
                    self.consecutive_dropped_frames = 0;
                    self.total_tier_downgrades = self.total_tier_downgrades.saturating_add(1);
                    return PacingTransition::Downgraded {
                        from,
                        to: next_tier,
                        reason_zh: format!(
                            "连续掉帧达到阈值，帧率档位从 {}Hz 降频至 {}Hz",
                            from.hz(),
                            next_tier.hz()
                        ),
                    };
                }
            }
            return PacingTransition::Unchanged {
                tier: self.current_tier,
            };
        }

        self.consecutive_dropped_frames = 0;
        let recover_limit_us = self
            .policy
            .frame_budget_us
            .saturating_mul(u64::from(self.policy.recover_headroom_permille))
            / PERMILLE_BASE;
        if render_time_us <= recover_limit_us {
            self.consecutive_healthy_frames = self.consecutive_healthy_frames.saturating_add(1);
            if self.consecutive_healthy_frames >= self.policy.recover_threshold_consecutive {
                if let Some(next_tier) = self.current_tier.step_up() {
                    let from = self.current_tier;
                    self.current_tier = next_tier;
                    self.consecutive_healthy_frames = 0;
                    self.total_tier_upgrades = self.total_tier_upgrades.saturating_add(1);
                    return PacingTransition::Upgraded {
                        from,
                        to: next_tier,
                        reason_zh: format!(
                            "连续稳定帧达标，帧率档位从 {}Hz 恢复至 {}Hz",
                            from.hz(),
                            next_tier.hz()
                        ),
                    };
                }
            }
        } else {
            self.consecutive_healthy_frames = 0;
        }

        PacingTransition::Unchanged {
            tier: self.current_tier,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudgetConfig {
    pub total_ui_budget_us: u64,
    pub min_window_quota_us: u64,
    pub max_windows_per_vsync: usize,
    pub starvation_age_ticks: u64,
}

impl FrameBudgetConfig {
    pub fn default_config() -> Self {
        Self {
            total_ui_budget_us: 6_000,
            min_window_quota_us: 500,
            max_windows_per_vsync: 6,
            starvation_age_ticks: 6,
        }
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.total_ui_budget_us == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("单帧插件界面总预算必须大于 0 微秒"),
            });
        }
        if self.min_window_quota_us == 0 || self.min_window_quota_us > self.total_ui_budget_us {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("单窗口最小配额必须大于 0 且不超过总预算"),
            });
        }
        if self.max_windows_per_vsync == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("单次垂直同步最大调度窗口数必须大于 0"),
            });
        }
        if self.starvation_age_ticks == 0 {
            return Err(SpecError::InvalidPolicy {
                detail: String::from("防饥饿提升等待帧阈值必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirtySubmitOutcome {
    Queued,
    SuppressedWhileSuspended,
    DiscardedEmptyOrOutOfBounds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRegistration {
    pub id: PluginWindowId,
    pub logical_width: u32,
    pub logical_height: u32,
    pub dpi_scale: DpiScale,
    pub priority: WindowPriority,
    pub visibility: WindowVisibility,
    pub estimated_render_cost_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRenderDispatch {
    pub window_id: PluginWindowId,
    pub priority: WindowPriority,
    pub allocated_quota_us: u64,
    pub dirty_plan: DirtyRegionPlan,
    pub forced_by_resume: bool,
    pub forced_by_starvation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VsyncFrameSchedule {
    pub vsync_tick: u64,
    pub active_tier: RefreshTier,
    pub total_budget_us: u64,
    pub allocated_budget_us: u64,
    pub dispatches: Vec<WindowRenderDispatch>,
    pub throttled_windows: BTreeSet<PluginWindowId>,
    pub deferred_over_budget: BTreeSet<PluginWindowId>,
    pub suspended_windows: BTreeSet<PluginWindowId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowDiagnostics {
    pub window_id: PluginWindowId,
    pub viewport: PhysicalViewport,
    pub dpi_scale_milli: u32,
    pub priority: WindowPriority,
    pub visibility: WindowVisibility,
    pub suspension_state: WindowSuspensionState,
    pub pending_dirty_count: usize,
    pub last_rendered_tick: Option<u64>,
    pub total_rendered_frames: u64,
    pub total_full_frame_fallbacks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerDiagnostics {
    pub current_vsync_tick: Option<u64>,
    pub active_tier: RefreshTier,
    pub total_dropped_frames: u64,
    pub total_tier_downgrades: u64,
    pub total_tier_upgrades: u64,
    pub summary_zh: String,
    pub windows: BTreeMap<PluginWindowId, WindowDiagnostics>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidDpiScale {
        scale_milli: u32,
    },
    InvalidViewport {
        width: u32,
        height: u32,
    },
    InvalidPolicy {
        detail: String,
    },
    DuplicateWindowId {
        id: PluginWindowId,
    },
    WindowNotFound {
        id: PluginWindowId,
    },
    NonMonotonicVsyncTick {
        previous_tick: u64,
        received_tick: u64,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDpiScale { scale_milli } => write!(
                f,
                "非法高 DPI 缩放千分比 {}，允许范围为 {}..={}",
                scale_milli, MIN_DPI_SCALE_MILLI, MAX_DPI_SCALE_MILLI
            ),
            Self::InvalidViewport { width, height } => {
                write!(
                    f,
                    "非法插件窗口视口尺寸 {}x{}，宽高必须大于 0",
                    width, height
                )
            }
            Self::InvalidPolicy { detail } => write!(f, "规范策略参数非法：{}", detail),
            Self::DuplicateWindowId { id } => {
                write!(f, "插件窗口标识 {} 已存在，禁止重复注册", id.0)
            }
            Self::WindowNotFound { id } => write!(f, "未找到插件窗口标识 {}", id.0),
            Self::NonMonotonicVsyncTick {
                previous_tick,
                received_tick,
            } => write!(
                f,
                "垂直同步节拍必须严格递增，上次节拍为 {}，本次收到 {}",
                previous_tick, received_tick
            ),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone)]
struct PluginWindowEntry {
    id: PluginWindowId,
    viewport: PhysicalViewport,
    dpi_scale: DpiScale,
    priority: WindowPriority,
    visibility: WindowVisibility,
    suspension_state: WindowSuspensionState,
    estimated_render_cost_us: u64,
    pending_dirty_rects: Vec<PhysicalRect>,
    pending_full_frame_reason: Option<FullFrameFallbackReason>,
    first_dirty_tick: Option<u64>,
    last_rendered_tick: Option<u64>,
    total_rendered_frames: u64,
    total_full_frame_fallbacks: u64,
}

impl PluginWindowEntry {
    fn has_pending_work(&self) -> bool {
        matches!(
            self.suspension_state,
            WindowSuspensionState::PendingResumeFullRefresh { .. }
        ) || self.pending_full_frame_reason.is_some()
            || !self.pending_dirty_rects.is_empty()
    }

    fn is_resume_pending(&self) -> bool {
        matches!(
            self.suspension_state,
            WindowSuspensionState::PendingResumeFullRefresh { .. }
        )
    }
}

#[derive(Debug, Clone)]
pub struct PluginUiFrameScheduler {
    budget_config: FrameBudgetConfig,
    dirty_policy: DirtyRectPolicy,
    pacing: AdaptivePacingState,
    current_vsync_tick: Option<u64>,
    windows: BTreeMap<PluginWindowId, PluginWindowEntry>,
}

impl PluginUiFrameScheduler {
    pub fn new(
        budget_config: FrameBudgetConfig,
        dirty_policy: DirtyRectPolicy,
        pacing_policy: AdaptivePacingPolicy,
    ) -> Result<Self, SpecError> {
        budget_config.validate()?;
        dirty_policy.validate()?;
        let pacing = AdaptivePacingState::new(pacing_policy)?;
        Ok(Self {
            budget_config,
            dirty_policy,
            pacing,
            current_vsync_tick: None,
            windows: BTreeMap::new(),
        })
    }

    pub fn register_window(&mut self, reg: WindowRegistration) -> Result<(), SpecError> {
        if self.windows.contains_key(&reg.id) {
            return Err(SpecError::DuplicateWindowId { id: reg.id });
        }
        let viewport =
            PhysicalViewport::from_logical(reg.logical_width, reg.logical_height, reg.dpi_scale)?;
        let now_tick = match self.current_vsync_tick {
            Some(t) => t,
            None => 0,
        };
        let suspension_state = if reg.visibility.is_suspended() {
            WindowSuspensionState::Suspended {
                since_vsync_tick: now_tick,
                suppressed_invalidation_count: 0,
            }
        } else {
            WindowSuspensionState::Active
        };
        let entry = PluginWindowEntry {
            id: reg.id,
            viewport,
            dpi_scale: reg.dpi_scale,
            priority: reg.priority,
            visibility: reg.visibility,
            suspension_state,
            estimated_render_cost_us: reg.estimated_render_cost_us.max(1),
            pending_dirty_rects: Vec::new(),
            pending_full_frame_reason: None,
            first_dirty_tick: None,
            last_rendered_tick: None,
            total_rendered_frames: 0,
            total_full_frame_fallbacks: 0,
        };
        self.windows.insert(reg.id, entry);
        Ok(())
    }

    pub fn unregister_window(&mut self, id: PluginWindowId) -> Result<(), SpecError> {
        if self.windows.remove(&id).is_none() {
            return Err(SpecError::WindowNotFound { id });
        }
        Ok(())
    }

    pub fn set_window_visibility(
        &mut self,
        id: PluginWindowId,
        visibility: WindowVisibility,
    ) -> Result<(), SpecError> {
        let now_tick = match self.current_vsync_tick {
            Some(t) => t,
            None => 0,
        };
        let entry = self
            .windows
            .get_mut(&id)
            .ok_or(SpecError::WindowNotFound { id })?;
        let was_suspended = entry.visibility.is_suspended();
        let now_suspended = visibility.is_suspended();
        entry.visibility = visibility;

        if !was_suspended && now_suspended {
            entry.pending_dirty_rects.clear();
            entry.pending_full_frame_reason = None;
            entry.first_dirty_tick = None;
            entry.suspension_state = WindowSuspensionState::Suspended {
                since_vsync_tick: now_tick,
                suppressed_invalidation_count: 0,
            };
        } else if was_suspended && !now_suspended {
            let suppressed = match entry.suspension_state {
                WindowSuspensionState::Suspended {
                    suppressed_invalidation_count,
                    ..
                } => suppressed_invalidation_count,
                WindowSuspensionState::PendingResumeFullRefresh {
                    suppressed_invalidation_count,
                    ..
                } => suppressed_invalidation_count,
                WindowSuspensionState::Active => 0,
            };
            entry.pending_dirty_rects.clear();
            entry.pending_full_frame_reason = Some(FullFrameFallbackReason::ResumeFromSuspension);
            entry.first_dirty_tick = Some(now_tick);
            entry.suspension_state = WindowSuspensionState::PendingResumeFullRefresh {
                resumed_at_vsync_tick: now_tick,
                suppressed_invalidation_count: suppressed,
            };
        }
        Ok(())
    }

    pub fn set_window_priority(
        &mut self,
        id: PluginWindowId,
        priority: WindowPriority,
    ) -> Result<(), SpecError> {
        let entry = self
            .windows
            .get_mut(&id)
            .ok_or(SpecError::WindowNotFound { id })?;
        entry.priority = priority;
        Ok(())
    }

    pub fn update_window_metrics(
        &mut self,
        id: PluginWindowId,
        logical_width: u32,
        logical_height: u32,
        dpi_scale: DpiScale,
        estimated_render_cost_us: u64,
    ) -> Result<(), SpecError> {
        let new_viewport =
            PhysicalViewport::from_logical(logical_width, logical_height, dpi_scale)?;
        let now_tick = match self.current_vsync_tick {
            Some(t) => t,
            None => 0,
        };
        let entry = self
            .windows
            .get_mut(&id)
            .ok_or(SpecError::WindowNotFound { id })?;
        let metrics_changed = entry.viewport != new_viewport || entry.dpi_scale != dpi_scale;
        entry.viewport = new_viewport;
        entry.dpi_scale = dpi_scale;
        entry.estimated_render_cost_us = estimated_render_cost_us.max(1);
        if metrics_changed {
            entry.pending_dirty_rects.clear();
            if entry.visibility.is_suspended() {
                if let WindowSuspensionState::Suspended {
                    suppressed_invalidation_count,
                    ..
                } = &mut entry.suspension_state
                {
                    *suppressed_invalidation_count =
                        suppressed_invalidation_count.saturating_add(1);
                }
            } else {
                entry.pending_full_frame_reason =
                    Some(FullFrameFallbackReason::DpiOrViewportChanged);
                if entry.first_dirty_tick.is_none() {
                    entry.first_dirty_tick = Some(now_tick);
                }
            }
        }
        Ok(())
    }

    pub fn mark_dirty_logical(
        &mut self,
        id: PluginWindowId,
        logical_rect: LogicalRect,
    ) -> Result<DirtySubmitOutcome, SpecError> {
        let now_tick = match self.current_vsync_tick {
            Some(t) => t,
            None => 0,
        };
        let align_quantum = self.dirty_policy.pixel_align_quantum;
        let entry = self
            .windows
            .get_mut(&id)
            .ok_or(SpecError::WindowNotFound { id })?;

        if entry.visibility.is_suspended() {
            if let WindowSuspensionState::Suspended {
                suppressed_invalidation_count,
                ..
            } = &mut entry.suspension_state
            {
                *suppressed_invalidation_count = suppressed_invalidation_count.saturating_add(1);
            }
            return Ok(DirtySubmitOutcome::SuppressedWhileSuspended);
        }

        let Some(aligned) = align_logical_rect_to_physical(
            logical_rect,
            entry.dpi_scale,
            entry.viewport,
            align_quantum,
        ) else {
            return Ok(DirtySubmitOutcome::DiscardedEmptyOrOutOfBounds);
        };

        entry.pending_dirty_rects.push(aligned);
        if entry.first_dirty_tick.is_none() {
            entry.first_dirty_tick = Some(now_tick);
        }
        Ok(DirtySubmitOutcome::Queued)
    }

    pub fn mark_full_dirty(&mut self, id: PluginWindowId) -> Result<DirtySubmitOutcome, SpecError> {
        let now_tick = match self.current_vsync_tick {
            Some(t) => t,
            None => 0,
        };
        let entry = self
            .windows
            .get_mut(&id)
            .ok_or(SpecError::WindowNotFound { id })?;

        if entry.visibility.is_suspended() {
            if let WindowSuspensionState::Suspended {
                suppressed_invalidation_count,
                ..
            } = &mut entry.suspension_state
            {
                *suppressed_invalidation_count = suppressed_invalidation_count.saturating_add(1);
            }
            return Ok(DirtySubmitOutcome::SuppressedWhileSuspended);
        }

        entry.pending_dirty_rects.clear();
        if entry.pending_full_frame_reason != Some(FullFrameFallbackReason::ResumeFromSuspension) {
            entry.pending_full_frame_reason = Some(FullFrameFallbackReason::ExplicitInvalidation);
        }
        if entry.first_dirty_tick.is_none() {
            entry.first_dirty_tick = Some(now_tick);
        }
        Ok(DirtySubmitOutcome::Queued)
    }

    pub fn plan_vsync_frame(&mut self, vsync_tick: u64) -> Result<VsyncFrameSchedule, SpecError> {
        if let Some(prev) = self.current_vsync_tick {
            if vsync_tick <= prev {
                return Err(SpecError::NonMonotonicVsyncTick {
                    previous_tick: prev,
                    received_tick: vsync_tick,
                });
            }
        }
        self.current_vsync_tick = Some(vsync_tick);

        let active_tier = self.pacing.current_tier();
        let interval = active_tier.vsync_interval_ticks();
        let mut suspended_windows = BTreeSet::new();
        let mut throttled_windows = BTreeSet::new();
        let mut deferred_over_budget = BTreeSet::new();

        struct Candidate {
            id: PluginWindowId,
            priority: WindowPriority,
            forced_by_resume: bool,
            forced_by_starvation: bool,
            wait_ticks: u64,
            estimated_cost_us: u64,
        }

        let mut candidates: Vec<Candidate> = Vec::new();
        for (&id, entry) in &self.windows {
            if entry.visibility.is_suspended() {
                suspended_windows.insert(id);
                continue;
            }
            if !entry.has_pending_work() {
                continue;
            }
            let forced_by_resume = entry.is_resume_pending();
            let cadence_ready = match entry.last_rendered_tick {
                None => true,
                Some(last) => vsync_tick.saturating_sub(last) >= interval,
            };
            if !forced_by_resume && !cadence_ready {
                throttled_windows.insert(id);
                continue;
            }
            let wait_ticks = match entry.first_dirty_tick {
                Some(first) => vsync_tick.saturating_sub(first),
                None => 0,
            };
            let forced_by_starvation =
                !forced_by_resume && wait_ticks >= self.budget_config.starvation_age_ticks;
            candidates.push(Candidate {
                id,
                priority: entry.priority,
                forced_by_resume,
                forced_by_starvation,
                wait_ticks,
                estimated_cost_us: entry.estimated_render_cost_us,
            });
        }

        candidates.sort_by(|a, b| {
            b.forced_by_resume
                .cmp(&a.forced_by_resume)
                .then_with(|| b.forced_by_starvation.cmp(&a.forced_by_starvation))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| b.wait_ticks.cmp(&a.wait_ticks))
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut admitted: Vec<Candidate> = Vec::new();
        let mut reserved_budget_us: u64 = 0;
        for cand in candidates {
            let min_needed = cand
                .estimated_cost_us
                .max(self.budget_config.min_window_quota_us);
            let within_count = admitted.len() < self.budget_config.max_windows_per_vsync;
            let within_budget = reserved_budget_us.saturating_add(min_needed)
                <= self.budget_config.total_ui_budget_us
                || (admitted.is_empty() && cand.forced_by_resume);

            if within_count && within_budget {
                let effective_reserve = min_needed.min(self.budget_config.total_ui_budget_us);
                reserved_budget_us = reserved_budget_us.saturating_add(effective_reserve);
                admitted.push(cand);
            } else {
                deferred_over_budget.insert(cand.id);
            }
        }

        let total_weight: u64 = admitted
            .iter()
            .map(|c| c.priority.budget_weight())
            .sum::<u64>()
            .max(1);
        let mut remaining_budget = self.budget_config.total_ui_budget_us;
        let mut allocated_budget_us: u64 = 0;
        let mut dispatches: Vec<WindowRenderDispatch> = Vec::new();

        for (idx, cand) in admitted.iter().enumerate() {
            let windows_left = admitted.len().saturating_sub(idx + 1) as u64;
            let min_reserve_for_others =
                windows_left.saturating_mul(self.budget_config.min_window_quota_us);
            let max_for_this = remaining_budget.saturating_sub(min_reserve_for_others);
            let weighted_share = self
                .budget_config
                .total_ui_budget_us
                .saturating_mul(cand.priority.budget_weight())
                / total_weight;
            let quota = weighted_share
                .max(self.budget_config.min_window_quota_us)
                .min(max_for_this)
                .max(remaining_budget.min(self.budget_config.min_window_quota_us));
            remaining_budget = remaining_budget.saturating_sub(quota);
            allocated_budget_us = allocated_budget_us.saturating_add(quota);

            if let Some(entry) = self.windows.get_mut(&cand.id) {
                let dirty_plan = if cand.forced_by_resume {
                    DirtyRegionPlan::FullFrame {
                        bounds: entry.viewport.full_rect(),
                        reason: FullFrameFallbackReason::ResumeFromSuspension,
                    }
                } else if let Some(reason) = entry.pending_full_frame_reason {
                    DirtyRegionPlan::FullFrame {
                        bounds: entry.viewport.full_rect(),
                        reason,
                    }
                } else {
                    merge_dirty_rects(
                        &entry.pending_dirty_rects,
                        entry.viewport,
                        &self.dirty_policy,
                    )?
                };

                if matches!(dirty_plan, DirtyRegionPlan::FullFrame { .. }) {
                    entry.total_full_frame_fallbacks =
                        entry.total_full_frame_fallbacks.saturating_add(1);
                }
                entry.pending_dirty_rects.clear();
                entry.pending_full_frame_reason = None;
                entry.first_dirty_tick = None;
                entry.last_rendered_tick = Some(vsync_tick);
                entry.total_rendered_frames = entry.total_rendered_frames.saturating_add(1);
                if cand.forced_by_resume {
                    entry.suspension_state = WindowSuspensionState::Active;
                }

                dispatches.push(WindowRenderDispatch {
                    window_id: cand.id,
                    priority: cand.priority,
                    allocated_quota_us: quota,
                    dirty_plan,
                    forced_by_resume: cand.forced_by_resume,
                    forced_by_starvation: cand.forced_by_starvation,
                });
            }
        }

        if remaining_budget > 0 {
            if let Some(top_dispatch) = dispatches.first_mut() {
                top_dispatch.allocated_quota_us = top_dispatch
                    .allocated_quota_us
                    .saturating_add(remaining_budget);
                allocated_budget_us = allocated_budget_us.saturating_add(remaining_budget);
            }
        }

        Ok(VsyncFrameSchedule {
            vsync_tick,
            active_tier,
            total_budget_us: self.budget_config.total_ui_budget_us,
            allocated_budget_us,
            dispatches,
            throttled_windows,
            deferred_over_budget,
            suspended_windows,
        })
    }

    pub fn commit_frame_telemetry(
        &mut self,
        total_render_time_us: u64,
        missed_vsync: bool,
    ) -> PacingTransition {
        self.pacing
            .record_frame_telemetry(total_render_time_us, missed_vsync)
    }

    pub fn active_tier(&self) -> RefreshTier {
        self.pacing.current_tier()
    }

    pub fn diagnostics(&self) -> SchedulerDiagnostics {
        let mut window_diags = BTreeMap::new();
        let mut suspended_count: usize = 0;
        for (&id, entry) in &self.windows {
            if entry.visibility.is_suspended() {
                suspended_count += 1;
            }
            window_diags.insert(
                id,
                WindowDiagnostics {
                    window_id: entry.id,
                    viewport: entry.viewport,
                    dpi_scale_milli: entry.dpi_scale.scale_milli(),
                    priority: entry.priority,
                    visibility: entry.visibility,
                    suspension_state: entry.suspension_state,
                    pending_dirty_count: entry.pending_dirty_rects.len(),
                    last_rendered_tick: entry.last_rendered_tick,
                    total_rendered_frames: entry.total_rendered_frames,
                    total_full_frame_fallbacks: entry.total_full_frame_fallbacks,
                },
            );
        }
        let summary_zh = format!(
            "当前刷新档位 {}Hz，已注册插件窗口 {} 个（其中挂起 {} 个），累计掉帧 {} 次（降频 {} 次，升频 {} 次）",
            self.pacing.current_tier().hz(),
            self.windows.len(),
            suspended_count,
            self.pacing.total_dropped_frames(),
            self.pacing.total_tier_downgrades(),
            self.pacing.total_tier_upgrades()
        );
        SchedulerDiagnostics {
            current_vsync_tick: self.current_vsync_tick,
            active_tier: self.pacing.current_tier(),
            total_dropped_frames: self.pacing.total_dropped_frames(),
            total_tier_downgrades: self.pacing.total_tier_downgrades(),
            total_tier_upgrades: self.pacing.total_tier_upgrades(),
            summary_zh,
            windows: window_diags,
        }
    }
}

#[cfg(test)]
mod tests;
