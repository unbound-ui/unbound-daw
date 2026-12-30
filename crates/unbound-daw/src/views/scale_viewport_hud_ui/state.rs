use unbound_daw_core::peak_pyramid::PEAK_LOD_LEVELS;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const SCALE_HUD_MAX_PRIMITIVES: usize = 2400;
pub const MAX_MONITORED_TRACKS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryPressureLevel {
    Normal,
    SoftExceeded,
    HardLimitReached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackStreamStatus {
    Idle,
    Ready,
    Prefetching,
    Underrun,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackStreamTileVm {
    pub track_index: u16,
    pub status: TrackStreamStatus,
    pub buffer_fill_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformTierStatus {
    pub tier_index: usize,
    pub ready_ratio: f32,
    pub active_in_viewport: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleHudState {
    pub theme_id: DawThemeId,
    pub cache_hit_rate: f32,
    pub stream_bandwidth_mb_s: f32,
    pub resident_memory_mib: f32,
    pub soft_watermark_mib: f32,
    pub hard_watermark_mib: f32,
    pub active_track_count: usize,
    pub total_underruns: u64,
    pub active_lod_tier: usize,
    pub lod_tiers: [WaveformTierStatus; PEAK_LOD_LEVELS],
    pub track_tiles: Vec<TrackStreamTileVm>,
}

impl Default for ScaleHudState {
    fn default() -> Self {
        let mut track_tiles = Vec::with_capacity(MAX_MONITORED_TRACKS);
        for idx in 0..MAX_MONITORED_TRACKS {
            let status = if idx < 112 {
                TrackStreamStatus::Ready
            } else if idx < 124 {
                TrackStreamStatus::Prefetching
            } else {
                TrackStreamStatus::Idle
            };
            track_tiles.push(TrackStreamTileVm {
                track_index: idx as u16,
                status,
                buffer_fill_ratio: if status == TrackStreamStatus::Ready {
                    0.88
                } else if status == TrackStreamStatus::Prefetching {
                    0.45
                } else {
                    0.0
                },
            });
        }
        let lod_tiers = core::array::from_fn(|tier_index| WaveformTierStatus {
            tier_index,
            ready_ratio: 1.0,
            active_in_viewport: tier_index == 2,
        });
        Self {
            theme_id: DawThemeId::Dark,
            cache_hit_rate: 0.986,
            stream_bandwidth_mb_s: 46.8,
            resident_memory_mib: 92.4,
            soft_watermark_mib: 192.0,
            hard_watermark_mib: 256.0,
            active_track_count: 124,
            total_underruns: 0,
            active_lod_tier: 2,
            lod_tiers,
            track_tiles,
        }
    }
}

impl ScaleHudState {
    #[must_use]
    pub fn memory_pressure(&self) -> MemoryPressureLevel {
        if self.resident_memory_mib >= self.hard_watermark_mib {
            MemoryPressureLevel::HardLimitReached
        } else if self.resident_memory_mib >= self.soft_watermark_mib {
            MemoryPressureLevel::SoftExceeded
        } else {
            MemoryPressureLevel::Normal
        }
    }

    #[must_use]
    pub fn memory_fill_ratio(&self) -> f32 {
        if !self.hard_watermark_mib.is_finite() || self.hard_watermark_mib <= 0.0 {
            return 0.0;
        }
        (self.resident_memory_mib / self.hard_watermark_mib).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn soft_marker_ratio(&self) -> f32 {
        if !self.hard_watermark_mib.is_finite() || self.hard_watermark_mib <= 0.0 {
            return 0.75;
        }
        (self.soft_watermark_mib / self.hard_watermark_mib).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleHudAction {
    SetTheme(DawThemeId),
    UpdateMetrics {
        cache_hit_rate: f32,
        stream_bandwidth_mb_s: f32,
        resident_memory_mib: f32,
        active_track_count: usize,
        total_underruns: u64,
    },
    SelectLodTier(usize),
    SetTrackStatus {
        track_index: usize,
        status: TrackStreamStatus,
        buffer_fill_ratio: f32,
    },
}

pub fn apply_scale_hud_action(state: &mut ScaleHudState, action: ScaleHudAction) {
    match action {
        ScaleHudAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
        ScaleHudAction::UpdateMetrics {
            cache_hit_rate,
            stream_bandwidth_mb_s,
            resident_memory_mib,
            active_track_count,
            total_underruns,
        } => {
            state.cache_hit_rate = if cache_hit_rate.is_finite() {
                cache_hit_rate.clamp(0.0, 1.0)
            } else {
                0.0
            };
            state.stream_bandwidth_mb_s = if stream_bandwidth_mb_s.is_finite() {
                stream_bandwidth_mb_s.max(0.0)
            } else {
                0.0
            };
            state.resident_memory_mib = if resident_memory_mib.is_finite() {
                resident_memory_mib.max(0.0)
            } else {
                0.0
            };
            state.active_track_count = active_track_count.min(MAX_MONITORED_TRACKS);
            state.total_underruns = total_underruns;
        }
        ScaleHudAction::SelectLodTier(tier) => {
            let clamped = tier.min(PEAK_LOD_LEVELS - 1);
            state.active_lod_tier = clamped;
            for item in &mut state.lod_tiers {
                item.active_in_viewport = item.tier_index == clamped;
            }
        }
        ScaleHudAction::SetTrackStatus {
            track_index,
            status,
            buffer_fill_ratio,
        } => {
            if let Some(tile) = state.track_tiles.get_mut(track_index) {
                tile.status = status;
                tile.buffer_fill_ratio = if buffer_fill_ratio.is_finite() {
                    buffer_fill_ratio.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleHudLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub kpi_rect: Rect,
    pub watermark_rect: Rect,
    pub lod_rect: Rect,
    pub matrix_rect: Rect,
}

impl ScaleHudLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let gap = 8.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(280.0);
        let mut cursor_y = rect.origin.y + pad;

        let header_h = 54.0;
        let header_rect = Rect::new(inner_x, cursor_y, inner_w, header_h);
        cursor_y += header_h + gap;

        let kpi_h = 68.0;
        let kpi_rect = Rect::new(inner_x, cursor_y, inner_w, kpi_h);
        cursor_y += kpi_h + gap;

        let watermark_h = 64.0;
        let watermark_rect = Rect::new(inner_x, cursor_y, inner_w, watermark_h);
        cursor_y += watermark_h + gap;

        let remaining_h = (rect.origin.y + rect.size.y - pad - cursor_y).max(160.0);
        let lod_h = (remaining_h * 0.38).clamp(84.0, 136.0);
        let lod_rect = Rect::new(inner_x, cursor_y, inner_w, lod_h);
        cursor_y += lod_h + gap;

        let matrix_h = (rect.origin.y + rect.size.y - pad - cursor_y).max(80.0);
        let matrix_rect = Rect::new(inner_x, cursor_y, inner_w, matrix_h);

        Self {
            root_rect: rect,
            header_rect,
            kpi_rect,
            watermark_rect,
            lod_rect,
            matrix_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScaleHudRenderStats {
    pub header_primitives: usize,
    pub kpi_primitives: usize,
    pub watermark_primitives: usize,
    pub lod_primitives: usize,
    pub matrix_primitives: usize,
    pub total_primitives: usize,
}
