use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_EXPANDED_HEIGHT_PX: u32 = 40;
const MAX_EXPANDED_HEIGHT_PX: u32 = 360;
const DEFAULT_EXPANDED_HEIGHT_PX: u32 = 84;
const MIN_COLLAPSED_HEIGHT_PX: u32 = 16;
const MAX_COLLAPSED_HEIGHT_PX: u32 = 40;
const DEFAULT_COLLAPSED_HEIGHT_PX: u32 = 24;
const COMPACT_HEIGHT_PX: u32 = 52;
const STANDARD_HEIGHT_PX: u32 = 84;
const TALL_HEIGHT_PX: u32 = 144;
const DEFAULT_MAX_PINNED_LANES: usize = 4;
const DEFAULT_MAX_VISIBLE_LANES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    Audio,
    Instrument,
    Midi,
    Bus,
    AuxSend,
    Vca,
    Master,
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginCategory {
    Eq,
    Dynamics,
    Reverb,
    Delay,
    Modulation,
    Synth,
    Sampler,
    Utility,
    Metering,
    ThirdParty,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamSourceKind {
    ChannelStrip {
        control_key: String,
    },
    SendSlot {
        send_index: u8,
    },
    InsertPlugin {
        plugin_id: String,
        plugin_name: String,
        category: PluginCategory,
    },
    InstrumentPlugin {
        plugin_id: String,
        plugin_name: String,
        category: PluginCategory,
    },
    MidiCc {
        cc_number: u8,
    },
    MacroControl {
        macro_index: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamSourceFilter {
    ChannelStrip,
    SendSlot,
    InsertPlugin,
    InstrumentPlugin,
    MidiCc,
    MacroControl,
}

impl ParamSourceKind {
    pub fn filter_tag(&self) -> ParamSourceFilter {
        match self {
            Self::ChannelStrip { .. } => ParamSourceFilter::ChannelStrip,
            Self::SendSlot { .. } => ParamSourceFilter::SendSlot,
            Self::InsertPlugin { .. } => ParamSourceFilter::InsertPlugin,
            Self::InstrumentPlugin { .. } => ParamSourceFilter::InstrumentPlugin,
            Self::MidiCc { .. } => ParamSourceFilter::MidiCc,
            Self::MacroControl { .. } => ParamSourceFilter::MacroControl,
        }
    }

    pub fn plugin_id(&self) -> Option<&str> {
        match self {
            Self::InsertPlugin { plugin_id, .. } | Self::InstrumentPlugin { plugin_id, .. } => {
                Some(plugin_id.as_str())
            }
            _ => None,
        }
    }

    pub fn plugin_name(&self) -> Option<&str> {
        match self {
            Self::InsertPlugin { plugin_name, .. } | Self::InstrumentPlugin { plugin_name, .. } => {
                Some(plugin_name.as_str())
            }
            _ => None,
        }
    }

    pub fn plugin_category(&self) -> Option<PluginCategory> {
        match self {
            Self::InsertPlugin { category, .. } | Self::InstrumentPlugin { category, .. } => {
                Some(*category)
            }
            _ => None,
        }
    }

    pub fn match_signature(&self) -> String {
        match self {
            Self::ChannelStrip { control_key } => format!("channel:{control_key}"),
            Self::SendSlot { send_index } => format!("send:{send_index}"),
            Self::InsertPlugin {
                plugin_id,
                category,
                ..
            } => format!("insert:{plugin_id}:{category:?}"),
            Self::InstrumentPlugin {
                plugin_id,
                category,
                ..
            } => format!("instrument:{plugin_id}:{category:?}"),
            Self::MidiCc { cc_number } => format!("midicc:{cc_number}"),
            Self::MacroControl { macro_index } => format!("macro:{macro_index}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchSource {
    PluginUi,
    MidiCc,
    ControlSurface,
    MixerFader,
    Inspector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActiveFilterMode {
    AllLanes,
    ActiveDataOnly,
    ActiveAndArmed,
    ActiveAndTouched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LastTouchedPinPolicy {
    Disabled,
    PinWithinTrack,
    PinGloballyAndFocusTrack,
    PinTemporaryUntilCollapse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaneHeightTier {
    Compact,
    Standard,
    Tall,
    Custom(u32),
}

impl LaneHeightTier {
    pub fn resolve_px(self) -> u32 {
        match self {
            Self::Compact => COMPACT_HEIGHT_PX,
            Self::Standard => STANDARD_HEIGHT_PX,
            Self::Tall => TALL_HEIGHT_PX,
            Self::Custom(px) => px.clamp(MIN_EXPANDED_HEIGHT_PX, MAX_EXPANDED_HEIGHT_PX),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultiTrackSyncScope {
    SingleTrackOnly,
    SelectedTracks,
    SameChannelKind,
    TrackGroup(String),
    AllTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultiTrackSyncMode {
    Independent,
    MirrorExpandCollapse,
    MirrorWithMatchingParam,
    MirrorHeightAndCollapse,
    ExclusiveAccordion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverflowGuardPolicy {
    Reject,
    ClampToBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilterPreset {
    ActiveOnly,
    ChannelStripCore,
    PluginParamsOnly,
    SendLevelsOnly,
    InstrumentAndMidiCc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationLaneViewError {
    EmptyTrackId,
    EmptyLaneId,
    EmptyParamName,
    EmptyGroupId,
    DuplicateTrackId(String),
    DuplicateLaneId {
        track_id: String,
        lane_id: String,
    },
    TrackNotFound(String),
    LaneNotFound {
        track_id: String,
        lane_id: String,
    },
    InvalidHeightBounds {
        min_px: u32,
        max_px: u32,
    },
    HeightOutOfRange {
        requested_px: u32,
        min_px: u32,
        max_px: u32,
    },
    ZeroBudgetLimit,
    VisibleLaneBudgetExceeded {
        requested_lanes: usize,
        max_lanes: usize,
    },
    TrackLayoutLocked(String),
    InvalidPinLimit,
}

impl fmt::Display for AutomationLaneViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::EmptyLaneId => write!(f, "自动化泳道标识不能为空"),
            Self::EmptyParamName => write!(f, "自动化参数名称不能为空"),
            Self::EmptyGroupId => write!(f, "轨道编组标识不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "轨道标识重复：{id}"),
            Self::DuplicateLaneId { track_id, lane_id } => {
                write!(f, "轨道 {track_id} 中存在重复的自动化泳道标识：{lane_id}")
            }
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{id}"),
            Self::LaneNotFound { track_id, lane_id } => {
                write!(f, "轨道 {track_id} 中未找到自动化泳道：{lane_id}")
            }
            Self::InvalidHeightBounds { min_px, max_px } => {
                write!(
                    f,
                    "泳道高度范围配置无效：最小值 {min_px}px 大于最大值 {max_px}px"
                )
            }
            Self::HeightOutOfRange {
                requested_px,
                min_px,
                max_px,
            } => write!(
                f,
                "请求高度 {requested_px}px 超出允许范围 [{min_px}px, {max_px}px]"
            ),
            Self::ZeroBudgetLimit => write!(f, "最大可见泳道预算必须大于零"),
            Self::VisibleLaneBudgetExceeded {
                requested_lanes,
                max_lanes,
            } => write!(
                f,
                "多轨同步展开请求 {requested_lanes} 条可见泳道，超出预算上限 {max_lanes}"
            ),
            Self::TrackLayoutLocked(id) => write!(f, "轨道布局已锁定，无法变更展开状态：{id}"),
            Self::InvalidPinLimit => write!(f, "置顶泳道数量上限必须大于零"),
        }
    }
}

impl std::error::Error for AutomationLaneViewError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneDataState {
    pub point_count: usize,
    pub has_non_default_value: bool,
    pub is_bypassed: bool,
    pub is_read_enabled: bool,
    pub is_write_armed: bool,
    pub has_modulation_link: bool,
}

impl LaneDataState {
    pub fn empty() -> Self {
        Self {
            point_count: 0,
            has_non_default_value: false,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: false,
        }
    }

    pub fn has_automation_data(&self) -> bool {
        self.point_count > 0 || self.has_non_default_value || self.has_modulation_link
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneViewMemory {
    pub expanded_height_px: u32,
    pub collapsed_height_px: u32,
    pub is_collapsed: bool,
    pub height_tier: LaneHeightTier,
    pub manually_pinned: bool,
    pub auto_pinned_temporary: bool,
}

impl LaneViewMemory {
    pub fn standard() -> Self {
        Self {
            expanded_height_px: DEFAULT_EXPANDED_HEIGHT_PX,
            collapsed_height_px: DEFAULT_COLLAPSED_HEIGHT_PX,
            is_collapsed: false,
            height_tier: LaneHeightTier::Standard,
            manually_pinned: false,
            auto_pinned_temporary: false,
        }
    }

    pub fn effective_height_px(&self) -> u32 {
        if self.is_collapsed {
            self.collapsed_height_px
        } else {
            self.expanded_height_px
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneSpec {
    pub lane_id: String,
    pub param_name: String,
    pub slot_order: u32,
    pub source: ParamSourceKind,
    pub data_state: LaneDataState,
    pub memory: LaneViewMemory,
    pub last_touch_seq: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAutomationMemory {
    pub track_lanes_expanded: bool,
    pub last_open_lane_ids: BTreeSet<String>,
    pub default_lane_height_px: u32,
    pub remember_individual_heights: bool,
}

impl TrackAutomationMemory {
    pub fn standard() -> Self {
        Self {
            track_lanes_expanded: true,
            last_open_lane_ids: BTreeSet::new(),
            default_lane_height_px: DEFAULT_EXPANDED_HEIGHT_PX,
            remember_individual_heights: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAutomationState {
    pub track_id: String,
    pub track_name: String,
    pub display_order: u32,
    pub channel_kind: ChannelKind,
    pub group_id: Option<String>,
    pub is_selected: bool,
    pub is_layout_locked: bool,
    pub memory: TrackAutomationMemory,
    pub lanes: BTreeMap<String, AutomationLaneSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastTouchedRecord {
    pub track_id: String,
    pub lane_id: String,
    pub touch_seq: u64,
    pub timestamp_ms: u64,
    pub source: TouchSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneFilterQuery {
    pub active_mode: ActiveFilterMode,
    pub channel_kinds: BTreeSet<ChannelKind>,
    pub source_filters: BTreeSet<ParamSourceFilter>,
    pub plugin_ids: BTreeSet<String>,
    pub plugin_categories: BTreeSet<PluginCategory>,
    pub name_query: Option<String>,
    pub include_bypassed: bool,
    pub only_manually_pinned: bool,
}

impl LaneFilterQuery {
    pub fn all() -> Self {
        Self {
            active_mode: ActiveFilterMode::AllLanes,
            channel_kinds: BTreeSet::new(),
            source_filters: BTreeSet::new(),
            plugin_ids: BTreeSet::new(),
            plugin_categories: BTreeSet::new(),
            name_query: None,
            include_bypassed: true,
            only_manually_pinned: false,
        }
    }

    pub fn from_preset(preset: FilterPreset) -> Self {
        let mut query = Self::all();
        match preset {
            FilterPreset::ActiveOnly => {
                query.active_mode = ActiveFilterMode::ActiveDataOnly;
                query.include_bypassed = false;
            }
            FilterPreset::ChannelStripCore => {
                query.source_filters.insert(ParamSourceFilter::ChannelStrip);
            }
            FilterPreset::PluginParamsOnly => {
                query.source_filters.insert(ParamSourceFilter::InsertPlugin);
                query
                    .source_filters
                    .insert(ParamSourceFilter::InstrumentPlugin);
            }
            FilterPreset::SendLevelsOnly => {
                query.source_filters.insert(ParamSourceFilter::SendSlot);
            }
            FilterPreset::InstrumentAndMidiCc => {
                query.channel_kinds.insert(ChannelKind::Instrument);
                query.channel_kinds.insert(ChannelKind::Midi);
                query
                    .source_filters
                    .insert(ParamSourceFilter::InstrumentPlugin);
                query.source_filters.insert(ParamSourceFilter::MidiCc);
            }
        }
        query
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneViewConfig {
    pub min_expanded_height_px: u32,
    pub max_expanded_height_px: u32,
    pub collapsed_height_px: u32,
    pub pin_policy: LastTouchedPinPolicy,
    pub auto_reveal_on_touch: bool,
    pub max_pinned_lanes_per_track: usize,
    pub sync_scope: MultiTrackSyncScope,
    pub sync_mode: MultiTrackSyncMode,
    pub max_total_visible_lanes: usize,
    pub overflow_guard: OverflowGuardPolicy,
}

impl AutomationLaneViewConfig {
    pub fn standard() -> Self {
        Self {
            min_expanded_height_px: MIN_EXPANDED_HEIGHT_PX,
            max_expanded_height_px: MAX_EXPANDED_HEIGHT_PX,
            collapsed_height_px: DEFAULT_COLLAPSED_HEIGHT_PX,
            pin_policy: LastTouchedPinPolicy::PinWithinTrack,
            auto_reveal_on_touch: true,
            max_pinned_lanes_per_track: DEFAULT_MAX_PINNED_LANES,
            sync_scope: MultiTrackSyncScope::SelectedTracks,
            sync_mode: MultiTrackSyncMode::MirrorExpandCollapse,
            max_total_visible_lanes: DEFAULT_MAX_VISIBLE_LANES,
            overflow_guard: OverflowGuardPolicy::ClampToBudget,
        }
    }

    pub fn validate(&self) -> Result<(), AutomationLaneViewError> {
        if self.min_expanded_height_px > self.max_expanded_height_px {
            return Err(AutomationLaneViewError::InvalidHeightBounds {
                min_px: self.min_expanded_height_px,
                max_px: self.max_expanded_height_px,
            });
        }
        if self.collapsed_height_px < MIN_COLLAPSED_HEIGHT_PX
            || self.collapsed_height_px > MAX_COLLAPSED_HEIGHT_PX
        {
            return Err(AutomationLaneViewError::HeightOutOfRange {
                requested_px: self.collapsed_height_px,
                min_px: MIN_COLLAPSED_HEIGHT_PX,
                max_px: MAX_COLLAPSED_HEIGHT_PX,
            });
        }
        if self.max_total_visible_lanes == 0 {
            return Err(AutomationLaneViewError::ZeroBudgetLimit);
        }
        if self.max_pinned_lanes_per_track == 0 {
            return Err(AutomationLaneViewError::InvalidPinLimit);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinReason {
    None,
    ManualPin,
    AutoLastTouched,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedLaneRow {
    pub track_id: String,
    pub lane_id: String,
    pub param_name: String,
    pub y_offset_px: u32,
    pub rendered_height_px: u32,
    pub remembered_expanded_height_px: u32,
    pub is_collapsed: bool,
    pub pin_reason: PinReason,
    pub has_automation_data: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedTrackSection {
    pub track_id: String,
    pub track_name: String,
    pub channel_kind: ChannelKind,
    pub track_lanes_expanded: bool,
    pub is_focused_by_touch: bool,
    pub visible_lanes: Vec<RenderedLaneRow>,
    pub hidden_lane_count: usize,
    pub section_height_px: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSummaryMetrics {
    pub total_tracks: usize,
    pub matched_tracks: usize,
    pub total_lanes: usize,
    pub visible_lanes: usize,
    pub hidden_lanes: usize,
    pub active_data_lanes: usize,
    pub pinned_lanes: usize,
    pub collapsed_lanes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutViewportSnapshot {
    pub sections: Vec<RenderedTrackSection>,
    pub total_height_px: u32,
    pub summary: FilterSummaryMetrics,
    pub global_last_touched: Option<LastTouchedRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncExpandReport {
    pub anchor_track_id: String,
    pub target_expanded: bool,
    pub expanded_tracks: Vec<String>,
    pub collapsed_tracks: Vec<String>,
    pub skipped_locked_tracks: Vec<String>,
    pub truncated_tracks: Vec<String>,
    pub synced_param_matches: usize,
    pub total_visible_lanes_after: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneViewEngine {
    config: AutomationLaneViewConfig,
    filter: LaneFilterQuery,
    tracks: BTreeMap<String, TrackAutomationState>,
    touch_counter: u64,
    global_last_touched: Option<LastTouchedRecord>,
    track_last_touched: BTreeMap<String, LastTouchedRecord>,
}

impl AutomationLaneViewEngine {
    pub fn new(config: AutomationLaneViewConfig) -> Result<Self, AutomationLaneViewError> {
        config.validate()?;
        Ok(Self {
            config,
            filter: LaneFilterQuery::all(),
            tracks: BTreeMap::new(),
            touch_counter: 0,
            global_last_touched: None,
            track_last_touched: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &AutomationLaneViewConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: AutomationLaneViewConfig,
    ) -> Result<(), AutomationLaneViewError> {
        config.validate()?;
        self.config = config;
        for track in self.tracks.values_mut() {
            track.memory.default_lane_height_px = track.memory.default_lane_height_px.clamp(
                self.config.min_expanded_height_px,
                self.config.max_expanded_height_px,
            );
            for lane in track.lanes.values_mut() {
                lane.memory.expanded_height_px = lane.memory.expanded_height_px.clamp(
                    self.config.min_expanded_height_px,
                    self.config.max_expanded_height_px,
                );
                lane.memory.collapsed_height_px = self.config.collapsed_height_px;
            }
        }
        Ok(())
    }

    pub fn filter(&self) -> &LaneFilterQuery {
        &self.filter
    }

    pub fn set_filter(&mut self, filter: LaneFilterQuery) {
        self.filter = filter;
    }

    pub fn apply_filter_preset(&mut self, preset: FilterPreset) {
        self.filter = LaneFilterQuery::from_preset(preset);
    }

    pub fn register_track(
        &mut self,
        track_id: impl Into<String>,
        track_name: impl Into<String>,
        display_order: u32,
        channel_kind: ChannelKind,
        group_id: Option<String>,
    ) -> Result<(), AutomationLaneViewError> {
        let track_id = track_id.into();
        if track_id.trim().is_empty() {
            return Err(AutomationLaneViewError::EmptyTrackId);
        }
        if let Some(ref gid) = group_id
            && gid.trim().is_empty()
        {
            return Err(AutomationLaneViewError::EmptyGroupId);
        }
        if self.tracks.contains_key(&track_id) {
            return Err(AutomationLaneViewError::DuplicateTrackId(track_id));
        }
        let state = TrackAutomationState {
            track_id: track_id.clone(),
            track_name: track_name.into(),
            display_order,
            channel_kind,
            group_id,
            is_selected: false,
            is_layout_locked: false,
            memory: TrackAutomationMemory::standard(),
            lanes: BTreeMap::new(),
        };
        self.tracks.insert(track_id, state);
        Ok(())
    }

    pub fn register_lane(
        &mut self,
        track_id: &str,
        lane_id: impl Into<String>,
        param_name: impl Into<String>,
        slot_order: u32,
        source: ParamSourceKind,
        data_state: LaneDataState,
    ) -> Result<(), AutomationLaneViewError> {
        let lane_id = lane_id.into();
        let param_name = param_name.into();
        if lane_id.trim().is_empty() {
            return Err(AutomationLaneViewError::EmptyLaneId);
        }
        if param_name.trim().is_empty() {
            return Err(AutomationLaneViewError::EmptyParamName);
        }
        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(AutomationLaneViewError::TrackNotFound(track_id.to_string()));
        };
        if track.lanes.contains_key(&lane_id) {
            return Err(AutomationLaneViewError::DuplicateLaneId {
                track_id: track_id.to_string(),
                lane_id,
            });
        }
        let mut memory = LaneViewMemory::standard();
        memory.expanded_height_px = track.memory.default_lane_height_px.clamp(
            self.config.min_expanded_height_px,
            self.config.max_expanded_height_px,
        );
        memory.collapsed_height_px = self.config.collapsed_height_px;
        let spec = AutomationLaneSpec {
            lane_id: lane_id.clone(),
            param_name,
            slot_order,
            source,
            data_state,
            memory,
            last_touch_seq: None,
        };
        track.lanes.insert(lane_id, spec);
        Ok(())
    }

    pub fn set_track_selected(
        &mut self,
        track_id: &str,
        selected: bool,
    ) -> Result<(), AutomationLaneViewError> {
        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(AutomationLaneViewError::TrackNotFound(track_id.to_string()));
        };
        track.is_selected = selected;
        Ok(())
    }

    pub fn set_track_layout_locked(
        &mut self,
        track_id: &str,
        locked: bool,
    ) -> Result<(), AutomationLaneViewError> {
        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(AutomationLaneViewError::TrackNotFound(track_id.to_string()));
        };
        track.is_layout_locked = locked;
        Ok(())
    }

    pub fn update_lane_data_state(
        &mut self,
        track_id: &str,
        lane_id: &str,
        data_state: LaneDataState,
    ) -> Result<(), AutomationLaneViewError> {
        let lane = self.lane_mut(track_id, lane_id)?;
        lane.data_state = data_state;
        Ok(())
    }

    pub fn set_lane_manual_pin(
        &mut self,
        track_id: &str,
        lane_id: &str,
        pinned: bool,
    ) -> Result<(), AutomationLaneViewError> {
        let lane = self.lane_mut(track_id, lane_id)?;
        lane.memory.manually_pinned = pinned;
        Ok(())
    }

    pub fn record_parameter_touch(
        &mut self,
        track_id: &str,
        lane_id: &str,
        timestamp_ms: u64,
        source: TouchSource,
    ) -> Result<LastTouchedRecord, AutomationLaneViewError> {
        if !self.tracks.contains_key(track_id) {
            return Err(AutomationLaneViewError::TrackNotFound(track_id.to_string()));
        }
        let has_lane = self
            .tracks
            .get(track_id)
            .is_some_and(|t| t.lanes.contains_key(lane_id));
        if !has_lane {
            return Err(AutomationLaneViewError::LaneNotFound {
                track_id: track_id.to_string(),
                lane_id: lane_id.to_string(),
            });
        }

        self.touch_counter = self.touch_counter.saturating_add(1);
        let seq = self.touch_counter;
        let record = LastTouchedRecord {
            track_id: track_id.to_string(),
            lane_id: lane_id.to_string(),
            touch_seq: seq,
            timestamp_ms,
            source,
        };

        if let Some(track) = self.tracks.get_mut(track_id) {
            for existing in track.lanes.values_mut() {
                existing.memory.auto_pinned_temporary = false;
            }
            if let Some(lane) = track.lanes.get_mut(lane_id) {
                lane.last_touch_seq = Some(seq);
                if self.config.pin_policy == LastTouchedPinPolicy::PinTemporaryUntilCollapse {
                    lane.memory.auto_pinned_temporary = true;
                }
                if self.config.auto_reveal_on_touch {
                    lane.memory.is_collapsed = false;
                }
            }
            if self.config.auto_reveal_on_touch && !track.is_layout_locked {
                track.memory.track_lanes_expanded = true;
            }
        }

        self.track_last_touched
            .insert(track_id.to_string(), record.clone());
        self.global_last_touched = Some(record.clone());
        Ok(record)
    }

    pub fn resize_lane(
        &mut self,
        track_id: &str,
        lane_id: &str,
        height_px: u32,
    ) -> Result<u32, AutomationLaneViewError> {
        let min_px = self.config.min_expanded_height_px;
        let max_px = self.config.max_expanded_height_px;
        if height_px < min_px || height_px > max_px {
            return Err(AutomationLaneViewError::HeightOutOfRange {
                requested_px: height_px,
                min_px,
                max_px,
            });
        }
        let lane = self.lane_mut(track_id, lane_id)?;
        lane.memory.expanded_height_px = height_px;
        lane.memory.height_tier = LaneHeightTier::Custom(height_px);
        lane.memory.is_collapsed = false;
        Ok(height_px)
    }

    pub fn apply_lane_height_tier(
        &mut self,
        track_id: &str,
        lane_id: &str,
        tier: LaneHeightTier,
    ) -> Result<u32, AutomationLaneViewError> {
        let resolved = tier.resolve_px().clamp(
            self.config.min_expanded_height_px,
            self.config.max_expanded_height_px,
        );
        let lane = self.lane_mut(track_id, lane_id)?;
        lane.memory.expanded_height_px = resolved;
        lane.memory.height_tier = tier;
        Ok(resolved)
    }

    pub fn set_lane_collapsed(
        &mut self,
        track_id: &str,
        lane_id: &str,
        collapsed: bool,
    ) -> Result<u32, AutomationLaneViewError> {
        let lane = self.lane_mut(track_id, lane_id)?;
        lane.memory.is_collapsed = collapsed;
        if collapsed {
            lane.memory.auto_pinned_temporary = false;
        }
        Ok(lane.memory.effective_height_px())
    }

    pub fn toggle_lane_collapsed(
        &mut self,
        track_id: &str,
        lane_id: &str,
    ) -> Result<bool, AutomationLaneViewError> {
        let lane = self.lane_mut(track_id, lane_id)?;
        let next = !lane.memory.is_collapsed;
        lane.memory.is_collapsed = next;
        if next {
            lane.memory.auto_pinned_temporary = false;
        }
        Ok(next)
    }

    pub fn set_track_lanes_expanded(
        &mut self,
        anchor_track_id: &str,
        expanded: bool,
        anchor_lane_id: Option<&str>,
    ) -> Result<SyncExpandReport, AutomationLaneViewError> {
        let Some(anchor_track) = self.tracks.get(anchor_track_id) else {
            return Err(AutomationLaneViewError::TrackNotFound(
                anchor_track_id.to_string(),
            ));
        };
        if anchor_track.is_layout_locked {
            return Err(AutomationLaneViewError::TrackLayoutLocked(
                anchor_track_id.to_string(),
            ));
        }
        let anchor_channel_kind = anchor_track.channel_kind;
        let anchor_group_id = anchor_track.group_id.clone();
        let anchor_param_sig = match anchor_lane_id {
            Some(lid) => match anchor_track.lanes.get(lid) {
                Some(lane) => Some((
                    lane.source.match_signature(),
                    lane.memory.expanded_height_px,
                    lane.memory.height_tier,
                )),
                None => {
                    return Err(AutomationLaneViewError::LaneNotFound {
                        track_id: anchor_track_id.to_string(),
                        lane_id: lid.to_string(),
                    });
                }
            },
            None => None,
        };

        let target_ids = self.resolve_sync_target_tracks(
            anchor_track_id,
            anchor_channel_kind,
            anchor_group_id.as_deref(),
        );

        let mut expanded_tracks = Vec::new();
        let mut collapsed_tracks = Vec::new();
        let mut skipped_locked_tracks = Vec::new();
        let mut truncated_tracks = Vec::new();
        let mut synced_param_matches = 0usize;

        if self.config.sync_mode == MultiTrackSyncMode::ExclusiveAccordion && expanded {
            let ordered_all = self.ordered_track_ids();
            for tid in ordered_all {
                if target_ids.contains(&tid) {
                    continue;
                }
                if let Some(track) = self.tracks.get_mut(&tid) {
                    if track.is_layout_locked {
                        skipped_locked_tracks.push(tid);
                    } else if track.memory.track_lanes_expanded {
                        Self::collapse_track_with_memory(track);
                        collapsed_tracks.push(tid);
                    }
                }
            }
        }

        if expanded {
            let mut planned_tracks = Vec::new();
            for tid in &target_ids {
                if let Some(track) = self.tracks.get(tid) {
                    if track.is_layout_locked {
                        skipped_locked_tracks.push(tid.clone());
                    } else {
                        planned_tracks.push(tid.clone());
                    }
                }
            }

            let mut base_visible_outside = 0usize;
            for (tid, track) in &self.tracks {
                if !planned_tracks.contains(tid) && track.memory.track_lanes_expanded {
                    base_visible_outside += self.count_matching_lanes_for_track(track);
                }
            }

            let mut running_visible = base_visible_outside;
            if self.config.overflow_guard == OverflowGuardPolicy::Reject {
                let mut total_requested = base_visible_outside;
                for tid in &planned_tracks {
                    if let Some(track) = self.tracks.get(tid) {
                        total_requested += self.count_matching_lanes_for_track(track);
                    }
                }
                if total_requested > self.config.max_total_visible_lanes {
                    return Err(AutomationLaneViewError::VisibleLaneBudgetExceeded {
                        requested_lanes: total_requested,
                        max_lanes: self.config.max_total_visible_lanes,
                    });
                }
            }

            for tid in planned_tracks {
                let needed = self
                    .tracks
                    .get(&tid)
                    .map_or(0, |t| self.count_matching_lanes_for_track(t));
                if tid != anchor_track_id
                    && running_visible + needed > self.config.max_total_visible_lanes
                {
                    if let Some(track) = self.tracks.get_mut(&tid) {
                        Self::collapse_track_with_memory(track);
                    }
                    truncated_tracks.push(tid);
                    continue;
                }
                if let Some(track) = self.tracks.get_mut(&tid) {
                    Self::expand_track_with_memory(track);
                    if let Some((ref sig, height_px, tier)) = anchor_param_sig {
                        match self.config.sync_mode {
                            MultiTrackSyncMode::MirrorWithMatchingParam => {
                                for lane in track.lanes.values_mut() {
                                    if lane.source.match_signature() == *sig {
                                        lane.memory.is_collapsed = false;
                                        synced_param_matches += 1;
                                    }
                                }
                            }
                            MultiTrackSyncMode::MirrorHeightAndCollapse => {
                                for lane in track.lanes.values_mut() {
                                    if lane.source.match_signature() == *sig {
                                        lane.memory.is_collapsed = false;
                                        lane.memory.expanded_height_px = height_px;
                                        lane.memory.height_tier = tier;
                                        synced_param_matches += 1;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    running_visible += needed;
                    expanded_tracks.push(tid);
                }
            }
        } else {
            for tid in target_ids {
                if let Some(track) = self.tracks.get_mut(&tid) {
                    if track.is_layout_locked {
                        skipped_locked_tracks.push(tid);
                        continue;
                    }
                    Self::collapse_track_with_memory(track);
                    collapsed_tracks.push(tid);
                }
            }
        }

        let snapshot = self.compute_layout_snapshot();
        Ok(SyncExpandReport {
            anchor_track_id: anchor_track_id.to_string(),
            target_expanded: expanded,
            expanded_tracks,
            collapsed_tracks,
            skipped_locked_tracks,
            truncated_tracks,
            synced_param_matches,
            total_visible_lanes_after: snapshot.summary.visible_lanes,
        })
    }

    pub fn compute_layout_snapshot(&self) -> LayoutViewportSnapshot {
        let mut ordered_tracks: Vec<&TrackAutomationState> = self.tracks.values().collect();
        ordered_tracks.sort_by(|a, b| {
            let a_focus = self.is_track_globally_focused(&a.track_id);
            let b_focus = self.is_track_globally_focused(&b.track_id);
            b_focus
                .cmp(&a_focus)
                .then_with(|| a.display_order.cmp(&b.display_order))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });

        let mut sections = Vec::new();
        let mut current_y_px = 0u32;
        let mut total_lanes = 0usize;
        let mut visible_lanes = 0usize;
        let mut active_data_lanes = 0usize;
        let mut pinned_lanes = 0usize;
        let mut collapsed_lanes = 0usize;
        let mut matched_tracks = 0usize;

        for track in &ordered_tracks {
            total_lanes += track.lanes.len();
            for lane in track.lanes.values() {
                if lane.data_state.has_automation_data() {
                    active_data_lanes += 1;
                }
            }
            if !self.track_matches_channel_filter(track) {
                continue;
            }
            matched_tracks += 1;

            let matching_lanes = self.ordered_matching_lanes_for_track(track);
            let hidden_count = track.lanes.len().saturating_sub(matching_lanes.len());
            let mut section_rows = Vec::new();
            let mut section_height = 0u32;

            if track.memory.track_lanes_expanded {
                for (lane, pin_reason) in matching_lanes {
                    let h = lane.memory.effective_height_px();
                    if pin_reason != PinReason::None {
                        pinned_lanes += 1;
                    }
                    if lane.memory.is_collapsed {
                        collapsed_lanes += 1;
                    }
                    section_rows.push(RenderedLaneRow {
                        track_id: track.track_id.clone(),
                        lane_id: lane.lane_id.clone(),
                        param_name: lane.param_name.clone(),
                        y_offset_px: current_y_px,
                        rendered_height_px: h,
                        remembered_expanded_height_px: lane.memory.expanded_height_px,
                        is_collapsed: lane.memory.is_collapsed,
                        pin_reason,
                        has_automation_data: lane.data_state.has_automation_data(),
                    });
                    current_y_px = current_y_px.saturating_add(h);
                    section_height = section_height.saturating_add(h);
                    visible_lanes += 1;
                }
            }

            sections.push(RenderedTrackSection {
                track_id: track.track_id.clone(),
                track_name: track.track_name.clone(),
                channel_kind: track.channel_kind,
                track_lanes_expanded: track.memory.track_lanes_expanded,
                is_focused_by_touch: self.is_track_globally_focused(&track.track_id),
                visible_lanes: section_rows,
                hidden_lane_count: hidden_count,
                section_height_px: section_height,
            });
        }

        let summary = FilterSummaryMetrics {
            total_tracks: self.tracks.len(),
            matched_tracks,
            total_lanes,
            visible_lanes,
            hidden_lanes: total_lanes.saturating_sub(visible_lanes),
            active_data_lanes,
            pinned_lanes,
            collapsed_lanes,
        };

        LayoutViewportSnapshot {
            sections,
            total_height_px: current_y_px,
            summary,
            global_last_touched: self.global_last_touched.clone(),
        }
    }

    pub fn track_state(&self, track_id: &str) -> Option<&TrackAutomationState> {
        self.tracks.get(track_id)
    }

    fn lane_mut(
        &mut self,
        track_id: &str,
        lane_id: &str,
    ) -> Result<&mut AutomationLaneSpec, AutomationLaneViewError> {
        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(AutomationLaneViewError::TrackNotFound(track_id.to_string()));
        };
        let Some(lane) = track.lanes.get_mut(lane_id) else {
            return Err(AutomationLaneViewError::LaneNotFound {
                track_id: track_id.to_string(),
                lane_id: lane_id.to_string(),
            });
        };
        Ok(lane)
    }

    fn ordered_track_ids(&self) -> Vec<String> {
        let mut list: Vec<(&String, u32)> = self
            .tracks
            .iter()
            .map(|(id, t)| (id, t.display_order))
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));
        list.into_iter().map(|(id, _)| id.clone()).collect()
    }

    fn resolve_sync_target_tracks(
        &self,
        anchor_track_id: &str,
        anchor_channel_kind: ChannelKind,
        anchor_group_id: Option<&str>,
    ) -> Vec<String> {
        if self.config.sync_mode == MultiTrackSyncMode::Independent {
            return vec![anchor_track_id.to_string()];
        }
        let ordered = self.ordered_track_ids();
        match &self.config.sync_scope {
            MultiTrackSyncScope::SingleTrackOnly => vec![anchor_track_id.to_string()],
            MultiTrackSyncScope::SelectedTracks => {
                let mut out = Vec::new();
                for tid in ordered {
                    if tid == anchor_track_id
                        || self.tracks.get(&tid).is_some_and(|t| t.is_selected)
                    {
                        out.push(tid);
                    }
                }
                out
            }
            MultiTrackSyncScope::SameChannelKind => ordered
                .into_iter()
                .filter(|tid| {
                    tid == anchor_track_id
                        || self
                            .tracks
                            .get(tid)
                            .is_some_and(|t| t.channel_kind == anchor_channel_kind)
                })
                .collect(),
            MultiTrackSyncScope::TrackGroup(explicit_group) => ordered
                .into_iter()
                .filter(|tid| {
                    tid == anchor_track_id
                        || self
                            .tracks
                            .get(tid)
                            .and_then(|t| t.group_id.as_deref())
                            .is_some_and(|g| {
                                g == explicit_group.as_str()
                                    || anchor_group_id.is_some_and(|ag| g == ag)
                            })
                })
                .collect(),
            MultiTrackSyncScope::AllTracks => ordered,
        }
    }

    fn collapse_track_with_memory(track: &mut TrackAutomationState) {
        if track.memory.track_lanes_expanded {
            track.memory.last_open_lane_ids.clear();
            for (lid, lane) in &mut track.lanes {
                if !lane.memory.is_collapsed {
                    track.memory.last_open_lane_ids.insert(lid.clone());
                }
                lane.memory.auto_pinned_temporary = false;
            }
            track.memory.track_lanes_expanded = false;
        }
    }

    fn expand_track_with_memory(track: &mut TrackAutomationState) {
        track.memory.track_lanes_expanded = true;
        if !track.memory.last_open_lane_ids.is_empty() {
            for (lid, lane) in &mut track.lanes {
                if track.memory.last_open_lane_ids.contains(lid) {
                    lane.memory.is_collapsed = false;
                } else {
                    lane.memory.is_collapsed = true;
                }
            }
        }
    }

    fn is_track_globally_focused(&self, track_id: &str) -> bool {
        if self.config.pin_policy != LastTouchedPinPolicy::PinGloballyAndFocusTrack {
            return false;
        }
        self.global_last_touched
            .as_ref()
            .is_some_and(|rec| rec.track_id == track_id)
    }

    fn track_matches_channel_filter(&self, track: &TrackAutomationState) -> bool {
        if self.filter.channel_kinds.is_empty() {
            return true;
        }
        self.filter.channel_kinds.contains(&track.channel_kind)
    }

    fn is_lane_auto_pinned(&self, track_id: &str, lane: &AutomationLaneSpec) -> bool {
        match self.config.pin_policy {
            LastTouchedPinPolicy::Disabled => false,
            LastTouchedPinPolicy::PinWithinTrack => self
                .track_last_touched
                .get(track_id)
                .is_some_and(|rec| rec.lane_id == lane.lane_id),
            LastTouchedPinPolicy::PinGloballyAndFocusTrack => self
                .global_last_touched
                .as_ref()
                .is_some_and(|rec| rec.track_id == track_id && rec.lane_id == lane.lane_id),
            LastTouchedPinPolicy::PinTemporaryUntilCollapse => lane.memory.auto_pinned_temporary,
        }
    }

    fn lane_matches_filter(&self, track_id: &str, lane: &AutomationLaneSpec) -> bool {
        if self.filter.only_manually_pinned && !lane.memory.manually_pinned {
            return false;
        }

        let is_auto_pinned = self.is_lane_auto_pinned(track_id, lane);
        let auto_reveal_bypass = self.config.auto_reveal_on_touch && is_auto_pinned;

        if !self.filter.include_bypassed && lane.data_state.is_bypassed && !auto_reveal_bypass {
            return false;
        }

        let passes_active = match self.filter.active_mode {
            ActiveFilterMode::AllLanes => true,
            ActiveFilterMode::ActiveDataOnly => {
                lane.data_state.has_automation_data() || auto_reveal_bypass
            }
            ActiveFilterMode::ActiveAndArmed => {
                lane.data_state.has_automation_data()
                    || lane.data_state.is_write_armed
                    || auto_reveal_bypass
            }
            ActiveFilterMode::ActiveAndTouched => {
                lane.data_state.has_automation_data()
                    || lane.last_touch_seq.is_some()
                    || auto_reveal_bypass
            }
        };
        if !passes_active {
            return false;
        }

        if !self.filter.source_filters.is_empty()
            && !self
                .filter
                .source_filters
                .contains(&lane.source.filter_tag())
        {
            return false;
        }

        if !self.filter.plugin_ids.is_empty() {
            match lane.source.plugin_id() {
                Some(pid) if self.filter.plugin_ids.contains(pid) => {}
                _ => return false,
            }
        }

        if !self.filter.plugin_categories.is_empty() {
            match lane.source.plugin_category() {
                Some(cat) if self.filter.plugin_categories.contains(&cat) => {}
                _ => return false,
            }
        }

        if let Some(ref query) = self.filter.name_query {
            let trimmed = query.trim();
            if !trimmed.is_empty() {
                let needle = trimmed.to_lowercase();
                let name_hit = lane.param_name.to_lowercase().contains(&needle);
                let plugin_hit = lane
                    .source
                    .plugin_name()
                    .is_some_and(|p| p.to_lowercase().contains(&needle));
                if !name_hit && !plugin_hit {
                    return false;
                }
            }
        }

        true
    }

    fn count_matching_lanes_for_track(&self, track: &TrackAutomationState) -> usize {
        if !self.track_matches_channel_filter(track) {
            return 0;
        }
        track
            .lanes
            .values()
            .filter(|lane| self.lane_matches_filter(&track.track_id, lane))
            .count()
    }

    fn ordered_matching_lanes_for_track<'a>(
        &self,
        track: &'a TrackAutomationState,
    ) -> Vec<(&'a AutomationLaneSpec, PinReason)> {
        let mut auto_pinned = Vec::new();
        let mut manual_pinned = Vec::new();
        let mut regular = Vec::new();

        for lane in track.lanes.values() {
            if !self.lane_matches_filter(&track.track_id, lane) {
                continue;
            }
            if self.is_lane_auto_pinned(&track.track_id, lane) {
                auto_pinned.push(lane);
            } else if lane.memory.manually_pinned {
                manual_pinned.push(lane);
            } else {
                regular.push(lane);
            }
        }

        auto_pinned.sort_by(|a, b| {
            b.last_touch_seq
                .cmp(&a.last_touch_seq)
                .then_with(|| a.slot_order.cmp(&b.slot_order))
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });
        manual_pinned.sort_by(|a, b| {
            a.slot_order
                .cmp(&b.slot_order)
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });
        regular.sort_by(|a, b| {
            a.slot_order
                .cmp(&b.slot_order)
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });

        let mut ordered = Vec::new();
        let mut pinned_used = 0usize;
        let max_pins = self.config.max_pinned_lanes_per_track;

        for lane in auto_pinned {
            if pinned_used < max_pins {
                ordered.push((lane, PinReason::AutoLastTouched));
                pinned_used += 1;
            } else {
                regular.push(lane);
            }
        }
        for lane in manual_pinned {
            if pinned_used < max_pins {
                ordered.push((lane, PinReason::ManualPin));
                pinned_used += 1;
            } else {
                regular.push(lane);
            }
        }

        regular.sort_by(|a, b| {
            a.slot_order
                .cmp(&b.slot_order)
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });
        for lane in regular {
            ordered.push((lane, PinReason::None));
        }

        ordered
    }
}

#[cfg(test)]
mod tests;
