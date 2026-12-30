use unbound_ui::math::{Rect, Vec2};

use crate::views::aoip_clock_jitter_hud_ui::copy::{
    COPY_MODE_HITLESS_MERGE, COPY_MODE_LOCK_PRIMARY, COPY_MODE_LOCK_SECONDARY,
    COPY_MODE_PREFER_PRIMARY, COPY_MODE_PREFER_SECONDARY, COPY_PTP_STATUS_ACQUIRING,
    COPY_PTP_STATUS_FAULT, COPY_PTP_STATUS_FREE_RUN, COPY_PTP_STATUS_HOLDOVER,
    COPY_PTP_STATUS_LOCKED,
};

pub const AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET: usize = 1000;
pub const MAX_VISIBLE_DRIFT_POINTS: usize = 96;
pub const MAX_VISIBLE_HISTOGRAM_BARS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PtpBadgeStatus {
    Locked,
    Acquiring,
    Holdover,
    FreeRun,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterHistogramBar {
    pub bucket_label_ms: &'static str,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AoipClockJitterHudState {
    pub ptp_domain: u8,
    pub ptp_status: PtpBadgeStatus,
    pub grandmaster_label: String,
    pub offset_ns: i64,
    pub drift_history_ppb: Vec<i32>,
    pub jitter_depth_packets: u16,
    pub jitter_target_packets: u16,
    pub jitter_max_packets: u16,
    pub packet_loss_permille: u16,
    pub duplicate_merged_count: u64,
    pub primary_link_up: bool,
    pub secondary_link_up: bool,
    pub failover_mode_label_zh: &'static str,
    pub latency_histogram: Vec<JitterHistogramBar>,
}

impl Default for AoipClockJitterHudState {
    fn default() -> Self {
        Self::sample_locked()
    }
}

impl AoipClockJitterHudState {
    #[must_use]
    pub fn sample_locked() -> Self {
        Self {
            ptp_domain: 0,
            ptp_status: PtpBadgeStatus::Locked,
            grandmaster_label: "00:1B:21:FF:FE:A4:12:08".to_string(),
            offset_ns: -18,
            drift_history_ppb: vec![
                -12, -8, -5, -3, 0, 2, 4, 1, -1, -4, -2, 0, 3, 5, 2, 0, -2, -1, 1, 2,
            ],
            jitter_depth_packets: 4,
            jitter_target_packets: 4,
            jitter_max_packets: 16,
            packet_loss_permille: 0,
            duplicate_merged_count: 1024,
            primary_link_up: true,
            secondary_link_up: true,
            failover_mode_label_zh: COPY_MODE_HITLESS_MERGE,
            latency_histogram: vec![
                JitterHistogramBar {
                    bucket_label_ms: "0.25",
                    count: 120,
                },
                JitterHistogramBar {
                    bucket_label_ms: "0.50",
                    count: 340,
                },
                JitterHistogramBar {
                    bucket_label_ms: "1.00",
                    count: 480,
                },
                JitterHistogramBar {
                    bucket_label_ms: "2.00",
                    count: 96,
                },
                JitterHistogramBar {
                    bucket_label_ms: "4.00",
                    count: 18,
                },
                JitterHistogramBar {
                    bucket_label_ms: "8.00",
                    count: 2,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockJitterHudDrawBudget {
    pub max_primitives: usize,
    pub estimated_primitives: usize,
}

impl ClockJitterHudDrawBudget {
    #[must_use]
    pub const fn within_budget(self) -> bool {
        self.estimated_primitives <= self.max_primitives
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedundancySwitchMode {
    HitlessMergeSt2022_7,
    PreferPrimary,
    PreferSecondary,
    LockPrimary,
    LockSecondary,
}

impl RedundancySwitchMode {
    pub const ALL: [Self; 5] = [
        Self::HitlessMergeSt2022_7,
        Self::PreferPrimary,
        Self::PreferSecondary,
        Self::LockPrimary,
        Self::LockSecondary,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HitlessMergeSt2022_7 => COPY_MODE_HITLESS_MERGE,
            Self::PreferPrimary => COPY_MODE_PREFER_PRIMARY,
            Self::PreferSecondary => COPY_MODE_PREFER_SECONDARY,
            Self::LockPrimary => COPY_MODE_LOCK_PRIMARY,
            Self::LockSecondary => COPY_MODE_LOCK_SECONDARY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedundancyControlAction {
    SwitchMode(RedundancySwitchMode),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AoipClockJitterHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub metrics_rect: Rect,
    pub drift_panel_rect: Rect,
    pub jitter_panel_rect: Rect,
    pub histogram_panel_rect: Rect,
    pub redundancy_panel_rect: Rect,
    pub mode_button_rects: [Rect; 5],
    pub footer_rect: Rect,
}

impl AoipClockJitterHudLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(520.0)
        } else {
            920.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(420.0)
        } else {
            580.0
        };
        let pad = 12.0;
        let gap = 10.0;
        let inner_w = (w - pad * 2.0).max(200.0);

        let header_h = 54.0;
        let metrics_h = 42.0;
        let footer_h = 30.0;

        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let metrics_rect = Rect::new(pad, pad + header_h + gap, inner_w, metrics_h);
        let footer_rect = Rect::new(pad, h - pad - footer_h, inner_w, footer_h);

        let body_top = metrics_rect.origin.y + metrics_rect.size.y + gap;
        let body_bottom = (footer_rect.origin.y - gap).max(body_top + 180.0);
        let body_h = body_bottom - body_top;

        let top_row_h = (body_h * 0.44).max(100.0);
        let bottom_row_h = (body_h - top_row_h - gap).max(100.0);

        let drift_panel_rect = Rect::new(pad, body_top, inner_w, top_row_h);

        let left_w = ((inner_w - gap) * 0.54).max(160.0);
        let right_w = (inner_w - gap - left_w).max(160.0);
        let bottom_y = body_top + top_row_h + gap;

        let jitter_h = (bottom_row_h * 0.36).max(56.0);
        let hist_h = (bottom_row_h - jitter_h - gap).max(60.0);

        let jitter_panel_rect = Rect::new(pad, bottom_y, left_w, jitter_h);
        let histogram_panel_rect = Rect::new(pad, bottom_y + jitter_h + gap, left_w, hist_h);
        let redundancy_panel_rect = Rect::new(pad + left_w + gap, bottom_y, right_w, bottom_row_h);

        let btn_x = redundancy_panel_rect.origin.x + 12.0;
        let btn_w = (redundancy_panel_rect.size.x - 24.0).max(80.0);
        let btn_top = redundancy_panel_rect.origin.y + 82.0;
        let btn_avail_h = (redundancy_panel_rect.size.y - 94.0).max(80.0);
        let btn_gap = 6.0;
        let btn_h = ((btn_avail_h - btn_gap * 4.0) / 5.0).clamp(18.0, 34.0);

        let mut mode_button_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 5];
        for (idx, slot) in mode_button_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                btn_x,
                btn_top + idx as f32 * (btn_h + btn_gap),
                btn_w,
                btn_h,
            );
        }

        Self {
            root_rect: Rect::new(0.0, 0.0, w, h),
            header_rect,
            metrics_rect,
            drift_panel_rect,
            jitter_panel_rect,
            histogram_panel_rect,
            redundancy_panel_rect,
            mode_button_rects,
            footer_rect,
        }
    }
}

#[must_use]
pub const fn format_ptp_status_zh(status: PtpBadgeStatus) -> &'static str {
    match status {
        PtpBadgeStatus::Locked => COPY_PTP_STATUS_LOCKED,
        PtpBadgeStatus::Acquiring => COPY_PTP_STATUS_ACQUIRING,
        PtpBadgeStatus::Holdover => COPY_PTP_STATUS_HOLDOVER,
        PtpBadgeStatus::FreeRun => COPY_PTP_STATUS_FREE_RUN,
        PtpBadgeStatus::Fault => COPY_PTP_STATUS_FAULT,
    }
}

#[must_use]
pub fn estimate_clock_jitter_hud_primitives(
    state: &AoipClockJitterHudState,
) -> ClockJitterHudDrawBudget {
    let base_chrome = 36usize;
    let drift_points = state.drift_history_ppb.len().min(MAX_VISIBLE_DRIFT_POINTS);
    let drift_segments = drift_points.saturating_sub(1);
    let drift_primitives = 8 + drift_points + drift_segments;
    let jitter_primitives = 10usize;
    let hist_bars = state.latency_histogram.len().min(MAX_VISIBLE_HISTOGRAM_BARS);
    let hist_primitives = 4 + hist_bars * 3;
    let redundancy_primitives = 22usize;
    let estimated = (base_chrome
        + drift_primitives
        + jitter_primitives
        + hist_primitives
        + redundancy_primitives)
        .min(AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);

    ClockJitterHudDrawBudget {
        max_primitives: AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET,
        estimated_primitives: estimated,
    }
}
