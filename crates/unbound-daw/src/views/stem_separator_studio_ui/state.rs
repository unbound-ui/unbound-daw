use unbound_ui::math::Rect;

use crate::views::stem_separator_studio_ui::copy::{
    COPY_LANE_HARMONIC_MID, COPY_LANE_HARMONIC_SIDE, COPY_LANE_PERCUSSIVE_MID,
    COPY_LANE_PERCUSSIVE_SIDE, COPY_MASK_BINARY, COPY_MASK_SOFT_RATIO, COPY_MASK_WIENER,
    COPY_MODE_COMBINED, COPY_MODE_HPSS, COPY_MODE_MS,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_CONSOLE_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_BAND_ROWS: usize = 16;

pub const METER_FLOOR_DB: f32 = -60.0;
pub const METER_CEIL_DB: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ConsoleModeTab {
    HpssOnly,
    MidSideOnly,
    #[default]
    HpssAndMidSide,
}

impl ConsoleModeTab {
    pub const ALL: [Self; 3] = [Self::HpssOnly, Self::MidSideOnly, Self::HpssAndMidSide];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HpssOnly => COPY_MODE_HPSS,
            Self::MidSideOnly => COPY_MODE_MS,
            Self::HpssAndMidSide => COPY_MODE_COMBINED,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ConsoleMaskCurve {
    #[default]
    WienerPower,
    SoftRatio,
    BinaryClamp,
}

impl ConsoleMaskCurve {
    pub const ALL: [Self; 3] = [Self::WienerPower, Self::SoftRatio, Self::BinaryClamp];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WienerPower => COPY_MASK_WIENER,
            Self::SoftRatio => COPY_MASK_SOFT_RATIO,
            Self::BinaryClamp => COPY_MASK_BINARY,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleMeterRow {
    pub label: &'static str,
    pub rms_db: f32,
    pub peak_db: f32,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleBandRow {
    pub rule_id: u32,
    pub low_hz: f32,
    pub high_hz: f32,
    pub harmonic_bias: f32,
    pub mid_side_balance: f32,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StemSepConsoleViewModel {
    pub active_mode: ConsoleModeTab,
    pub active_mask: ConsoleMaskCurve,
    pub fft_size: u16,
    pub hop_size: u16,
    pub harmonic_median_frames: u8,
    pub percussive_median_bins: u8,
    pub mask_exponent: f32,
    pub residual_floor_db: f32,
    pub meters: [ConsoleMeterRow; 4],
    pub band_rows: Vec<ConsoleBandRow>,
}

impl Default for StemSepConsoleViewModel {
    fn default() -> Self {
        Self {
            active_mode: ConsoleModeTab::HpssAndMidSide,
            active_mask: ConsoleMaskCurve::WienerPower,
            fft_size: 2048,
            hop_size: 512,
            harmonic_median_frames: 11,
            percussive_median_bins: 11,
            mask_exponent: 2.0,
            residual_floor_db: -60.0,
            meters: [
                ConsoleMeterRow {
                    label: COPY_LANE_HARMONIC_MID,
                    rms_db: -18.0,
                    peak_db: -9.5,
                    muted: false,
                    solo: false,
                },
                ConsoleMeterRow {
                    label: COPY_LANE_HARMONIC_SIDE,
                    rms_db: -24.0,
                    peak_db: -14.0,
                    muted: false,
                    solo: false,
                },
                ConsoleMeterRow {
                    label: COPY_LANE_PERCUSSIVE_MID,
                    rms_db: -15.5,
                    peak_db: -6.0,
                    muted: false,
                    solo: false,
                },
                ConsoleMeterRow {
                    label: COPY_LANE_PERCUSSIVE_SIDE,
                    rms_db: -28.0,
                    peak_db: -17.5,
                    muted: false,
                    solo: false,
                },
            ],
            band_rows: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleRenderStats {
    pub primitive_count: usize,
    pub meter_count: usize,
    pub rendered_band_rows: usize,
    pub theme_id: DawThemeId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub params_rect: Rect,
    pub mask_bar_rect: Rect,
    pub meters_rect: Rect,
    pub bands_rect: Rect,
}

impl ConsoleLayout {
    #[must_use]
    pub fn compute(viewport_w: f32, viewport_h: f32) -> Self {
        let w = if viewport_w.is_finite() {
            viewport_w.max(320.0)
        } else {
            960.0
        };
        let h = if viewport_h.is_finite() {
            viewport_h.max(240.0)
        } else {
            640.0
        };

        let pad = 12.0;
        let gap = 8.0;
        let inner_w = (w - pad * 2.0).max(160.0);

        let header_h = 56.0;
        let params_h = 74.0;
        let mask_bar_h = 34.0;
        let meters_h = 152.0;

        let header_y = pad;
        let params_y = header_y + header_h + gap;
        let mask_y = params_y + params_h + gap;
        let meters_y = mask_y + mask_bar_h + gap;
        let bands_y = meters_y + meters_h + gap;
        let bands_h = (h - bands_y - pad).max(80.0);

        Self {
            root_rect: Rect::new(0.0, 0.0, w, h),
            header_rect: Rect::new(pad, header_y, inner_w, header_h),
            params_rect: Rect::new(pad, params_y, inner_w, params_h),
            mask_bar_rect: Rect::new(pad, mask_y, inner_w, mask_bar_h),
            meters_rect: Rect::new(pad, meters_y, inner_w, meters_h),
            bands_rect: Rect::new(pad, bands_y, inner_w, bands_h),
        }
    }
}

#[must_use]
pub fn normalize_db_to_ratio(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    let span = METER_CEIL_DB - METER_FLOOR_DB;
    ((db - METER_FLOOR_DB) / span).clamp(0.0, 1.0)
}

#[must_use]
pub fn clamp_unit_ratio(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}
