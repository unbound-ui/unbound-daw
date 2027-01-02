use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut current = hash;
    for byte in bytes {
        current ^= u64::from(*byte);
        current = current.wrapping_mul(0x0000_0100_0000_01b3);
    }
    current
}

fn fnv1a_start() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn format_hex_u64(value: u64) -> String {
    format!("{value:016x}")
}

fn clamp_u32(value: u32, min_val: u32, max_val: u32) -> u32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn mul_div_round_u32(value: u32, numer: u32, denom: u32) -> u32 {
    if denom == 0 {
        return value;
    }
    let wide = (u64::from(value))
        .saturating_mul(u64::from(numer))
        .saturating_add(u64::from(denom) / 2)
        / u64::from(denom);
    if wide > u64::from(u32::MAX) {
        u32::MAX
    } else {
        wide as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackHeightZoomError {
    EmptyTrackId,
    DuplicateTrackId(String),
    TrackNotFound(String),
    TrackHeightLocked(String),
    InvalidHeightValue {
        height_px: u32,
        min_px: u32,
        max_px: u32,
    },
    InvalidPresetBounds {
        preset: TrackHeightPreset,
        height_px: u32,
        min_px: u32,
        max_px: u32,
    },
    PresetOrderNotMonotonic {
        lower: TrackHeightPreset,
        higher: TrackHeightPreset,
    },
    InvalidViewportHeight {
        height_px: u32,
    },
    InvalidAnchorRatio {
        ratio_bps: u16,
    },
    InvalidAutoZoomTarget {
        target_px: u32,
        min_px: u32,
        max_px: u32,
    },
    InvalidAutoZoomFraction {
        fraction_bps: u16,
    },
    InvalidSpacingPx {
        spacing_px: u32,
        max_spacing_px: u32,
    },
    InvalidTrackOverrides {
        track_id: String,
        min_px: u32,
        max_px: u32,
    },
    EmptyTrackList,
    SnapshotNotFound(u64),
    SnapshotLimitExceeded {
        max_snapshots: usize,
    },
}

impl fmt::Display for TrackHeightZoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "轨道标识重复：{id}"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{id}"),
            Self::TrackHeightLocked(id) => write!(f, "轨道高度已锁定，拒绝修改：{id}"),
            Self::InvalidHeightValue {
                height_px,
                min_px,
                max_px,
            } => write!(
                f,
                "轨道高度像素值越界：{height_px}px，允许范围为 [{min_px}px, {max_px}px]"
            ),
            Self::InvalidPresetBounds {
                preset,
                height_px,
                min_px,
                max_px,
            } => write!(
                f,
                "预设「{}」高度越界：{height_px}px，允许范围为 [{min_px}px, {max_px}px]",
                preset.label_zh()
            ),
            Self::PresetOrderNotMonotonic { lower, higher } => write!(
                f,
                "预设高度必须严格单调递增：「{}」不得高于或等于「{}」",
                lower.label_zh(),
                higher.label_zh()
            ),
            Self::InvalidViewportHeight { height_px } => {
                write!(f, "视口高度非法：{height_px}px，必须大于 0")
            }
            Self::InvalidAnchorRatio { ratio_bps } => {
                write!(f, "锚点比例越界：{ratio_bps} bps，允许范围为 [0, 10000]")
            }
            Self::InvalidAutoZoomTarget {
                target_px,
                min_px,
                max_px,
            } => write!(
                f,
                "自动放大目标高度越界：{target_px}px，允许范围为 [{min_px}px, {max_px}px]"
            ),
            Self::InvalidAutoZoomFraction { fraction_bps } => {
                write!(
                    f,
                    "自动放大视口占比越界：{fraction_bps} bps，允许范围为 [100, 10000]"
                )
            }
            Self::InvalidSpacingPx {
                spacing_px,
                max_spacing_px,
            } => write!(
                f,
                "轨道间距越界：{spacing_px}px，允许范围为 [0px, {max_spacing_px}px]"
            ),
            Self::InvalidTrackOverrides {
                track_id,
                min_px,
                max_px,
            } => write!(
                f,
                "轨道「{track_id}」自定义高度上下限非法：min={min_px}px，max={max_px}px"
            ),
            Self::EmptyTrackList => write!(f, "当前编曲视图没有可用轨道"),
            Self::SnapshotNotFound(id) => write!(f, "未找到指定的高度历史快照：{id}"),
            Self::SnapshotLimitExceeded { max_snapshots } => {
                write!(f, "历史快照数量已达上限：{max_snapshots}")
            }
        }
    }
}

impl std::error::Error for TrackHeightZoomError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackHeightPreset {
    Minimal,
    Compact,
    Standard,
    Expanded,
    FullScreen,
}

impl TrackHeightPreset {
    pub fn all() -> [TrackHeightPreset; 5] {
        [
            Self::Minimal,
            Self::Compact,
            Self::Standard,
            Self::Expanded,
            Self::FullScreen,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Minimal => "极简",
            Self::Compact => "紧凑",
            Self::Standard => "标准",
            Self::Expanded => "展开",
            Self::FullScreen => "全屏",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Compact => "compact",
            Self::Standard => "standard",
            Self::Expanded => "expanded",
            Self::FullScreen => "full_screen",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Minimal => 0,
            Self::Compact => 1,
            Self::Standard => 2,
            Self::Expanded => 3,
            Self::FullScreen => 4,
        }
    }

    pub fn step_up(self) -> TrackHeightPreset {
        match self {
            Self::Minimal => Self::Compact,
            Self::Compact => Self::Standard,
            Self::Standard => Self::Expanded,
            Self::Expanded | Self::FullScreen => Self::FullScreen,
        }
    }

    pub fn step_down(self) -> TrackHeightPreset {
        match self {
            Self::Minimal | Self::Compact => Self::Minimal,
            Self::Standard => Self::Compact,
            Self::Expanded => Self::Standard,
            Self::FullScreen => Self::Expanded,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetTable {
    pub minimal_px: u32,
    pub compact_px: u32,
    pub standard_px: u32,
    pub expanded_px: u32,
    pub full_screen_min_px: u32,
    pub min_allowed_px: u32,
    pub max_allowed_px: u32,
    pub track_spacing_px: u32,
}

impl Default for PresetTable {
    fn default() -> Self {
        Self {
            minimal_px: 28,
            compact_px: 44,
            standard_px: 72,
            expanded_px: 128,
            full_screen_min_px: 240,
            min_allowed_px: 20,
            max_allowed_px: 960,
            track_spacing_px: 1,
        }
    }
}

impl PresetTable {
    pub fn validate(&self) -> Result<(), TrackHeightZoomError> {
        if self.min_allowed_px == 0 || self.min_allowed_px >= self.max_allowed_px {
            return Err(TrackHeightZoomError::InvalidHeightValue {
                height_px: self.min_allowed_px,
                min_px: 1,
                max_px: self.max_allowed_px,
            });
        }
        if self.track_spacing_px > 64 {
            return Err(TrackHeightZoomError::InvalidSpacingPx {
                spacing_px: self.track_spacing_px,
                max_spacing_px: 64,
            });
        }
        let entries = [
            (TrackHeightPreset::Minimal, self.minimal_px),
            (TrackHeightPreset::Compact, self.compact_px),
            (TrackHeightPreset::Standard, self.standard_px),
            (TrackHeightPreset::Expanded, self.expanded_px),
            (TrackHeightPreset::FullScreen, self.full_screen_min_px),
        ];
        for (preset, height_px) in entries {
            if height_px < self.min_allowed_px || height_px > self.max_allowed_px {
                return Err(TrackHeightZoomError::InvalidPresetBounds {
                    preset,
                    height_px,
                    min_px: self.min_allowed_px,
                    max_px: self.max_allowed_px,
                });
            }
        }
        for pair in entries.windows(2) {
            let (lower_preset, lower_px) = pair[0];
            let (higher_preset, higher_px) = pair[1];
            if lower_px >= higher_px {
                return Err(TrackHeightZoomError::PresetOrderNotMonotonic {
                    lower: lower_preset,
                    higher: higher_preset,
                });
            }
        }
        Ok(())
    }

    pub fn height_for(&self, preset: TrackHeightPreset, viewport_height_px: u32) -> u32 {
        let raw = match preset {
            TrackHeightPreset::Minimal => self.minimal_px,
            TrackHeightPreset::Compact => self.compact_px,
            TrackHeightPreset::Standard => self.standard_px,
            TrackHeightPreset::Expanded => self.expanded_px,
            TrackHeightPreset::FullScreen => viewport_height_px.max(self.full_screen_min_px),
        };
        clamp_u32(raw, self.min_allowed_px, self.max_allowed_px)
    }

    pub fn nearest_preset(&self, height_px: u32, viewport_height_px: u32) -> TrackHeightPreset {
        let mut best_preset = TrackHeightPreset::Standard;
        let mut best_distance = u32::MAX;
        for preset in TrackHeightPreset::all() {
            let candidate_px = self.height_for(preset, viewport_height_px);
            let distance = height_px.abs_diff(candidate_px);
            if distance < best_distance {
                best_distance = distance;
                best_preset = preset;
            }
        }
        best_preset
    }

    fn feed_hash(&self, hash: u64) -> u64 {
        let mut h = hash;
        for val in [
            self.minimal_px,
            self.compact_px,
            self.standard_px,
            self.expanded_px,
            self.full_screen_min_px,
            self.min_allowed_px,
            self.max_allowed_px,
            self.track_spacing_px,
        ] {
            h = fnv1a_update(h, &val.to_le_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeightLockMode {
    Unlocked,
    LockedManual,
    LockedByFolder,
}

impl HeightLockMode {
    pub fn is_locked(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::LockedManual => "手动锁定",
            Self::LockedByFolder => "随编组锁定",
        }
    }

    fn code_byte(self) -> u8 {
        match self {
            Self::Unlocked => 0,
            Self::LockedManual => 1,
            Self::LockedByFolder => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackHeightEntry {
    pub track_id: String,
    pub display_name: String,
    pub order_index: usize,
    pub visible: bool,
    pub preset: TrackHeightPreset,
    pub base_height_px: u32,
    pub effective_height_px: u32,
    pub lock_mode: HeightLockMode,
    pub auto_zoom_eligible: bool,
    pub auto_zoom_active: bool,
    pub is_focused: bool,
    pub is_selected: bool,
    pub min_height_override_px: Option<u32>,
    pub max_height_override_px: Option<u32>,
    pub last_manual_height_px: u32,
}

impl TrackHeightEntry {
    pub fn is_locked(&self) -> bool {
        self.lock_mode.is_locked()
    }

    pub fn effective_bounds(&self, table: &PresetTable) -> (u32, u32) {
        let min_px = self
            .min_height_override_px
            .unwrap_or(table.min_allowed_px)
            .max(table.min_allowed_px);
        let max_px = self
            .max_height_override_px
            .unwrap_or(table.max_allowed_px)
            .min(table.max_allowed_px);
        if min_px <= max_px {
            (min_px, max_px)
        } else {
            (table.min_allowed_px, table.max_allowed_px)
        }
    }

    pub fn clamp_height(&self, height_px: u32, table: &PresetTable) -> u32 {
        let (min_px, max_px) = self.effective_bounds(table);
        clamp_u32(height_px, min_px, max_px)
    }

    fn to_saved_state(&self) -> SavedTrackHeightState {
        SavedTrackHeightState {
            preset: self.preset,
            base_height_px: self.base_height_px,
            effective_height_px: self.effective_height_px,
            lock_mode: self.lock_mode,
            auto_zoom_active: self.auto_zoom_active,
            visible: self.visible,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoZoomTarget {
    Preset(TrackHeightPreset),
    FixedHeightPx(u32),
    ViewportFractionBps(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoZoomPolicy {
    pub enabled: bool,
    pub target: AutoZoomTarget,
    pub only_grow: bool,
    pub collapse_previous_on_switch: bool,
    pub min_delta_px: u32,
    pub expand_focused_only_on_multi_select: bool,
}

impl Default for AutoZoomPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            target: AutoZoomTarget::Preset(TrackHeightPreset::Expanded),
            only_grow: true,
            collapse_previous_on_switch: true,
            min_delta_px: 4,
            expand_focused_only_on_multi_select: true,
        }
    }
}

impl AutoZoomPolicy {
    pub fn validate(
        &self,
        table: &PresetTable,
        viewport_height_px: u32,
    ) -> Result<(), TrackHeightZoomError> {
        if viewport_height_px == 0 {
            return Err(TrackHeightZoomError::InvalidViewportHeight {
                height_px: viewport_height_px,
            });
        }
        match self.target {
            AutoZoomTarget::Preset(_) => Ok(()),
            AutoZoomTarget::FixedHeightPx(target_px) => {
                if target_px < table.min_allowed_px || target_px > table.max_allowed_px {
                    Err(TrackHeightZoomError::InvalidAutoZoomTarget {
                        target_px,
                        min_px: table.min_allowed_px,
                        max_px: table.max_allowed_px,
                    })
                } else {
                    Ok(())
                }
            }
            AutoZoomTarget::ViewportFractionBps(fraction_bps) => {
                if !(100..=10_000).contains(&fraction_bps) {
                    Err(TrackHeightZoomError::InvalidAutoZoomFraction { fraction_bps })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn resolve_target_px(
        &self,
        base_height_px: u32,
        table: &PresetTable,
        viewport_height_px: u32,
    ) -> Result<u32, TrackHeightZoomError> {
        self.validate(table, viewport_height_px)?;
        let raw_target = match self.target {
            AutoZoomTarget::Preset(preset) => table.height_for(preset, viewport_height_px),
            AutoZoomTarget::FixedHeightPx(target_px) => target_px,
            AutoZoomTarget::ViewportFractionBps(fraction_bps) => {
                mul_div_round_u32(viewport_height_px, u32::from(fraction_bps), 10_000)
            }
        };
        let clamped = clamp_u32(raw_target, table.min_allowed_px, table.max_allowed_px);
        let candidate = if self.only_grow {
            base_height_px.max(clamped)
        } else {
            clamped
        };
        if candidate.abs_diff(base_height_px) < self.min_delta_px {
            Ok(base_height_px)
        } else {
            Ok(candidate)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrollAnchorStrategy {
    TopVisibleTrack,
    ViewportCenterPoint,
    FocusedTrackTop,
    FocusedTrackCenter,
    PinnedTrack { track_id: String, ratio_bps: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportAnchorSnapshot {
    pub anchor_track_id: String,
    pub ratio_within_track_bps: u16,
    pub viewport_offset_px: u32,
    pub previous_scroll_y_px: u32,
    pub viewport_height_px: u32,
    pub strategy: ScrollAnchorStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportState {
    pub viewport_height_px: u32,
    pub scroll_y_px: u32,
    pub overscan_px: u32,
    pub anchor_strategy: ScrollAnchorStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLayoutSpan {
    pub track_id: String,
    pub top_px: u32,
    pub bottom_px: u32,
    pub height_px: u32,
    pub visible_in_viewport: bool,
    pub fully_visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutSnapshot {
    pub total_content_height_px: u32,
    pub max_scroll_y_px: u32,
    pub scroll_y_px: u32,
    pub viewport_height_px: u32,
    pub visible_track_count: usize,
    pub spans: Vec<TrackLayoutSpan>,
    pub checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    Updated {
        previous_px: u32,
        new_px: u32,
    },
    Unchanged {
        height_px: u32,
    },
    SkippedLocked {
        height_px: u32,
        lock_mode: HeightLockMode,
    },
    SkippedHidden,
    SkippedIneligible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub operation: String,
    pub updated_count: usize,
    pub skipped_locked_count: usize,
    pub skipped_hidden_count: usize,
    pub skipped_ineligible_count: usize,
    pub unchanged_count: usize,
    pub anchor_used: Option<ViewportAnchorSnapshot>,
    pub previous_scroll_y_px: u32,
    pub new_scroll_y_px: u32,
    pub scroll_delta_px: i64,
    pub per_track: BTreeMap<String, ApplyOutcome>,
    pub checksum_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTrackHeightState {
    pub preset: TrackHeightPreset,
    pub base_height_px: u32,
    pub effective_height_px: u32,
    pub lock_mode: HeightLockMode,
    pub auto_zoom_active: bool,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightHistorySnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub global_preset: TrackHeightPreset,
    pub scroll_y_px: u32,
    pub focused_track_id: Option<String>,
    pub selected_track_ids: BTreeSet<String>,
    pub auto_zoom_enabled: bool,
    pub track_states: BTreeMap<String, SavedTrackHeightState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeightDiagnostic {
    pub severity: DiagnosticSeverity,
    pub track_id: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangeTrackHeightController {
    presets: PresetTable,
    global_preset: TrackHeightPreset,
    auto_zoom_policy: AutoZoomPolicy,
    viewport: ViewportState,
    tracks: BTreeMap<String, TrackHeightEntry>,
    track_order: Vec<String>,
    focused_track_id: Option<String>,
    selected_track_ids: BTreeSet<String>,
    snapshots: BTreeMap<u64, HeightHistorySnapshot>,
    next_snapshot_id: u64,
    max_snapshots: usize,
    revision: u64,
}

impl ArrangeTrackHeightController {
    pub fn new(
        presets: PresetTable,
        auto_zoom_policy: AutoZoomPolicy,
        viewport_height_px: u32,
    ) -> Result<Self, TrackHeightZoomError> {
        presets.validate()?;
        if viewport_height_px == 0 {
            return Err(TrackHeightZoomError::InvalidViewportHeight {
                height_px: viewport_height_px,
            });
        }
        auto_zoom_policy.validate(&presets, viewport_height_px)?;
        Ok(Self {
            presets,
            global_preset: TrackHeightPreset::Standard,
            auto_zoom_policy,
            viewport: ViewportState {
                viewport_height_px,
                scroll_y_px: 0,
                overscan_px: 0,
                anchor_strategy: ScrollAnchorStrategy::TopVisibleTrack,
            },
            tracks: BTreeMap::new(),
            track_order: Vec::new(),
            focused_track_id: None,
            selected_track_ids: BTreeSet::new(),
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
            max_snapshots: 64,
            revision: 0,
        })
    }

    pub fn with_defaults(viewport_height_px: u32) -> Result<Self, TrackHeightZoomError> {
        Self::new(
            PresetTable::default(),
            AutoZoomPolicy::default(),
            viewport_height_px,
        )
    }

    pub fn register_track(
        &mut self,
        track_id: &str,
        display_name: &str,
        initial_preset: TrackHeightPreset,
    ) -> Result<(), TrackHeightZoomError> {
        let trimmed = track_id.trim();
        if trimmed.is_empty() {
            return Err(TrackHeightZoomError::EmptyTrackId);
        }
        if self.tracks.contains_key(trimmed) {
            return Err(TrackHeightZoomError::DuplicateTrackId(trimmed.to_string()));
        }
        let height_px = self
            .presets
            .height_for(initial_preset, self.viewport.viewport_height_px);
        let order_index = self.track_order.len();
        let entry = TrackHeightEntry {
            track_id: trimmed.to_string(),
            display_name: display_name.trim().to_string(),
            order_index,
            visible: true,
            preset: initial_preset,
            base_height_px: height_px,
            effective_height_px: height_px,
            lock_mode: HeightLockMode::Unlocked,
            auto_zoom_eligible: true,
            auto_zoom_active: false,
            is_focused: false,
            is_selected: false,
            min_height_override_px: None,
            max_height_override_px: None,
            last_manual_height_px: height_px,
        };
        self.tracks.insert(trimmed.to_string(), entry);
        self.track_order.push(trimmed.to_string());
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: &str) -> Result<(), TrackHeightZoomError> {
        if self.tracks.remove(track_id).is_none() {
            return Err(TrackHeightZoomError::TrackNotFound(track_id.to_string()));
        }
        self.track_order.retain(|id| id != track_id);
        for (idx, id) in self.track_order.iter().enumerate() {
            if let Some(entry) = self.tracks.get_mut(id) {
                entry.order_index = idx;
            }
        }
        if self.focused_track_id.as_deref() == Some(track_id) {
            self.focused_track_id = None;
        }
        self.selected_track_ids.remove(track_id);
        let max_scroll = self.compute_max_scroll_y();
        if self.viewport.scroll_y_px > max_scroll {
            self.viewport.scroll_y_px = max_scroll;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_visibility(
        &mut self,
        track_id: &str,
        visible: bool,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        if !self.tracks.contains_key(track_id) {
            return Err(TrackHeightZoomError::TrackNotFound(track_id.to_string()));
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let mut per_track = BTreeMap::new();
        if let Some(entry) = self.tracks.get_mut(track_id) {
            if entry.visible == visible {
                per_track.insert(
                    track_id.to_string(),
                    ApplyOutcome::Unchanged {
                        height_px: entry.effective_height_px,
                    },
                );
            } else {
                entry.visible = visible;
                if !visible && entry.auto_zoom_active {
                    entry.auto_zoom_active = false;
                    entry.effective_height_px = entry.base_height_px;
                }
                per_track.insert(
                    track_id.to_string(),
                    if visible {
                        ApplyOutcome::Updated {
                            previous_px: 0,
                            new_px: entry.effective_height_px,
                        }
                    } else {
                        ApplyOutcome::SkippedHidden
                    },
                );
            }
        }
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report("切换轨道可见性", per_track, anchor, prev_scroll, new_scroll))
    }

    pub fn set_track_lock(
        &mut self,
        track_id: &str,
        lock_mode: HeightLockMode,
    ) -> Result<(), TrackHeightZoomError> {
        let entry = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| TrackHeightZoomError::TrackNotFound(track_id.to_string()))?;
        entry.lock_mode = lock_mode;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_auto_zoom_eligible(
        &mut self,
        track_id: &str,
        eligible: bool,
    ) -> Result<(), TrackHeightZoomError> {
        let entry = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| TrackHeightZoomError::TrackNotFound(track_id.to_string()))?;
        entry.auto_zoom_eligible = eligible;
        if !eligible && entry.auto_zoom_active && !entry.is_locked() {
            entry.auto_zoom_active = false;
            entry.effective_height_px = entry.base_height_px;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_height_overrides(
        &mut self,
        track_id: &str,
        min_px: Option<u32>,
        max_px: Option<u32>,
    ) -> Result<(), TrackHeightZoomError> {
        let global_min = self.presets.min_allowed_px;
        let global_max = self.presets.max_allowed_px;
        let effective_min = min_px.unwrap_or(global_min);
        let effective_max = max_px.unwrap_or(global_max);
        if effective_min < global_min || effective_max > global_max || effective_min > effective_max
        {
            return Err(TrackHeightZoomError::InvalidTrackOverrides {
                track_id: track_id.to_string(),
                min_px: effective_min,
                max_px: effective_max,
            });
        }
        let presets = self.presets.clone();
        let viewport_height_px = self.viewport.viewport_height_px;
        let entry = self
            .tracks
            .get_mut(track_id)
            .ok_or_else(|| TrackHeightZoomError::TrackNotFound(track_id.to_string()))?;
        entry.min_height_override_px = min_px;
        entry.max_height_override_px = max_px;
        if !entry.is_locked() {
            entry.base_height_px = entry.clamp_height(entry.base_height_px, &presets);
            entry.effective_height_px = entry.clamp_height(entry.effective_height_px, &presets);
            entry.preset = presets.nearest_preset(entry.base_height_px, viewport_height_px);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_height_manual(
        &mut self,
        track_id: &str,
        height_px: u32,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        let entry_snapshot = self
            .tracks
            .get(track_id)
            .ok_or_else(|| TrackHeightZoomError::TrackNotFound(track_id.to_string()))?;
        if entry_snapshot.is_locked() {
            return Err(TrackHeightZoomError::TrackHeightLocked(
                track_id.to_string(),
            ));
        }
        let (min_px, max_px) = entry_snapshot.effective_bounds(&self.presets);
        if height_px < min_px || height_px > max_px {
            return Err(TrackHeightZoomError::InvalidHeightValue {
                height_px,
                min_px,
                max_px,
            });
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let mut per_track = BTreeMap::new();
        let presets = self.presets.clone();
        let viewport_height_px = self.viewport.viewport_height_px;
        if let Some(entry) = self.tracks.get_mut(track_id) {
            let previous_px = entry.effective_height_px;
            entry.base_height_px = height_px;
            entry.effective_height_px = height_px;
            entry.last_manual_height_px = height_px;
            entry.auto_zoom_active = false;
            entry.preset = presets.nearest_preset(height_px, viewport_height_px);
            let outcome = if previous_px == height_px {
                ApplyOutcome::Unchanged { height_px }
            } else {
                ApplyOutcome::Updated {
                    previous_px,
                    new_px: height_px,
                }
            };
            per_track.insert(track_id.to_string(), outcome);
        }
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "手动调整轨道高度",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn set_track_preset(
        &mut self,
        track_id: &str,
        preset: TrackHeightPreset,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        let target_px = self
            .presets
            .height_for(preset, self.viewport.viewport_height_px);
        let entry_snapshot = self
            .tracks
            .get(track_id)
            .ok_or_else(|| TrackHeightZoomError::TrackNotFound(track_id.to_string()))?;
        if entry_snapshot.is_locked() {
            return Err(TrackHeightZoomError::TrackHeightLocked(
                track_id.to_string(),
            ));
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let mut per_track = BTreeMap::new();
        let presets = self.presets.clone();
        if let Some(entry) = self.tracks.get_mut(track_id) {
            let clamped = entry.clamp_height(target_px, &presets);
            let previous_px = entry.effective_height_px;
            entry.preset = preset;
            entry.base_height_px = clamped;
            entry.effective_height_px = clamped;
            entry.auto_zoom_active = false;
            let outcome = if previous_px == clamped {
                ApplyOutcome::Unchanged { height_px: clamped }
            } else {
                ApplyOutcome::Updated {
                    previous_px,
                    new_px: clamped,
                }
            };
            per_track.insert(track_id.to_string(), outcome);
        }
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "应用单轨高度预设",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn apply_global_preset(
        &mut self,
        preset: TrackHeightPreset,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        if self.tracks.is_empty() {
            return Err(TrackHeightZoomError::EmptyTrackList);
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let base_target_px = self
            .presets
            .height_for(preset, self.viewport.viewport_height_px);
        let presets = self.presets.clone();
        let auto_policy = self.auto_zoom_policy.clone();
        let viewport_height_px = self.viewport.viewport_height_px;
        let zoom_targets = self.compute_desired_auto_zoom_tracks();
        let mut per_track = BTreeMap::new();
        for id in self.track_order.clone() {
            if let Some(entry) = self.tracks.get_mut(&id) {
                if !entry.visible {
                    per_track.insert(id, ApplyOutcome::SkippedHidden);
                    continue;
                }
                if entry.is_locked() {
                    per_track.insert(
                        id,
                        ApplyOutcome::SkippedLocked {
                            height_px: entry.effective_height_px,
                            lock_mode: entry.lock_mode,
                        },
                    );
                    continue;
                }
                let previous_px = entry.effective_height_px;
                let clamped_base = entry.clamp_height(base_target_px, &presets);
                entry.preset = preset;
                entry.base_height_px = clamped_base;
                let should_zoom =
                    auto_policy.enabled && entry.auto_zoom_eligible && zoom_targets.contains(&id);
                let final_px = if should_zoom {
                    let zoomed = auto_policy.resolve_target_px(
                        clamped_base,
                        &presets,
                        viewport_height_px,
                    )?;
                    entry.auto_zoom_active = zoomed != clamped_base;
                    entry.clamp_height(zoomed, &presets)
                } else {
                    entry.auto_zoom_active = false;
                    clamped_base
                };
                entry.effective_height_px = final_px;
                let outcome = if previous_px == final_px {
                    ApplyOutcome::Unchanged {
                        height_px: final_px,
                    }
                } else {
                    ApplyOutcome::Updated {
                        previous_px,
                        new_px: final_px,
                    }
                };
                per_track.insert(id, outcome);
            }
        }
        self.global_preset = preset;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "应用全局高度预设",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn step_global_preset(
        &mut self,
        zoom_in: bool,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        let next = if zoom_in {
            self.global_preset.step_up()
        } else {
            self.global_preset.step_down()
        };
        self.apply_global_preset(next)
    }

    pub fn zoom_to_fit_all_visible(&mut self) -> Result<ApplyReport, TrackHeightZoomError> {
        let visible_ids = self.visible_track_ids();
        if visible_ids.is_empty() {
            return Err(TrackHeightZoomError::EmptyTrackList);
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let spacing_total = (visible_ids.len().saturating_sub(1) as u32)
            .saturating_mul(self.presets.track_spacing_px);
        let locked_height_total: u32 = visible_ids
            .iter()
            .filter_map(|id| self.tracks.get(id))
            .filter(|entry| entry.is_locked())
            .map(|entry| entry.effective_height_px)
            .fold(0u32, |acc, h| acc.saturating_add(h));
        let unlocked_ids: Vec<String> = visible_ids
            .iter()
            .filter(|id| {
                self.tracks
                    .get(id.as_str())
                    .map(|e| !e.is_locked())
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let remaining = self
            .viewport
            .viewport_height_px
            .saturating_sub(spacing_total)
            .saturating_sub(locked_height_total);
        let per_unlocked = if unlocked_ids.is_empty() {
            self.presets.min_allowed_px
        } else {
            clamp_u32(
                remaining / (unlocked_ids.len() as u32),
                self.presets.min_allowed_px,
                self.presets.max_allowed_px,
            )
        };
        let presets = self.presets.clone();
        let viewport_height_px = self.viewport.viewport_height_px;
        let mut per_track = BTreeMap::new();
        for id in self.track_order.clone() {
            if let Some(entry) = self.tracks.get_mut(&id) {
                if !entry.visible {
                    per_track.insert(id, ApplyOutcome::SkippedHidden);
                    continue;
                }
                if entry.is_locked() {
                    per_track.insert(
                        id,
                        ApplyOutcome::SkippedLocked {
                            height_px: entry.effective_height_px,
                            lock_mode: entry.lock_mode,
                        },
                    );
                    continue;
                }
                let previous_px = entry.effective_height_px;
                let clamped = entry.clamp_height(per_unlocked, &presets);
                entry.base_height_px = clamped;
                entry.effective_height_px = clamped;
                entry.auto_zoom_active = false;
                entry.preset = presets.nearest_preset(clamped, viewport_height_px);
                let outcome = if previous_px == clamped {
                    ApplyOutcome::Unchanged { height_px: clamped }
                } else {
                    ApplyOutcome::Updated {
                        previous_px,
                        new_px: clamped,
                    }
                };
                per_track.insert(id, outcome);
            }
        }
        self.global_preset = self
            .presets
            .nearest_preset(per_unlocked, self.viewport.viewport_height_px);
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "缩放以适配所有可见轨道",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn set_viewport_height(
        &mut self,
        viewport_height_px: u32,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        if viewport_height_px == 0 {
            return Err(TrackHeightZoomError::InvalidViewportHeight {
                height_px: viewport_height_px,
            });
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        self.viewport.viewport_height_px = viewport_height_px;
        let per_track = self.reconcile_auto_zoom_internal()?;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "调整视口高度并保持锚点",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn set_scroll_y(&mut self, scroll_y_px: u32) -> u32 {
        let max_scroll = self.compute_max_scroll_y();
        let clamped = scroll_y_px.min(max_scroll);
        self.viewport.scroll_y_px = clamped;
        self.revision = self.revision.saturating_add(1);
        clamped
    }

    pub fn set_anchor_strategy(
        &mut self,
        strategy: ScrollAnchorStrategy,
    ) -> Result<(), TrackHeightZoomError> {
        if let ScrollAnchorStrategy::PinnedTrack {
            track_id,
            ratio_bps,
        } = &strategy
        {
            if *ratio_bps > 10_000 {
                return Err(TrackHeightZoomError::InvalidAnchorRatio {
                    ratio_bps: *ratio_bps,
                });
            }
            if !self.tracks.contains_key(track_id) {
                return Err(TrackHeightZoomError::TrackNotFound(track_id.clone()));
            }
        }
        self.viewport.anchor_strategy = strategy;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_auto_zoom_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        self.auto_zoom_policy.enabled = enabled;
        let per_track = self.reconcile_auto_zoom_internal()?;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "切换选中轨自动放大",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn set_auto_zoom_policy(
        &mut self,
        policy: AutoZoomPolicy,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        policy.validate(&self.presets, self.viewport.viewport_height_px)?;
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        self.auto_zoom_policy = policy;
        let per_track = self.reconcile_auto_zoom_internal()?;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "更新自动放大策略",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn set_focused_track(
        &mut self,
        track_id: Option<&str>,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        if let Some(id) = track_id
            && !self.tracks.contains_key(id)
        {
            return Err(TrackHeightZoomError::TrackNotFound(id.to_string()));
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        self.focused_track_id = track_id.map(str::to_string);
        self.selected_track_ids.clear();
        if let Some(id) = track_id {
            self.selected_track_ids.insert(id.to_string());
        }
        for (id, entry) in &mut self.tracks {
            entry.is_focused = track_id == Some(id.as_str());
            entry.is_selected = self.selected_track_ids.contains(id);
        }
        let per_track = self.reconcile_auto_zoom_internal()?;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report("切换焦点轨道", per_track, anchor, prev_scroll, new_scroll))
    }

    pub fn set_selected_tracks(
        &mut self,
        track_ids: &BTreeSet<String>,
        primary_focus: Option<&str>,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        for id in track_ids {
            if !self.tracks.contains_key(id) {
                return Err(TrackHeightZoomError::TrackNotFound(id.clone()));
            }
        }
        if let Some(focus) = primary_focus
            && !self.tracks.contains_key(focus)
        {
            return Err(TrackHeightZoomError::TrackNotFound(focus.to_string()));
        }
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        self.selected_track_ids = track_ids.clone();
        self.focused_track_id = primary_focus.map(str::to_string).or_else(|| {
            if track_ids.len() == 1 {
                track_ids.iter().next().cloned()
            } else {
                None
            }
        });
        for (id, entry) in &mut self.tracks {
            entry.is_selected = self.selected_track_ids.contains(id);
            entry.is_focused = self.focused_track_id.as_deref() == Some(id.as_str());
        }
        let per_track = self.reconcile_auto_zoom_internal()?;
        let new_scroll = self.apply_anchor_or_clamp(&anchor);
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "更新多选轨道集合",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    fn compute_desired_auto_zoom_tracks(&self) -> BTreeSet<String> {
        let mut desired = BTreeSet::new();
        if !self.auto_zoom_policy.enabled {
            return desired;
        }
        if self.auto_zoom_policy.expand_focused_only_on_multi_select {
            if let Some(ref focused) = self.focused_track_id {
                desired.insert(focused.clone());
            } else if self.selected_track_ids.len() == 1
                && let Some(only) = self.selected_track_ids.iter().next()
            {
                desired.insert(only.clone());
            }
        } else {
            for id in &self.selected_track_ids {
                desired.insert(id.clone());
            }
            if let Some(ref focused) = self.focused_track_id {
                desired.insert(focused.clone());
            }
        }
        desired
    }

    fn reconcile_auto_zoom_internal(
        &mut self,
    ) -> Result<BTreeMap<String, ApplyOutcome>, TrackHeightZoomError> {
        let desired = self.compute_desired_auto_zoom_tracks();
        let presets = self.presets.clone();
        let policy = self.auto_zoom_policy.clone();
        let viewport_height_px = self.viewport.viewport_height_px;
        let mut per_track = BTreeMap::new();
        for id in self.track_order.clone() {
            if let Some(entry) = self.tracks.get_mut(&id) {
                if !entry.visible {
                    per_track.insert(id, ApplyOutcome::SkippedHidden);
                    continue;
                }
                if entry.is_locked() {
                    per_track.insert(
                        id,
                        ApplyOutcome::SkippedLocked {
                            height_px: entry.effective_height_px,
                            lock_mode: entry.lock_mode,
                        },
                    );
                    continue;
                }
                let previous_px = entry.effective_height_px;
                if desired.contains(&id) {
                    if !entry.auto_zoom_eligible {
                        per_track.insert(id, ApplyOutcome::SkippedIneligible);
                        continue;
                    }
                    let zoomed = policy.resolve_target_px(
                        entry.base_height_px,
                        &presets,
                        viewport_height_px,
                    )?;
                    let clamped = entry.clamp_height(zoomed, &presets);
                    entry.auto_zoom_active = clamped != entry.base_height_px;
                    entry.effective_height_px = clamped;
                    let outcome = if previous_px == clamped {
                        ApplyOutcome::Unchanged { height_px: clamped }
                    } else {
                        ApplyOutcome::Updated {
                            previous_px,
                            new_px: clamped,
                        }
                    };
                    per_track.insert(id, outcome);
                } else if entry.auto_zoom_active && policy.collapse_previous_on_switch {
                    entry.auto_zoom_active = false;
                    let restored = entry.clamp_height(entry.base_height_px, &presets);
                    entry.effective_height_px = restored;
                    let outcome = if previous_px == restored {
                        ApplyOutcome::Unchanged {
                            height_px: restored,
                        }
                    } else {
                        ApplyOutcome::Updated {
                            previous_px,
                            new_px: restored,
                        }
                    };
                    per_track.insert(id, outcome);
                } else {
                    per_track.insert(
                        id,
                        ApplyOutcome::Unchanged {
                            height_px: previous_px,
                        },
                    );
                }
            }
        }
        Ok(per_track)
    }

    pub fn capture_anchor(&self) -> Option<ViewportAnchorSnapshot> {
        let layout = self.compute_layout();
        if layout.spans.is_empty() {
            return None;
        }
        let scroll_y = self.viewport.scroll_y_px;
        let vh = self.viewport.viewport_height_px;
        match &self.viewport.anchor_strategy {
            ScrollAnchorStrategy::TopVisibleTrack => {
                let span = layout
                    .spans
                    .iter()
                    .find(|s| s.bottom_px > scroll_y)
                    .or_else(|| layout.spans.first())?;
                let offset_inside = scroll_y.saturating_sub(span.top_px);
                let ratio_bps = if span.height_px == 0 {
                    0
                } else {
                    mul_div_round_u32(offset_inside, 10_000, span.height_px).min(10_000) as u16
                };
                Some(ViewportAnchorSnapshot {
                    anchor_track_id: span.track_id.clone(),
                    ratio_within_track_bps: ratio_bps,
                    viewport_offset_px: 0,
                    previous_scroll_y_px: scroll_y,
                    viewport_height_px: vh,
                    strategy: self.viewport.anchor_strategy.clone(),
                })
            }
            ScrollAnchorStrategy::ViewportCenterPoint => {
                let center_y = scroll_y.saturating_add(vh / 2);
                let span = layout
                    .spans
                    .iter()
                    .find(|s| s.bottom_px > center_y)
                    .or_else(|| layout.spans.last())?;
                let offset_inside = center_y.saturating_sub(span.top_px).min(span.height_px);
                let ratio_bps = if span.height_px == 0 {
                    0
                } else {
                    mul_div_round_u32(offset_inside, 10_000, span.height_px).min(10_000) as u16
                };
                Some(ViewportAnchorSnapshot {
                    anchor_track_id: span.track_id.clone(),
                    ratio_within_track_bps: ratio_bps,
                    viewport_offset_px: vh / 2,
                    previous_scroll_y_px: scroll_y,
                    viewport_height_px: vh,
                    strategy: self.viewport.anchor_strategy.clone(),
                })
            }
            ScrollAnchorStrategy::FocusedTrackTop => {
                let focused = self.focused_track_id.as_ref()?;
                let span = layout.spans.iter().find(|s| s.track_id == *focused)?;
                let viewport_offset_px = span.top_px.saturating_sub(scroll_y).min(vh);
                Some(ViewportAnchorSnapshot {
                    anchor_track_id: span.track_id.clone(),
                    ratio_within_track_bps: 0,
                    viewport_offset_px,
                    previous_scroll_y_px: scroll_y,
                    viewport_height_px: vh,
                    strategy: self.viewport.anchor_strategy.clone(),
                })
            }
            ScrollAnchorStrategy::FocusedTrackCenter => {
                let focused = self.focused_track_id.as_ref()?;
                let span = layout.spans.iter().find(|s| s.track_id == *focused)?;
                let track_center = span.top_px.saturating_add(span.height_px / 2);
                let viewport_offset_px = track_center.saturating_sub(scroll_y).min(vh);
                Some(ViewportAnchorSnapshot {
                    anchor_track_id: span.track_id.clone(),
                    ratio_within_track_bps: 5_000,
                    viewport_offset_px,
                    previous_scroll_y_px: scroll_y,
                    viewport_height_px: vh,
                    strategy: self.viewport.anchor_strategy.clone(),
                })
            }
            ScrollAnchorStrategy::PinnedTrack {
                track_id,
                ratio_bps,
            } => {
                let span = layout.spans.iter().find(|s| s.track_id == *track_id)?;
                let anchor_y = span.top_px.saturating_add(mul_div_round_u32(
                    span.height_px,
                    u32::from(*ratio_bps),
                    10_000,
                ));
                let viewport_offset_px = anchor_y.saturating_sub(scroll_y).min(vh);
                Some(ViewportAnchorSnapshot {
                    anchor_track_id: span.track_id.clone(),
                    ratio_within_track_bps: *ratio_bps,
                    viewport_offset_px,
                    previous_scroll_y_px: scroll_y,
                    viewport_height_px: vh,
                    strategy: self.viewport.anchor_strategy.clone(),
                })
            }
        }
    }

    pub fn restore_scroll_for_anchor(&mut self, anchor: &ViewportAnchorSnapshot) -> u32 {
        let layout = self.compute_layout();
        let new_scroll = if let Some(span) = layout
            .spans
            .iter()
            .find(|s| s.track_id == anchor.anchor_track_id)
        {
            let offset_in_track = mul_div_round_u32(
                span.height_px,
                u32::from(anchor.ratio_within_track_bps.min(10_000)),
                10_000,
            );
            let anchor_y = span.top_px.saturating_add(offset_in_track);
            anchor_y.saturating_sub(anchor.viewport_offset_px)
        } else {
            anchor.previous_scroll_y_px
        };
        let clamped = new_scroll.min(layout.max_scroll_y_px);
        self.viewport.scroll_y_px = clamped;
        clamped
    }

    fn apply_anchor_or_clamp(&mut self, anchor: &Option<ViewportAnchorSnapshot>) -> u32 {
        if let Some(snap) = anchor {
            self.restore_scroll_for_anchor(snap)
        } else {
            let max_scroll = self.compute_max_scroll_y();
            let clamped = self.viewport.scroll_y_px.min(max_scroll);
            self.viewport.scroll_y_px = clamped;
            clamped
        }
    }

    fn compute_max_scroll_y(&self) -> u32 {
        let total = self.compute_total_content_height();
        total.saturating_sub(self.viewport.viewport_height_px)
    }

    fn compute_total_content_height(&self) -> u32 {
        let mut total = 0u32;
        let mut seen = 0usize;
        for id in &self.track_order {
            if let Some(entry) = self.tracks.get(id)
                && entry.visible
            {
                if seen > 0 {
                    total = total.saturating_add(self.presets.track_spacing_px);
                }
                total = total.saturating_add(entry.effective_height_px);
                seen += 1;
            }
        }
        total
    }

    pub fn compute_layout(&self) -> LayoutSnapshot {
        let mut spans = Vec::new();
        let mut cursor_y = 0u32;
        let mut visible_track_count = 0usize;
        let view_top = self.viewport.scroll_y_px;
        let view_bottom = view_top.saturating_add(self.viewport.viewport_height_px);
        let overscan_top = view_top.saturating_sub(self.viewport.overscan_px);
        let overscan_bottom = view_bottom.saturating_add(self.viewport.overscan_px);
        for id in &self.track_order {
            if let Some(entry) = self.tracks.get(id)
                && entry.visible
            {
                if visible_track_count > 0 {
                    cursor_y = cursor_y.saturating_add(self.presets.track_spacing_px);
                }
                let top_px = cursor_y;
                let bottom_px = cursor_y.saturating_add(entry.effective_height_px);
                let visible_in_viewport = bottom_px > overscan_top && top_px < overscan_bottom;
                let fully_visible = top_px >= view_top && bottom_px <= view_bottom;
                spans.push(TrackLayoutSpan {
                    track_id: id.clone(),
                    top_px,
                    bottom_px,
                    height_px: entry.effective_height_px,
                    visible_in_viewport,
                    fully_visible,
                });
                cursor_y = bottom_px;
                visible_track_count += 1;
            }
        }
        let total_content_height_px = cursor_y;
        let max_scroll_y_px =
            total_content_height_px.saturating_sub(self.viewport.viewport_height_px);
        let scroll_y_px = self.viewport.scroll_y_px.min(max_scroll_y_px);
        let mut h = fnv1a_start();
        h = fnv1a_update(h, &total_content_height_px.to_le_bytes());
        h = fnv1a_update(h, &scroll_y_px.to_le_bytes());
        h = fnv1a_update(h, &self.viewport.viewport_height_px.to_le_bytes());
        for span in &spans {
            h = fnv1a_update(h, span.track_id.as_bytes());
            h = fnv1a_update(h, &span.top_px.to_le_bytes());
            h = fnv1a_update(h, &span.height_px.to_le_bytes());
        }
        LayoutSnapshot {
            total_content_height_px,
            max_scroll_y_px,
            scroll_y_px,
            viewport_height_px: self.viewport.viewport_height_px,
            visible_track_count,
            spans,
            checksum_hex: format!("thz-layout-{}", format_hex_u64(h)),
        }
    }

    pub fn save_snapshot(&mut self, label: &str) -> Result<u64, TrackHeightZoomError> {
        if self.snapshots.len() >= self.max_snapshots {
            return Err(TrackHeightZoomError::SnapshotLimitExceeded {
                max_snapshots: self.max_snapshots,
            });
        }
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let mut track_states = BTreeMap::new();
        for (id, entry) in &self.tracks {
            track_states.insert(id.clone(), entry.to_saved_state());
        }
        let snapshot = HeightHistorySnapshot {
            snapshot_id,
            label: label.trim().to_string(),
            global_preset: self.global_preset,
            scroll_y_px: self.viewport.scroll_y_px,
            focused_track_id: self.focused_track_id.clone(),
            selected_track_ids: self.selected_track_ids.clone(),
            auto_zoom_enabled: self.auto_zoom_policy.enabled,
            track_states,
        };
        self.snapshots.insert(snapshot_id, snapshot);
        Ok(snapshot_id)
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot_id: u64,
    ) -> Result<ApplyReport, TrackHeightZoomError> {
        let snapshot = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(TrackHeightZoomError::SnapshotNotFound(snapshot_id))?;
        let anchor = self.capture_anchor();
        let prev_scroll = self.viewport.scroll_y_px;
        let mut per_track = BTreeMap::new();
        self.global_preset = snapshot.global_preset;
        self.auto_zoom_policy.enabled = snapshot.auto_zoom_enabled;
        self.focused_track_id = snapshot
            .focused_track_id
            .filter(|id| self.tracks.contains_key(id));
        self.selected_track_ids = snapshot
            .selected_track_ids
            .into_iter()
            .filter(|id| self.tracks.contains_key(id))
            .collect();
        for id in self.track_order.clone() {
            if let Some(entry) = self.tracks.get_mut(&id) {
                entry.is_focused = self.focused_track_id.as_deref() == Some(id.as_str());
                entry.is_selected = self.selected_track_ids.contains(&id);
                if let Some(saved) = snapshot.track_states.get(&id) {
                    let previous_px = entry.effective_height_px;
                    entry.preset = saved.preset;
                    entry.base_height_px = saved.base_height_px;
                    entry.effective_height_px = saved.effective_height_px;
                    entry.lock_mode = saved.lock_mode;
                    entry.auto_zoom_active = saved.auto_zoom_active;
                    entry.visible = saved.visible;
                    let outcome = if previous_px == saved.effective_height_px {
                        ApplyOutcome::Unchanged {
                            height_px: previous_px,
                        }
                    } else {
                        ApplyOutcome::Updated {
                            previous_px,
                            new_px: saved.effective_height_px,
                        }
                    };
                    per_track.insert(id, outcome);
                }
            }
        }
        let max_scroll = self.compute_max_scroll_y();
        let new_scroll = snapshot.scroll_y_px.min(max_scroll);
        self.viewport.scroll_y_px = new_scroll;
        self.revision = self.revision.saturating_add(1);
        Ok(self.build_report(
            "恢复轨道高度历史快照",
            per_track,
            anchor,
            prev_scroll,
            new_scroll,
        ))
    }

    pub fn diagnose(&self) -> Vec<HeightDiagnostic> {
        let mut diagnostics = Vec::new();
        let visible_ids = self.visible_track_ids();
        if visible_ids.is_empty() {
            diagnostics.push(HeightDiagnostic {
                severity: DiagnosticSeverity::Warning,
                track_id: None,
                message_zh: "当前编曲视图没有可见轨道".to_string(),
            });
            return diagnostics;
        }
        for id in &visible_ids {
            if let Some(entry) = self.tracks.get(id) {
                if entry.is_locked() && entry.is_focused && self.auto_zoom_policy.enabled {
                    diagnostics.push(HeightDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        track_id: Some(id.clone()),
                        message_zh: format!(
                            "焦点轨道「{}」已锁定（{}），跳过自动放大",
                            entry.display_name,
                            entry.lock_mode.label_zh()
                        ),
                    });
                }
                if entry.effective_height_px > self.viewport.viewport_height_px {
                    diagnostics.push(HeightDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        track_id: Some(id.clone()),
                        message_zh: format!(
                            "轨道「{}」当前高度 {}px 超出视口高度 {}px",
                            entry.display_name,
                            entry.effective_height_px,
                            self.viewport.viewport_height_px
                        ),
                    });
                }
            }
        }
        diagnostics
    }

    fn build_report(
        &self,
        operation: &str,
        per_track: BTreeMap<String, ApplyOutcome>,
        anchor_used: Option<ViewportAnchorSnapshot>,
        previous_scroll_y_px: u32,
        new_scroll_y_px: u32,
    ) -> ApplyReport {
        let mut updated_count = 0usize;
        let mut skipped_locked_count = 0usize;
        let mut skipped_hidden_count = 0usize;
        let mut skipped_ineligible_count = 0usize;
        let mut unchanged_count = 0usize;
        for outcome in per_track.values() {
            match outcome {
                ApplyOutcome::Updated { .. } => updated_count += 1,
                ApplyOutcome::Unchanged { .. } => unchanged_count += 1,
                ApplyOutcome::SkippedLocked { .. } => skipped_locked_count += 1,
                ApplyOutcome::SkippedHidden => skipped_hidden_count += 1,
                ApplyOutcome::SkippedIneligible => skipped_ineligible_count += 1,
            }
        }
        let scroll_delta_px = i64::from(new_scroll_y_px) - i64::from(previous_scroll_y_px);
        ApplyReport {
            operation: operation.to_string(),
            updated_count,
            skipped_locked_count,
            skipped_hidden_count,
            skipped_ineligible_count,
            unchanged_count,
            anchor_used,
            previous_scroll_y_px,
            new_scroll_y_px,
            scroll_delta_px,
            per_track,
            checksum_hex: self.checksum_hex(),
        }
    }

    pub fn track_entry(&self, track_id: &str) -> Option<&TrackHeightEntry> {
        self.tracks.get(track_id)
    }

    pub fn visible_track_ids(&self) -> Vec<String> {
        self.track_order
            .iter()
            .filter(|id| {
                self.tracks
                    .get(id.as_str())
                    .map(|e| e.visible)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn locked_track_ids(&self) -> BTreeSet<String> {
        self.tracks
            .iter()
            .filter(|(_, e)| e.is_locked())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn auto_zoomed_track_ids(&self) -> BTreeSet<String> {
        self.tracks
            .iter()
            .filter(|(_, e)| e.auto_zoom_active)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn global_preset(&self) -> TrackHeightPreset {
        self.global_preset
    }

    pub fn viewport(&self) -> &ViewportState {
        &self.viewport
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn checksum_hex(&self) -> String {
        let mut h = fnv1a_start();
        h = self.presets.feed_hash(h);
        h = fnv1a_update(h, &[self.global_preset.rank()]);
        h = fnv1a_update(h, &self.viewport.viewport_height_px.to_le_bytes());
        h = fnv1a_update(h, &self.viewport.scroll_y_px.to_le_bytes());
        h = fnv1a_update(h, &[u8::from(self.auto_zoom_policy.enabled)]);
        for id in &self.track_order {
            if let Some(entry) = self.tracks.get(id) {
                h = fnv1a_update(h, entry.track_id.as_bytes());
                h = fnv1a_update(h, &[u8::from(entry.visible)]);
                h = fnv1a_update(h, &[entry.preset.rank()]);
                h = fnv1a_update(h, &entry.base_height_px.to_le_bytes());
                h = fnv1a_update(h, &entry.effective_height_px.to_le_bytes());
                h = fnv1a_update(h, &[entry.lock_mode.code_byte()]);
                h = fnv1a_update(h, &[u8::from(entry.auto_zoom_active)]);
            }
        }
        format!("thz-state-{}", format_hex_u64(h))
    }
}

#[cfg(test)]
mod tests;
