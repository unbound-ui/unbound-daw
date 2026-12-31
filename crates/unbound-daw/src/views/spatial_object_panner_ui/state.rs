use std::collections::BTreeMap;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spatial_object_panner_ui::copy::{
    COPY_ERR_CHANNEL_BUDGET, COPY_ERR_INVALID_GAIN, COPY_ERR_NON_FINITE, COPY_ERR_OBJECT_MISSING,
};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
pub const MAX_SPEAKER_CHANNELS: usize = 16;
pub const MAX_PRIMARY_SPHERE_PRIMITIVES: usize = 1150;
pub const MAX_SIDEBAR_PANEL_PRIMITIVES: usize = 950;
pub const MAX_TOTAL_PANNER_PRIMITIVES: usize = 2100;
pub const RT_DEGRADE_THRESHOLD_RATIO: f64 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum UnifiedBedLayout {
    Stereo20,
    Surround51,
    Atmos712,
    #[default]
    Atmos714,
    Atmos914,
    Atmos916,
}

impl UnifiedBedLayout {
    pub const ALL: [Self; 6] = [
        Self::Stereo20,
        Self::Surround51,
        Self::Atmos712,
        Self::Atmos714,
        Self::Atmos914,
        Self::Atmos916,
    ];

    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    #[must_use]
    pub const fn max_dynamic_objects(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }

    #[must_use]
    pub const fn speaker_anchors(self) -> &'static [SpeakerAnchor] {
        match self {
            Self::Stereo20 => &SPEAKERS_20,
            Self::Surround51 => &SPEAKERS_51,
            Self::Atmos712 => &SPEAKERS_712,
            Self::Atmos714 => &SPEAKERS_714,
            Self::Atmos914 => &SPEAKERS_914,
            Self::Atmos916 => &SPEAKERS_916,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    #[default]
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const ALL: [Self; 4] = [Self::Off, Self::Near, Self::Mid, Self::Far];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjectPannerViewMode {
    #[default]
    TopDown,
    Front,
    Side,
}

impl ObjectPannerViewMode {
    pub const ALL: [Self; 3] = [Self::TopDown, Self::Front, Self::Side];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerAnchor {
    pub label: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub is_lfe: bool,
}

const SPEAKERS_20: [SpeakerAnchor; 2] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
];

const SPEAKERS_51: [SpeakerAnchor; 6] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "中置",
        x: 0.0,
        y: 1.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "低频",
        x: 0.0,
        y: 0.45,
        z: 0.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "左环",
        x: -0.94,
        y: -0.34,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右环",
        x: 0.94,
        y: -0.34,
        z: 0.0,
        is_lfe: false,
    },
];

const SPEAKERS_712: [SpeakerAnchor; 10] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "中置",
        x: 0.0,
        y: 1.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "低频",
        x: 0.0,
        y: 0.45,
        z: 0.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "左侧",
        x: -1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右侧",
        x: 1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后",
        x: -0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后",
        x: 0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左顶",
        x: -0.70,
        y: 0.0,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右顶",
        x: 0.70,
        y: 0.0,
        z: 0.72,
        is_lfe: false,
    },
];

const SPEAKERS_714: [SpeakerAnchor; 12] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "中置",
        x: 0.0,
        y: 1.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "低频",
        x: 0.0,
        y: 0.45,
        z: 0.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "左侧",
        x: -1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右侧",
        x: 1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后",
        x: -0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后",
        x: 0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左前顶",
        x: -0.50,
        y: 0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前顶",
        x: 0.50,
        y: 0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后顶",
        x: -0.50,
        y: -0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后顶",
        x: 0.50,
        y: -0.50,
        z: 0.72,
        is_lfe: false,
    },
];

const SPEAKERS_914: [SpeakerAnchor; 14] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "中置",
        x: 0.0,
        y: 1.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "低频",
        x: 0.0,
        y: 0.45,
        z: 0.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "左宽",
        x: -0.86,
        y: 0.50,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右宽",
        x: 0.86,
        y: 0.50,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左侧",
        x: -1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右侧",
        x: 1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后",
        x: -0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后",
        x: 0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左前顶",
        x: -0.50,
        y: 0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前顶",
        x: 0.50,
        y: 0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后顶",
        x: -0.50,
        y: -0.50,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后顶",
        x: 0.50,
        y: -0.50,
        z: 0.72,
        is_lfe: false,
    },
];

const SPEAKERS_916: [SpeakerAnchor; 16] = [
    SpeakerAnchor {
        label: "左前",
        x: -0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "中置",
        x: 0.0,
        y: 1.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前",
        x: 0.50,
        y: 0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "低频",
        x: 0.0,
        y: 0.45,
        z: 0.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "左宽",
        x: -0.86,
        y: 0.50,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右宽",
        x: 0.86,
        y: 0.50,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左侧",
        x: -1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右侧",
        x: 1.0,
        y: 0.0,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后",
        x: -0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后",
        x: 0.50,
        y: -0.86,
        z: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左前顶",
        x: -0.50,
        y: 0.58,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右前顶",
        x: 0.50,
        y: 0.58,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左中顶",
        x: -0.68,
        y: 0.0,
        z: 0.78,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右中顶",
        x: 0.68,
        y: 0.0,
        z: 0.78,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "左后顶",
        x: -0.50,
        y: -0.58,
        z: 0.72,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "右后顶",
        x: 0.50,
        y: -0.58,
        z: 0.72,
        is_lfe: false,
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialObjectEntry {
    pub object_id: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub spread: f64,
    pub gain_linear: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub muted: bool,
    pub color_slot: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialPannerTelemetry {
    pub speaker_rms: [f32; MAX_SPEAKER_CHANNELS],
    pub total_hoa_energy: f64,
    pub total_speaker_energy: f64,
    pub rt_block_micros: u32,
    pub budget_micros: u32,
    pub xrun_count: u64,
}

impl Default for SpatialPannerTelemetry {
    fn default() -> Self {
        Self {
            speaker_rms: [0.0; MAX_SPEAKER_CHANNELS],
            total_hoa_energy: 0.0,
            total_speaker_energy: 0.0,
            rt_block_micros: 0,
            budget_micros: 933,
            xrun_count: 0,
        }
    }
}

impl SpatialPannerTelemetry {
    #[must_use]
    pub fn budget_ratio(&self) -> f64 {
        if self.budget_micros == 0 {
            return 0.0;
        }
        (f64::from(self.rt_block_micros) / f64::from(self.budget_micros)).max(0.0)
    }

    #[must_use]
    pub fn is_over_budget(&self) -> bool {
        self.budget_micros > 0 && self.rt_block_micros > self.budget_micros
    }

    #[must_use]
    pub fn is_near_degrade(&self) -> bool {
        self.budget_ratio() >= RT_DEGRADE_THRESHOLD_RATIO
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpatialObjectPannerError {
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    NonFiniteCoordinate {
        field: &'static str,
    },
    ObjectMissing {
        object_id: u32,
    },
    InvalidParameter {
        field: &'static str,
    },
}

impl SpatialObjectPannerError {
    #[must_use]
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::ChannelBudgetExceeded { .. } => COPY_ERR_CHANNEL_BUDGET,
            Self::NonFiniteCoordinate { .. } => COPY_ERR_NON_FINITE,
            Self::ObjectMissing { .. } => COPY_ERR_OBJECT_MISSING,
            Self::InvalidParameter { .. } => COPY_ERR_INVALID_GAIN,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialObjectPannerState {
    pub layout: UnifiedBedLayout,
    pub view_mode: ObjectPannerViewMode,
    pub objects: BTreeMap<u32, SpatialObjectEntry>,
    pub selected_object_id: Option<u32>,
    pub dragging_object_id: Option<u32>,
    pub binaural_monitor_enabled: bool,
    pub crossfeed_auto_bypassed: bool,
    pub telemetry: SpatialPannerTelemetry,
}

impl Default for SpatialObjectPannerState {
    fn default() -> Self {
        Self::new(UnifiedBedLayout::Atmos714)
    }
}

impl SpatialObjectPannerState {
    #[must_use]
    pub fn new(layout: UnifiedBedLayout) -> Self {
        Self {
            layout,
            view_mode: ObjectPannerViewMode::TopDown,
            objects: BTreeMap::new(),
            selected_object_id: None,
            dragging_object_id: None,
            binaural_monitor_enabled: true,
            crossfeed_auto_bypassed: true,
            telemetry: SpatialPannerTelemetry::default(),
        }
    }

    pub fn set_binaural_monitor(&mut self, enabled: bool) {
        self.binaural_monitor_enabled = enabled;
        self.crossfeed_auto_bypassed = enabled;
    }

    pub fn insert_object(
        &mut self,
        entry: SpatialObjectEntry,
    ) -> Result<(), SpatialObjectPannerError> {
        if !entry.x.is_finite() {
            return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "x" });
        }
        if !entry.y.is_finite() {
            return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "y" });
        }
        if !entry.z.is_finite() {
            return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "z" });
        }
        if !entry.spread.is_finite() {
            return Err(SpatialObjectPannerError::InvalidParameter { field: "spread" });
        }
        if !entry.gain_linear.is_finite() {
            return Err(SpatialObjectPannerError::InvalidParameter { field: "gain" });
        }
        let next_count = if self.objects.contains_key(&entry.object_id) {
            self.objects.len()
        } else {
            self.objects.len().saturating_add(1)
        };
        let requested_total = self.layout.channel_count().saturating_add(next_count);
        if requested_total > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(SpatialObjectPannerError::ChannelBudgetExceeded {
                requested: requested_total,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        let sanitized = SpatialObjectEntry {
            object_id: entry.object_id,
            x: normalize_zero(entry.x.clamp(-1.0, 1.0)),
            y: normalize_zero(entry.y.clamp(-1.0, 1.0)),
            z: normalize_zero(entry.z.clamp(0.0, 1.0)),
            spread: normalize_zero(entry.spread.clamp(0.0, 1.0)),
            gain_linear: normalize_zero(entry.gain_linear.clamp(0.0, 2.0)),
            binaural_mode: entry.binaural_mode,
            muted: entry.muted,
            color_slot: entry.color_slot,
        };
        self.objects.insert(sanitized.object_id, sanitized);
        if self.selected_object_id.is_none() {
            self.selected_object_id = Some(sanitized.object_id);
        }
        Ok(())
    }

    pub fn set_layout(&mut self, layout: UnifiedBedLayout) -> Result<(), SpatialObjectPannerError> {
        let requested_total = layout.channel_count().saturating_add(self.objects.len());
        if requested_total > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(SpatialObjectPannerError::ChannelBudgetExceeded {
                requested: requested_total,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        self.layout = layout;
        Ok(())
    }

    #[must_use]
    pub fn selected_object(&self) -> Option<&SpatialObjectEntry> {
        let id = self.selected_object_id?;
        self.objects.get(&id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpatialObjectPannerEvent {
    SelectViewMode(ObjectPannerViewMode),
    SelectLayout(UnifiedBedLayout),
    SelectObject(u32),
    DragObjectPosition {
        object_id: u32,
        x: f64,
        y: f64,
        z: f64,
    },
    SelectBinauralMode {
        object_id: u32,
        mode: BinauralDistanceMode,
    },
    ToggleBinauralMonitor,
    ToggleMute(u32),
    SetSpread {
        object_id: u32,
        spread: f64,
    },
    SetGain {
        object_id: u32,
        gain_linear: f64,
    },
}

pub fn apply_panner_event(
    state: &mut SpatialObjectPannerState,
    event: SpatialObjectPannerEvent,
) -> Result<(), SpatialObjectPannerError> {
    match event {
        SpatialObjectPannerEvent::SelectViewMode(mode) => {
            state.view_mode = mode;
            Ok(())
        }
        SpatialObjectPannerEvent::SelectLayout(layout) => state.set_layout(layout),
        SpatialObjectPannerEvent::SelectObject(object_id) => {
            if state.objects.contains_key(&object_id) {
                state.selected_object_id = Some(object_id);
                Ok(())
            } else {
                Err(SpatialObjectPannerError::ObjectMissing { object_id })
            }
        }
        SpatialObjectPannerEvent::DragObjectPosition { object_id, x, y, z } => {
            if !x.is_finite() {
                return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "x" });
            }
            if !y.is_finite() {
                return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "y" });
            }
            if !z.is_finite() {
                return Err(SpatialObjectPannerError::NonFiniteCoordinate { field: "z" });
            }
            let Some(obj) = state.objects.get_mut(&object_id) else {
                return Err(SpatialObjectPannerError::ObjectMissing { object_id });
            };
            obj.x = normalize_zero(x.clamp(-1.0, 1.0));
            obj.y = normalize_zero(y.clamp(-1.0, 1.0));
            obj.z = normalize_zero(z.clamp(0.0, 1.0));
            Ok(())
        }
        SpatialObjectPannerEvent::SelectBinauralMode { object_id, mode } => {
            let Some(obj) = state.objects.get_mut(&object_id) else {
                return Err(SpatialObjectPannerError::ObjectMissing { object_id });
            };
            obj.binaural_mode = mode;
            Ok(())
        }
        SpatialObjectPannerEvent::ToggleBinauralMonitor => {
            let next = !state.binaural_monitor_enabled;
            state.set_binaural_monitor(next);
            Ok(())
        }
        SpatialObjectPannerEvent::ToggleMute(object_id) => {
            let Some(obj) = state.objects.get_mut(&object_id) else {
                return Err(SpatialObjectPannerError::ObjectMissing { object_id });
            };
            obj.muted = !obj.muted;
            Ok(())
        }
        SpatialObjectPannerEvent::SetSpread { object_id, spread } => {
            if !spread.is_finite() {
                return Err(SpatialObjectPannerError::InvalidParameter { field: "spread" });
            }
            let Some(obj) = state.objects.get_mut(&object_id) else {
                return Err(SpatialObjectPannerError::ObjectMissing { object_id });
            };
            obj.spread = normalize_zero(spread.clamp(0.0, 1.0));
            Ok(())
        }
        SpatialObjectPannerEvent::SetGain {
            object_id,
            gain_linear,
        } => {
            if !gain_linear.is_finite() {
                return Err(SpatialObjectPannerError::InvalidParameter { field: "gain" });
            }
            let Some(obj) = state.objects.get_mut(&object_id) else {
                return Err(SpatialObjectPannerError::ObjectMissing { object_id });
            };
            obj.gain_linear = normalize_zero(gain_linear.clamp(0.0, 2.0));
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialObjectPannerRenderStats {
    pub primary_sphere_primitives: usize,
    pub sidebar_panel_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct SpatialObjectPannerLayout {
    pub root_rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub sphere_panel_rect: Draw2dRect,
    pub sphere_plot_rect: Draw2dRect,
    pub sidebar_rect: Draw2dRect,
    pub monitor_card_rect: Draw2dRect,
    pub monitor_toggle_rect: Draw2dRect,
    pub inspector_card_rect: Draw2dRect,
    pub mute_btn_rect: Draw2dRect,
    pub telemetry_card_rect: Draw2dRect,
    pub meters_card_rect: Draw2dRect,
    pub view_btn_rects: [Draw2dRect; 3],
    pub layout_btn_rects: [Draw2dRect; 6],
    pub binaural_btn_rects: [Draw2dRect; 4],
}

impl SpatialObjectPannerLayout {
    #[must_use]
    pub fn compute(rect: Draw2dRect) -> Self {
        let width = rect.size.x.max(760.0);
        let height = rect.size.y.max(480.0);
        let x0 = rect.origin.x;
        let y0 = rect.origin.y;
        let pad = 12.0;
        let header_h = 56.0;
        let sidebar_w = (width * 0.34).clamp(260.0, 340.0);

        let header_rect = Rect::new(x0 + pad, y0 + pad, width - pad * 2.0, header_h);
        let body_y = header_rect.origin.y + header_rect.size.y + 10.0;
        let body_h = (height - (body_y - y0) - pad).max(300.0);

        let sphere_w = (width - pad * 3.0 - sidebar_w).max(320.0);
        let sphere_panel_rect = Rect::new(x0 + pad, body_y, sphere_w, body_h);
        let sphere_plot_rect = Rect::new(
            sphere_panel_rect.origin.x + 16.0,
            sphere_panel_rect.origin.y + 42.0,
            (sphere_panel_rect.size.x - 32.0).max(200.0),
            (sphere_panel_rect.size.y - 68.0).max(200.0),
        );

        let sidebar_x = sphere_panel_rect.origin.x + sphere_panel_rect.size.x + pad;
        let sidebar_rect = Rect::new(sidebar_x, body_y, sidebar_w, body_h);

        let card_pad = 10.0;
        let card_w = (sidebar_w - card_pad * 2.0).max(200.0);
        let monitor_card_rect = Rect::new(sidebar_x + card_pad, body_y + card_pad, card_w, 72.0);
        let monitor_toggle_rect = Rect::new(
            monitor_card_rect.origin.x + 10.0,
            monitor_card_rect.origin.y + 30.0,
            card_w - 20.0,
            26.0,
        );

        let inspector_y = monitor_card_rect.origin.y + monitor_card_rect.size.y + 8.0;
        let inspector_card_rect = Rect::new(sidebar_x + card_pad, inspector_y, card_w, 152.0);
        let mute_btn_rect = Rect::new(
            inspector_card_rect.origin.x + card_w - 72.0,
            inspector_card_rect.origin.y + 8.0,
            62.0,
            22.0,
        );

        let btn_gap = 4.0;
        let bin_w = (card_w - 20.0 - btn_gap * 3.0) / 4.0;
        let bin_y = inspector_card_rect.origin.y + 114.0;
        let binaural_btn_rects = [
            Rect::new(inspector_card_rect.origin.x + 10.0, bin_y, bin_w, 24.0),
            Rect::new(
                inspector_card_rect.origin.x + 10.0 + (bin_w + btn_gap),
                bin_y,
                bin_w,
                24.0,
            ),
            Rect::new(
                inspector_card_rect.origin.x + 10.0 + (bin_w + btn_gap) * 2.0,
                bin_y,
                bin_w,
                24.0,
            ),
            Rect::new(
                inspector_card_rect.origin.x + 10.0 + (bin_w + btn_gap) * 3.0,
                bin_y,
                bin_w,
                24.0,
            ),
        ];

        let telemetry_y = inspector_card_rect.origin.y + inspector_card_rect.size.y + 8.0;
        let telemetry_card_rect = Rect::new(sidebar_x + card_pad, telemetry_y, card_w, 86.0);

        let meters_y = telemetry_card_rect.origin.y + telemetry_card_rect.size.y + 8.0;
        let meters_h = (body_y + body_h - meters_y - card_pad).max(60.0);
        let meters_card_rect = Rect::new(sidebar_x + card_pad, meters_y, card_w, meters_h);

        let view_btn_w = 54.0;
        let view_start_x =
            header_rect.origin.x + header_rect.size.x - 10.0 - (view_btn_w * 3.0 + btn_gap * 2.0);
        let view_y = header_rect.origin.y + 16.0;
        let view_btn_rects = [
            Rect::new(view_start_x, view_y, view_btn_w, 24.0),
            Rect::new(
                view_start_x + view_btn_w + btn_gap,
                view_y,
                view_btn_w,
                24.0,
            ),
            Rect::new(
                view_start_x + (view_btn_w + btn_gap) * 2.0,
                view_y,
                view_btn_w,
                24.0,
            ),
        ];

        let layout_btn_w = 78.0;
        let layout_start_x = sphere_panel_rect.origin.x + 12.0;
        let layout_y = sphere_panel_rect.origin.y + 10.0;
        let layout_btn_rects = [
            Rect::new(layout_start_x, layout_y, layout_btn_w, 22.0),
            Rect::new(
                layout_start_x + (layout_btn_w + btn_gap),
                layout_y,
                layout_btn_w,
                22.0,
            ),
            Rect::new(
                layout_start_x + (layout_btn_w + btn_gap) * 2.0,
                layout_y,
                layout_btn_w,
                22.0,
            ),
            Rect::new(
                layout_start_x + (layout_btn_w + btn_gap) * 3.0,
                layout_y,
                layout_btn_w,
                22.0,
            ),
            Rect::new(
                layout_start_x + (layout_btn_w + btn_gap) * 4.0,
                layout_y,
                layout_btn_w,
                22.0,
            ),
            Rect::new(
                layout_start_x + (layout_btn_w + btn_gap) * 5.0,
                layout_y,
                layout_btn_w,
                22.0,
            ),
        ];

        Self {
            root_rect: Rect::new(x0, y0, width, height),
            header_rect,
            sphere_panel_rect,
            sphere_plot_rect,
            sidebar_rect,
            monitor_card_rect,
            monitor_toggle_rect,
            inspector_card_rect,
            mute_btn_rect,
            telemetry_card_rect,
            meters_card_rect,
            view_btn_rects,
            layout_btn_rects,
            binaural_btn_rects,
        }
    }
}

#[must_use]
pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[must_use]
pub fn cartesian_to_spherical_unit(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let sx = if x.is_finite() {
        x.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let sy = if y.is_finite() {
        y.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let sz = if z.is_finite() {
        z.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let radius = (sx * sx + sy * sy + sz * sz).sqrt();
    let horiz = (sx * sx + sy * sy).sqrt();
    let azimuth_deg = sx.atan2(sy).to_degrees();
    let elevation_deg = sz.atan2(horiz).to_degrees();
    (
        normalize_zero(azimuth_deg),
        normalize_zero(elevation_deg),
        normalize_zero(radius),
    )
}

#[must_use]
pub fn spherical_to_cartesian_unit(
    azimuth_deg: f64,
    elevation_deg: f64,
    radius: f64,
) -> (f64, f64, f64) {
    let az = if azimuth_deg.is_finite() {
        azimuth_deg.to_radians()
    } else {
        0.0
    };
    let el = if elevation_deg.is_finite() {
        elevation_deg.clamp(0.0, 90.0).to_radians()
    } else {
        0.0
    };
    let r = if radius.is_finite() {
        radius.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cos_el = el.cos();
    let x = normalize_zero((r * cos_el * az.sin()).clamp(-1.0, 1.0));
    let y = normalize_zero((r * cos_el * az.cos()).clamp(-1.0, 1.0));
    let z = normalize_zero((r * el.sin()).clamp(0.0, 1.0));
    (x, y, z)
}
