use std::collections::BTreeMap;

use unbound_daw_core::id::TrackId;

use crate::views::track_header_pro::copy::{
    COPY_TIER_COMPACT, COPY_TIER_EXPANDED, COPY_TIER_STANDARD,
};

pub const TRACK_HEIGHT_COMPACT_PX: f32 = 40.0;
pub const TRACK_HEIGHT_STANDARD_PX: f32 = 64.0;
pub const TRACK_HEIGHT_EXPANDED_PX: f32 = 96.0;

pub const DEFAULT_TRACK_HEADER_WIDTH_PX: f32 = 280.0;
pub const MIN_TRACK_HEADER_WIDTH_PX: f32 = 240.0;
pub const MAX_TRACK_HEADER_WIDTH_PX: f32 = 340.0;
pub const MINI_METER_WIDTH_PX: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TrackHeightTier {
    Compact,
    #[default]
    Standard,
    Expanded,
}

impl TrackHeightTier {
    pub const ALL: [Self; 3] = [Self::Compact, Self::Standard, Self::Expanded];

    pub const fn height_px(self) -> f32 {
        match self {
            Self::Compact => TRACK_HEIGHT_COMPACT_PX,
            Self::Standard => TRACK_HEIGHT_STANDARD_PX,
            Self::Expanded => TRACK_HEIGHT_EXPANDED_PX,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Compact => COPY_TIER_COMPACT,
            Self::Standard => COPY_TIER_STANDARD,
            Self::Expanded => COPY_TIER_EXPANDED,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Compact => Self::Standard,
            Self::Standard => Self::Expanded,
            Self::Expanded => Self::Compact,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            Self::Compact => Self::Expanded,
            Self::Standard => Self::Compact,
            Self::Expanded => Self::Standard,
        }
    }

    pub const fn disclosure(self) -> TrackDisclosureSpec {
        match self {
            Self::Compact => TrackDisclosureSpec {
                row_count: 1,
                show_core_msr_badges: true,
                show_extended_freeze_monitor_badges: false,
                show_gain_pan_readout: false,
                show_gain_stepper: false,
                show_record_freeze_status_strip: false,
                meter_height_px: TRACK_HEIGHT_COMPACT_PX - 8.0,
            },
            Self::Standard => TrackDisclosureSpec {
                row_count: 2,
                show_core_msr_badges: true,
                show_extended_freeze_monitor_badges: true,
                show_gain_pan_readout: true,
                show_gain_stepper: false,
                show_record_freeze_status_strip: false,
                meter_height_px: TRACK_HEIGHT_STANDARD_PX - 10.0,
            },
            Self::Expanded => TrackDisclosureSpec {
                row_count: 3,
                show_core_msr_badges: true,
                show_extended_freeze_monitor_badges: true,
                show_gain_pan_readout: true,
                show_gain_stepper: true,
                show_record_freeze_status_strip: true,
                meter_height_px: TRACK_HEIGHT_EXPANDED_PX - 12.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackDisclosureSpec {
    pub row_count: u8,
    pub show_core_msr_badges: bool,
    pub show_extended_freeze_monitor_badges: bool,
    pub show_gain_pan_readout: bool,
    pub show_gain_stepper: bool,
    pub show_record_freeze_status_strip: bool,
    pub meter_height_px: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackHeightZoomState {
    pub global_tier: TrackHeightTier,
    pub per_track_overrides: BTreeMap<TrackId, TrackHeightTier>,
}

impl TrackHeightZoomState {
    pub const fn new(global_tier: TrackHeightTier) -> Self {
        Self {
            global_tier,
            per_track_overrides: BTreeMap::new(),
        }
    }

    pub fn effective_tier(&self, track_id: TrackId) -> TrackHeightTier {
        self.per_track_overrides
            .get(&track_id)
            .copied()
            .unwrap_or(self.global_tier)
    }

    pub fn effective_height_px(&self, track_id: TrackId) -> f32 {
        self.effective_tier(track_id).height_px()
    }

    pub fn has_override(&self, track_id: TrackId) -> bool {
        self.per_track_overrides.contains_key(&track_id)
    }

    pub fn set_global_tier(&mut self, tier: TrackHeightTier, clear_overrides: bool) -> bool {
        let mut changed = self.global_tier != tier;
        self.global_tier = tier;
        if clear_overrides && !self.per_track_overrides.is_empty() {
            self.per_track_overrides.clear();
            changed = true;
        }
        changed
    }

    pub fn set_track_override(
        &mut self,
        track_id: TrackId,
        override_tier: Option<TrackHeightTier>,
    ) -> bool {
        match override_tier {
            Some(tier) if tier == self.global_tier => {
                self.per_track_overrides.remove(&track_id).is_some()
            }
            Some(tier) => self.per_track_overrides.insert(track_id, tier) != Some(tier),
            None => self.per_track_overrides.remove(&track_id).is_some(),
        }
    }

    pub fn cycle_track_override(&mut self, track_id: TrackId) -> TrackHeightTier {
        let next = self.effective_tier(track_id).next();
        self.set_track_override(track_id, Some(next));
        next
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackHeaderViewportMetrics {
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub scale_factor: f32,
    pub header_width_px: f32,
    pub content_width_px: f32,
    pub meter_width_px: f32,
    pub compact_toolbar: bool,
}

impl TrackHeaderViewportMetrics {
    pub fn from_viewport(
        viewport_width_px: f32,
        viewport_height_px: f32,
        scale_factor: f32,
    ) -> Self {
        let safe_w = if viewport_width_px.is_finite() && viewport_width_px > 0.0 {
            viewport_width_px
        } else {
            1280.0
        };
        let safe_h = if viewport_height_px.is_finite() && viewport_height_px > 0.0 {
            viewport_height_px
        } else {
            800.0
        };
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let header_width_px =
            (safe_w * 0.24).clamp(MIN_TRACK_HEADER_WIDTH_PX, MAX_TRACK_HEADER_WIDTH_PX);
        let meter_width_px = MINI_METER_WIDTH_PX;
        let content_width_px = (header_width_px - meter_width_px - 22.0).max(180.0);
        let compact_toolbar = safe_w <= 1080.0 || header_width_px <= 264.0;
        Self {
            viewport_width_px: safe_w,
            viewport_height_px: safe_h,
            scale_factor: safe_scale,
            header_width_px,
            content_width_px,
            meter_width_px,
            compact_toolbar,
        }
    }

    pub fn visible_compact_tracks_capacity(&self) -> usize {
        let usable_h = (self.viewport_height_px - 96.0).max(TRACK_HEIGHT_COMPACT_PX);
        (usable_h / (TRACK_HEIGHT_COMPACT_PX + 4.0))
            .floor()
            .max(1.0) as usize
    }
}
