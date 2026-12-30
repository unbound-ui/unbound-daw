use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_dashboard_ui::copy::{
    COPY_CODEC_CLIP, COPY_CODEC_SAFE, COPY_CODEC_TIGHT, COPY_ISSUE_CODEC_CLIP,
    COPY_ISSUE_DC_OFFSET, COPY_ISSUE_EDGE_CLICK, COPY_ISSUE_PHASE_INVERSION, COPY_ISSUE_TRUE_PEAK,
    COPY_PLATFORM_APPLE, COPY_PLATFORM_BROADCAST, COPY_PLATFORM_CLUB_CD, COPY_PLATFORM_SPOTIFY,
    COPY_PLATFORM_YOUTUBE, COPY_SEVERITY_CRITICAL, COPY_SEVERITY_INFO, COPY_SEVERITY_WARN,
    COPY_STATUS_FAIL, COPY_STATUS_PASS, COPY_STATUS_WARN,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const THIRD_OCTAVE_BAND_COUNT: usize = 30;
pub const PLATFORM_CARD_COUNT: usize = 5;
pub const MAX_VISIBLE_QC_ISSUE_ROWS: usize = 12;

pub const MASTERING_DASHBOARD_MAX_PRIMITIVES: usize = 1100;
pub const SPECTRUM_MATCH_MAX_PRIMITIVES: usize = 560;
pub const COMPLIANCE_MATRIX_MAX_PRIMITIVES: usize = 500;
pub const MASTERING_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const MASTERING_ALBUM_BUDGET_REF: usize = 1250;

pub const MIN_VIEWPORT_WIDTH_PX: f32 = 640.0;
pub const MIN_VIEWPORT_HEIGHT_PX: f32 = 440.0;
pub const COMPACT_LAYOUT_BREAKPOINT_PX: f32 = 960.0;

pub const THIRD_OCTAVE_CENTERS_HZ: [f32; THIRD_OCTAVE_BAND_COUNT] = [
    25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
    630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0,
    10000.0, 12500.0, 16000.0, 20000.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PlatformComplianceStatus {
    #[default]
    Pass,
    Warn,
    Fail,
}

impl PlatformComplianceStatus {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pass => COPY_STATUS_PASS,
            Self::Warn => COPY_STATUS_WARN,
            Self::Fail => COPY_STATUS_FAIL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CodecClipRiskBadge {
    #[default]
    Safe,
    HeadroomTight,
    CodecClipRisk,
}

impl CodecClipRiskBadge {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Safe => COPY_CODEC_SAFE,
            Self::HeadroomTight => COPY_CODEC_TIGHT,
            Self::CodecClipRisk => COPY_CODEC_CLIP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum QcIssueCategory {
    #[default]
    TruePeakViolation,
    DcOffset,
    PhaseInversion,
    EdgeClick,
    CodecClipWarning,
}

impl QcIssueCategory {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TruePeakViolation => COPY_ISSUE_TRUE_PEAK,
            Self::DcOffset => COPY_ISSUE_DC_OFFSET,
            Self::PhaseInversion => COPY_ISSUE_PHASE_INVERSION,
            Self::EdgeClick => COPY_ISSUE_EDGE_CLICK,
            Self::CodecClipWarning => COPY_ISSUE_CODEC_CLIP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum QcIssueSeverity {
    #[default]
    Info,
    Warn,
    Critical,
}

impl QcIssueSeverity {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => COPY_SEVERITY_INFO,
            Self::Warn => COPY_SEVERITY_WARN,
            Self::Critical => COPY_SEVERITY_CRITICAL,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformComplianceCardItem {
    pub display_name: String,
    pub target_loudness_lu: f32,
    pub true_peak_ceiling_dbtp: f32,
    pub applied_gain_db: f32,
    pub post_norm_true_peak_dbtp: f32,
    pub predicted_codec_tp_dbtp: f32,
    pub recommended_extra_headroom_db: f32,
    pub status: PlatformComplianceStatus,
    pub codec_risk: CodecClipRiskBadge,
}

impl PlatformComplianceCardItem {
    #[must_use]
    pub fn default_platforms() -> [Self; PLATFORM_CARD_COUNT] {
        [
            Self {
                display_name: String::from(COPY_PLATFORM_SPOTIFY),
                target_loudness_lu: -14.0,
                true_peak_ceiling_dbtp: -1.0,
                applied_gain_db: -1.8,
                post_norm_true_peak_dbtp: -1.2,
                predicted_codec_tp_dbtp: -0.9,
                recommended_extra_headroom_db: 0.1,
                status: PlatformComplianceStatus::Pass,
                codec_risk: CodecClipRiskBadge::HeadroomTight,
            },
            Self {
                display_name: String::from(COPY_PLATFORM_APPLE),
                target_loudness_lu: -16.0,
                true_peak_ceiling_dbtp: -1.0,
                applied_gain_db: -3.8,
                post_norm_true_peak_dbtp: -3.1,
                predicted_codec_tp_dbtp: -2.6,
                recommended_extra_headroom_db: 0.0,
                status: PlatformComplianceStatus::Pass,
                codec_risk: CodecClipRiskBadge::Safe,
            },
            Self {
                display_name: String::from(COPY_PLATFORM_YOUTUBE),
                target_loudness_lu: -14.0,
                true_peak_ceiling_dbtp: -1.0,
                applied_gain_db: -1.8,
                post_norm_true_peak_dbtp: -1.1,
                predicted_codec_tp_dbtp: -0.6,
                recommended_extra_headroom_db: 0.4,
                status: PlatformComplianceStatus::Warn,
                codec_risk: CodecClipRiskBadge::HeadroomTight,
            },
            Self {
                display_name: String::from(COPY_PLATFORM_BROADCAST),
                target_loudness_lu: -23.0,
                true_peak_ceiling_dbtp: -1.0,
                applied_gain_db: -10.8,
                post_norm_true_peak_dbtp: -9.9,
                predicted_codec_tp_dbtp: -9.5,
                recommended_extra_headroom_db: 0.0,
                status: PlatformComplianceStatus::Pass,
                codec_risk: CodecClipRiskBadge::Safe,
            },
            Self {
                display_name: String::from(COPY_PLATFORM_CLUB_CD),
                target_loudness_lu: -9.0,
                true_peak_ceiling_dbtp: -0.3,
                applied_gain_db: 0.0,
                post_norm_true_peak_dbtp: -0.1,
                predicted_codec_tp_dbtp: 0.4,
                recommended_extra_headroom_db: 0.7,
                status: PlatformComplianceStatus::Fail,
                codec_risk: CodecClipRiskBadge::CodecClipRisk,
            },
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QcIssueJumpItem {
    pub sample_frame: u64,
    pub timecode_label: String,
    pub track_title: String,
    pub category: QcIssueCategory,
    pub severity: QcIssueSeverity,
    pub detail_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringDashboardUiState {
    pub theme_id: DawThemeId,
    pub reference_track_name: Option<String>,
    pub current_band_db: [f32; 30],
    pub reference_band_db: [f32; 30],
    pub match_eq_curve_db: [f32; 30],
    pub match_amount: f32,
    pub match_eq_enabled: bool,
    pub width_current: f32,
    pub width_reference: f32,
    pub correlation_current: f32,
    pub correlation_reference: f32,
    pub plr_current_db: f32,
    pub plr_reference_db: f32,
    pub lra_current_lu: f32,
    pub lra_reference_lu: f32,
    pub active_platform_index: usize,
    pub codec_preview_enabled: bool,
    pub platform_cards: [PlatformComplianceCardItem; 5],
    pub album_pass_rate_percent: f32,
    pub qc_issues: Vec<QcIssueJumpItem>,
}

impl Default for MasteringDashboardUiState {
    fn default() -> Self {
        let current_band_db: [f32; 30] = [
            -26.0, -23.5, -20.0, -17.5, -15.0, -14.0, -13.5, -13.0, -13.8, -14.5, -15.2, -16.0,
            -16.5, -16.8, -17.2, -17.5, -18.0, -18.5, -19.2, -20.0, -20.8, -21.5, -22.2, -23.0,
            -24.2, -25.8, -27.5, -29.5, -32.0, -35.0,
        ];
        let reference_band_db: [f32; 30] = [
            -24.5, -22.0, -18.8, -16.5, -14.8, -14.2, -14.0, -13.8, -14.2, -14.8, -15.0, -15.4,
            -15.8, -16.0, -16.2, -16.4, -16.8, -17.2, -17.6, -18.2, -19.0, -19.8, -20.4, -21.2,
            -22.2, -23.5, -25.0, -27.2, -30.0, -33.0,
        ];
        let mut match_eq_curve_db = [0.0; 30];
        let mut idx = 0;
        while idx < THIRD_OCTAVE_BAND_COUNT {
            match_eq_curve_db[idx] =
                (reference_band_db[idx] - current_band_db[idx]).clamp(-6.0, 6.0);
            idx += 1;
        }
        Self {
            theme_id: DawThemeId::Dark,
            reference_track_name: Some(String::from("商业流行母带参考样本")),
            current_band_db,
            reference_band_db,
            match_eq_curve_db,
            match_amount: 0.65,
            match_eq_enabled: true,
            width_current: 0.42,
            width_reference: 0.48,
            correlation_current: 0.78,
            correlation_reference: 0.72,
            plr_current_db: 10.6,
            plr_reference_db: 9.8,
            lra_current_lu: 7.4,
            lra_reference_lu: 6.5,
            active_platform_index: 0,
            codec_preview_enabled: true,
            platform_cards: PlatformComplianceCardItem::default_platforms(),
            album_pass_rate_percent: 80.0,
            qc_issues: vec![
                QcIssueJumpItem {
                    sample_frame: 72_000,
                    timecode_label: String::from("00:01:38"),
                    track_title: String::from("第一曲 · 晨光序曲"),
                    category: QcIssueCategory::TruePeakViolation,
                    severity: QcIssueSeverity::Critical,
                    detail_summary: String::from("真峰值达 +0.2 dBTP，超出上限"),
                },
                QcIssueJumpItem {
                    sample_frame: 192_000,
                    timecode_label: String::from("00:04:00"),
                    track_title: String::from("第二曲 · 午夜航道"),
                    category: QcIssueCategory::CodecClipWarning,
                    severity: QcIssueSeverity::Warn,
                    detail_summary: String::from("有损编码预测峰值 +0.4 dBTP"),
                },
                QcIssueJumpItem {
                    sample_frame: 336_000,
                    timecode_label: String::from("00:07:00"),
                    track_title: String::from("第三曲 · 尾声回响"),
                    category: QcIssueCategory::PhaseInversion,
                    severity: QcIssueSeverity::Warn,
                    detail_summary: String::from("副歌段声道相关性降至 -0.34"),
                },
            ],
        }
    }
}

impl MasteringDashboardUiState {
    #[must_use]
    pub fn full_load_fixture(theme_id: DawThemeId) -> Self {
        let mut state = Self {
            theme_id,
            ..Self::default()
        };
        let categories = [
            QcIssueCategory::TruePeakViolation,
            QcIssueCategory::CodecClipWarning,
            QcIssueCategory::DcOffset,
            QcIssueCategory::PhaseInversion,
            QcIssueCategory::EdgeClick,
        ];
        let severities = [
            QcIssueSeverity::Critical,
            QcIssueSeverity::Warn,
            QcIssueSeverity::Warn,
            QcIssueSeverity::Critical,
            QcIssueSeverity::Info,
        ];
        state.qc_issues.clear();
        for i in 0..MAX_VISIBLE_QC_ISSUE_ROWS {
            let sec = (i as u64 + 1) * 14;
            let mins = sec / 60;
            let rem_sec = sec % 60;
            let frames = (i as u64 * 7) % 75;
            state.qc_issues.push(QcIssueJumpItem {
                sample_frame: sec * 48_000 + frames * 640,
                timecode_label: format!("{mins:02}:{rem_sec:02}:{frames:02}"),
                track_title: format!("曲目 {:02}", (i % 6) + 1),
                category: categories[i % categories.len()],
                severity: severities[i % severities.len()],
                detail_summary: format!("第 {} 处检出余量偏紧，建议微调限制器", i + 1),
            });
        }
        state
    }

    #[must_use]
    pub fn clamped_active_platform(&self) -> usize {
        self.active_platform_index
            .min(PLATFORM_CARD_COUNT.saturating_sub(1))
    }

    #[must_use]
    pub fn clamped_match_amount(&self) -> f32 {
        if self.match_amount.is_finite() {
            self.match_amount.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MasteringDashboardUiAction {
    LoadReferenceTrack,
    SetMatchAmount(f32),
    ToggleMatchEq,
    ApplyOneClickMatchEq,
    SelectPlatform(usize),
    ToggleCodecPreview,
    RunAlbumComplianceScan,
    JumpToViolationFrame(u64),
    ExportComplianceReport,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteringDashboardViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
}

impl Default for MasteringDashboardViewportMetrics {
    fn default() -> Self {
        Self {
            width_px: 1280.0,
            height_px: 760.0,
            scale_factor: 1.0,
        }
    }
}

impl MasteringDashboardViewportMetrics {
    #[must_use]
    pub fn logical_size(self) -> Vec2 {
        let scale = if self.scale_factor.is_finite() && self.scale_factor > 0.25 {
            self.scale_factor
        } else {
            1.0
        };
        let raw_w = if self.width_px.is_finite() {
            self.width_px / scale
        } else {
            1280.0
        };
        let raw_h = if self.height_px.is_finite() {
            self.height_px / scale
        } else {
            760.0
        };
        Vec2::new(
            raw_w.max(MIN_VIEWPORT_WIDTH_PX),
            raw_h.max(MIN_VIEWPORT_HEIGHT_PX),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MasteringDashboardRenderStats {
    pub primitive_count: usize,
    pub drawn_bands: usize,
    pub drawn_issue_rows: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringDashboardLayoutMetrics {
    pub root_rect: Rect,
    pub compact: bool,
    pub header_rect: Rect,
    pub load_ref_btn: Rect,
    pub toggle_match_btn: Rect,
    pub one_click_match_btn: Rect,
    pub toggle_codec_btn: Rect,
    pub run_scan_btn: Rect,
    pub export_report_btn: Rect,
    pub spectrum_panel_rect: Rect,
    pub spectrum_plot_rect: Rect,
    pub match_amount_slider_rect: Rect,
    pub metric_cards_rects: [Rect; 4],
    pub compliance_panel_rect: Rect,
    pub platform_card_rects: [Rect; PLATFORM_CARD_COUNT],
    pub platform_detail_rect: Rect,
    pub qc_list_rect: Rect,
    pub qc_row_rects: Vec<Rect>,
}

impl MasteringDashboardLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, issue_count: usize) -> Self {
        let w = rect.size.x.max(MIN_VIEWPORT_WIDTH_PX);
        let h = rect.size.y.max(MIN_VIEWPORT_HEIGHT_PX);
        let root_rect = Rect::new(rect.origin.x, rect.origin.y, w, h);
        let compact = w < COMPACT_LAYOUT_BREAKPOINT_PX;
        let pad = 10.0;
        let gap = 10.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (w - pad * 2.0).max(600.0);

        let header_h = if compact { 82.0 } else { 58.0 };
        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);

        let btn_h = 24.0;
        let (
            load_ref_btn,
            toggle_match_btn,
            one_click_match_btn,
            toggle_codec_btn,
            run_scan_btn,
            export_report_btn,
        ) = if compact {
            let row_y = header_rect.origin.y + 50.0;
            let btn_gap = 6.0;
            let bw = ((inner_w - 20.0 - btn_gap * 5.0) / 6.0).max(88.0);
            let bx = header_rect.origin.x + 10.0;
            (
                Rect::new(bx, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap), row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 2.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 3.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 4.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 5.0, row_y, bw, btn_h),
            )
        } else {
            let row_y = header_rect.origin.y + 17.0;
            let btn_gap = 6.0;
            let bw = 106.0;
            let total_btns_w = bw * 6.0 + btn_gap * 5.0;
            let bx = (header_rect.origin.x + header_rect.size.x - 12.0 - total_btns_w)
                .max(header_rect.origin.x + 320.0);
            (
                Rect::new(bx, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap), row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 2.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 3.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 4.0, row_y, bw, btn_h),
                Rect::new(bx + (bw + btn_gap) * 5.0, row_y, bw, btn_h),
            )
        };

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (root_rect.origin.y + root_rect.size.y - pad - body_y).max(320.0);

        let (spectrum_panel_rect, compliance_panel_rect) = if compact {
            let top_h = (body_h * 0.46).max(170.0);
            let bot_y = body_y + top_h + gap;
            let bot_h = (body_h - top_h - gap).max(160.0);
            (
                Rect::new(inner_x, body_y, inner_w, top_h),
                Rect::new(inner_x, bot_y, inner_w, bot_h),
            )
        } else {
            let left_w = (inner_w * 0.54).round();
            let right_x = inner_x + left_w + gap;
            let right_w = (inner_w - left_w - gap).max(360.0);
            (
                Rect::new(inner_x, body_y, left_w, body_h),
                Rect::new(right_x, body_y, right_w, body_h),
            )
        };

        let sp_pad = 12.0;
        let metric_strip_h = if compact { 44.0 } else { 58.0 };
        let slider_row_h = 24.0;
        let plot_top = spectrum_panel_rect.origin.y + 34.0;
        let plot_bottom_reserve = sp_pad + metric_strip_h + 8.0 + slider_row_h + 22.0;
        let plot_h = (spectrum_panel_rect.size.y - 34.0 - plot_bottom_reserve).max(76.0);
        let plot_x = spectrum_panel_rect.origin.x + 42.0;
        let plot_w = (spectrum_panel_rect.size.x - 56.0).max(200.0);
        let spectrum_plot_rect = Rect::new(plot_x, plot_top, plot_w, plot_h);

        let slider_y = spectrum_plot_rect.origin.y + spectrum_plot_rect.size.y + 20.0;
        let slider_x = spectrum_panel_rect.origin.x + 88.0;
        let slider_w = (spectrum_panel_rect.size.x - 156.0).max(140.0);
        let match_amount_slider_rect = Rect::new(slider_x, slider_y, slider_w, 16.0);

        let metric_y = slider_y + slider_row_h + 4.0;
        let metric_gap = 6.0;
        let metric_inner_w = (spectrum_panel_rect.size.x - sp_pad * 2.0).max(240.0);
        let metric_card_w = (metric_inner_w - metric_gap * 3.0) / 4.0;
        let metric_cards_rects = [
            Rect::new(
                spectrum_panel_rect.origin.x + sp_pad,
                metric_y,
                metric_card_w,
                metric_strip_h,
            ),
            Rect::new(
                spectrum_panel_rect.origin.x + sp_pad + (metric_card_w + metric_gap),
                metric_y,
                metric_card_w,
                metric_strip_h,
            ),
            Rect::new(
                spectrum_panel_rect.origin.x + sp_pad + (metric_card_w + metric_gap) * 2.0,
                metric_y,
                metric_card_w,
                metric_strip_h,
            ),
            Rect::new(
                spectrum_panel_rect.origin.x + sp_pad + (metric_card_w + metric_gap) * 3.0,
                metric_y,
                metric_card_w,
                metric_strip_h,
            ),
        ];

        let cp_pad = 12.0;
        let cp_inner_x = compliance_panel_rect.origin.x + cp_pad;
        let cp_inner_w = (compliance_panel_rect.size.x - cp_pad * 2.0).max(240.0);
        let cards_y = compliance_panel_rect.origin.y + 34.0;
        let cards_gap = 6.0;
        let card_w = (cp_inner_w - cards_gap * 4.0) / 5.0;
        let card_h = if compact { 58.0 } else { 78.0 };
        let platform_card_rects = [
            Rect::new(cp_inner_x, cards_y, card_w, card_h),
            Rect::new(cp_inner_x + (card_w + cards_gap), cards_y, card_w, card_h),
            Rect::new(
                cp_inner_x + (card_w + cards_gap) * 2.0,
                cards_y,
                card_w,
                card_h,
            ),
            Rect::new(
                cp_inner_x + (card_w + cards_gap) * 3.0,
                cards_y,
                card_w,
                card_h,
            ),
            Rect::new(
                cp_inner_x + (card_w + cards_gap) * 4.0,
                cards_y,
                card_w,
                card_h,
            ),
        ];

        let detail_y = cards_y + card_h + 8.0;
        let detail_h = if compact { 30.0 } else { 38.0 };
        let platform_detail_rect = Rect::new(cp_inner_x, detail_y, cp_inner_w, detail_h);

        let qc_y = detail_y + detail_h + 8.0;
        let qc_h = (compliance_panel_rect.origin.y + compliance_panel_rect.size.y - cp_pad - qc_y)
            .max(48.0);
        let qc_list_rect = Rect::new(cp_inner_x, qc_y, cp_inner_w, qc_h);

        let visible_rows = issue_count.min(MAX_VISIBLE_QC_ISSUE_ROWS);
        let list_inner_y = qc_list_rect.origin.y + 24.0;
        let list_avail_h = (qc_list_rect.size.y - 28.0).max(20.0);
        let row_gap = 3.0;
        let row_h = if visible_rows == 0 {
            24.0
        } else {
            ((list_avail_h - row_gap * (visible_rows.saturating_sub(1) as f32))
                / (visible_rows as f32))
                .clamp(16.0, 28.0)
        };
        let mut qc_row_rects = Vec::with_capacity(visible_rows);
        for idx in 0..visible_rows {
            let ry = list_inner_y + (idx as f32) * (row_h + row_gap);
            if ry + row_h <= qc_list_rect.origin.y + qc_list_rect.size.y - 2.0 {
                qc_row_rects.push(Rect::new(
                    qc_list_rect.origin.x + 6.0,
                    ry,
                    (qc_list_rect.size.x - 12.0).max(120.0),
                    row_h,
                ));
            }
        }

        Self {
            root_rect,
            compact,
            header_rect,
            load_ref_btn,
            toggle_match_btn,
            one_click_match_btn,
            toggle_codec_btn,
            run_scan_btn,
            export_report_btn,
            spectrum_panel_rect,
            spectrum_plot_rect,
            match_amount_slider_rect,
            metric_cards_rects,
            compliance_panel_rect,
            platform_card_rects,
            platform_detail_rect,
            qc_list_rect,
            qc_row_rects,
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_mastering_dashboard(
    state: &MasteringDashboardUiState,
    metrics: MasteringDashboardViewportMetrics,
    pos: Vec2,
) -> Option<MasteringDashboardUiAction> {
    let logical = metrics.logical_size();
    let root = Rect::new(0.0, 0.0, logical.x, logical.y);
    let layout = MasteringDashboardLayoutMetrics::compute(root, state.qc_issues.len());

    if rect_contains(layout.load_ref_btn, pos) {
        return Some(MasteringDashboardUiAction::LoadReferenceTrack);
    }
    if rect_contains(layout.toggle_match_btn, pos) {
        return Some(MasteringDashboardUiAction::ToggleMatchEq);
    }
    if rect_contains(layout.one_click_match_btn, pos) {
        return Some(MasteringDashboardUiAction::ApplyOneClickMatchEq);
    }
    if rect_contains(layout.toggle_codec_btn, pos) {
        return Some(MasteringDashboardUiAction::ToggleCodecPreview);
    }
    if rect_contains(layout.run_scan_btn, pos) {
        return Some(MasteringDashboardUiAction::RunAlbumComplianceScan);
    }
    if rect_contains(layout.export_report_btn, pos) {
        return Some(MasteringDashboardUiAction::ExportComplianceReport);
    }
    if rect_contains(layout.match_amount_slider_rect, pos) {
        let ratio = if layout.match_amount_slider_rect.size.x > 0.0 {
            ((pos.x - layout.match_amount_slider_rect.origin.x)
                / layout.match_amount_slider_rect.size.x)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        return Some(MasteringDashboardUiAction::SetMatchAmount(ratio));
    }
    for (idx, card_rect) in layout.platform_card_rects.iter().enumerate() {
        if rect_contains(*card_rect, pos) {
            return Some(MasteringDashboardUiAction::SelectPlatform(idx));
        }
    }
    for (idx, row_rect) in layout.qc_row_rects.iter().enumerate() {
        if rect_contains(*row_rect, pos)
            && let Some(issue) = state.qc_issues.get(idx)
        {
            return Some(MasteringDashboardUiAction::JumpToViolationFrame(
                issue.sample_frame,
            ));
        }
    }
    None
}

pub fn apply_mastering_dashboard_action(
    state: &mut MasteringDashboardUiState,
    action: &MasteringDashboardUiAction,
) {
    match action {
        MasteringDashboardUiAction::LoadReferenceTrack => {
            if state.reference_track_name.is_none() {
                state.reference_track_name = Some(String::from("参考母带曲目"));
            }
        }
        MasteringDashboardUiAction::SetMatchAmount(amount) => {
            let clamped = if amount.is_finite() {
                amount.clamp(0.0, 1.0)
            } else {
                0.0
            };
            state.match_amount = clamped;
        }
        MasteringDashboardUiAction::ToggleMatchEq => {
            state.match_eq_enabled = !state.match_eq_enabled;
        }
        MasteringDashboardUiAction::ApplyOneClickMatchEq => {
            let mut idx = 0;
            while idx < THIRD_OCTAVE_BAND_COUNT {
                let delta =
                    (state.reference_band_db[idx] - state.current_band_db[idx]).clamp(-6.0, 6.0);
                state.match_eq_curve_db[idx] = delta;
                idx += 1;
            }
            state.match_eq_enabled = true;
            if state.match_amount < 0.05 {
                state.match_amount = 0.75;
            }
        }
        MasteringDashboardUiAction::SelectPlatform(index) => {
            if *index < PLATFORM_CARD_COUNT {
                state.active_platform_index = *index;
            }
        }
        MasteringDashboardUiAction::ToggleCodecPreview => {
            state.codec_preview_enabled = !state.codec_preview_enabled;
        }
        MasteringDashboardUiAction::RunAlbumComplianceScan => {
            let passed = state
                .platform_cards
                .iter()
                .filter(|card| card.status == PlatformComplianceStatus::Pass)
                .count();
            state.album_pass_rate_percent = (passed as f32 / PLATFORM_CARD_COUNT as f32) * 100.0;
        }
        MasteringDashboardUiAction::JumpToViolationFrame(_)
        | MasteringDashboardUiAction::ExportComplianceReport => {}
    }
}
