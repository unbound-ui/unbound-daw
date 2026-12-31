use unbound_ui::math::{Rect, Vec2};

use super::state::{
    DDP_EXPECTED_FILE_COUNT, DDP_PLATFORM_TARGET_COUNT, DDP_VERIFY_MAX_VISIBLE_FINDINGS,
    FindingFilterMode,
};

pub const MIN_PANEL_WIDTH: f32 = 360.0;
pub const MIN_PANEL_HEIGHT: f32 = 420.0;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 10.0;
const HEADER_HEIGHT: f32 = 54.0;
const KPI_HEIGHT: f32 = 60.0;
const FILE_SECTION_HEADER_H: f32 = 24.0;
const FILE_ROW_HEIGHT: f32 = 28.0;
const PLATFORM_SECTION_HEADER_H: f32 = 24.0;
const PLATFORM_ROW_HEIGHT: f32 = 46.0;
const FINDING_FILTER_HEIGHT: f32 = 32.0;
const FINDING_ROW_HEIGHT: f32 = 30.0;
const FOOTER_HEIGHT: f32 = 48.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DdpVerifyPanelLayout {
    pub bounds: Rect,
    pub header: Rect,
    pub kpi_cards: [Rect; 4],
    pub files_section: Rect,
    pub file_rows: [Rect; DDP_EXPECTED_FILE_COUNT],
    pub platforms_section: Rect,
    pub platform_cards: [Rect; DDP_PLATFORM_TARGET_COUNT],
    pub findings_section: Rect,
    pub filter_buttons: [(FindingFilterMode, Rect); 3],
    pub finding_rows: [Rect; DDP_VERIFY_MAX_VISIBLE_FINDINGS],
    pub footer: Rect,
    pub btn_verify_all: Rect,
    pub btn_toggle_md5: Rect,
    pub btn_approve: Rect,
    pub btn_seal: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdpVerifyHitTarget {
    FileRow(usize),
    PlatformCard(usize),
    FilterButton(FindingFilterMode),
    FindingRow(usize),
    VerifyAllButton,
    ToggleMd5Button,
    ApproveReleaseButton,
    SealPackageButton,
}

fn safe_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_ddp_verify_layout(width: f32, height: f32) -> DdpVerifyPanelLayout {
    let w = if width.is_finite() {
        width.max(MIN_PANEL_WIDTH)
    } else {
        MIN_PANEL_WIDTH
    };
    let h = if height.is_finite() {
        height.max(MIN_PANEL_HEIGHT)
    } else {
        MIN_PANEL_HEIGHT
    };
    let bounds = safe_rect(0.0, 0.0, w, h);
    let content_x = OUTER_PAD;
    let content_w = (w - OUTER_PAD * 2.0).max(0.0);
    let mut y = OUTER_PAD;

    let header = safe_rect(content_x, y, content_w, HEADER_HEIGHT);
    y += HEADER_HEIGHT + SECTION_GAP;

    let kpi_gap = 8.0;
    let kpi_w = ((content_w - kpi_gap * 3.0) / 4.0).max(0.0);
    let mut kpi_cards = [safe_rect(0.0, 0.0, 0.0, 0.0); 4];
    for (idx, card) in kpi_cards.iter_mut().enumerate() {
        *card = safe_rect(
            content_x + idx as f32 * (kpi_w + kpi_gap),
            y,
            kpi_w,
            KPI_HEIGHT,
        );
    }
    y += KPI_HEIGHT + SECTION_GAP;

    let files_h = FILE_SECTION_HEADER_H + FILE_ROW_HEIGHT * DDP_EXPECTED_FILE_COUNT as f32 + 8.0;
    let files_section = safe_rect(content_x, y, content_w, files_h);
    let mut file_rows = [safe_rect(0.0, 0.0, 0.0, 0.0); DDP_EXPECTED_FILE_COUNT];
    for (idx, row) in file_rows.iter_mut().enumerate() {
        *row = safe_rect(
            content_x + 8.0,
            y + FILE_SECTION_HEADER_H + 4.0 + idx as f32 * FILE_ROW_HEIGHT,
            (content_w - 16.0).max(0.0),
            FILE_ROW_HEIGHT - 2.0,
        );
    }
    y += files_h + SECTION_GAP;

    let platforms_h = PLATFORM_SECTION_HEADER_H + PLATFORM_ROW_HEIGHT * 2.0 + 16.0;
    let platforms_section = safe_rect(content_x, y, content_w, platforms_h);
    let p_gap = 8.0;
    let p_w = ((content_w - 16.0 - p_gap * 3.0) / 4.0).max(0.0);
    let mut platform_cards = [safe_rect(0.0, 0.0, 0.0, 0.0); DDP_PLATFORM_TARGET_COUNT];
    for (idx, card) in platform_cards.iter_mut().enumerate() {
        let col = idx % 4;
        let row = idx / 4;
        *card = safe_rect(
            content_x + 8.0 + col as f32 * (p_w + p_gap),
            y + PLATFORM_SECTION_HEADER_H + 4.0 + row as f32 * (PLATFORM_ROW_HEIGHT + 6.0),
            p_w,
            PLATFORM_ROW_HEIGHT,
        );
    }
    y += platforms_h + SECTION_GAP;

    let findings_h =
        FINDING_FILTER_HEIGHT + FINDING_ROW_HEIGHT * DDP_VERIFY_MAX_VISIBLE_FINDINGS as f32 + 12.0;
    let findings_section = safe_rect(content_x, y, content_w, findings_h);
    let f_btn_w = 112.0;
    let f_gap = 6.0;
    let filter_buttons = [
        (
            FindingFilterMode::All,
            safe_rect(
                content_x + content_w - 8.0 - f_btn_w * 3.0 - f_gap * 2.0,
                y + 4.0,
                f_btn_w,
                24.0,
            ),
        ),
        (
            FindingFilterMode::WarningAndBlocker,
            safe_rect(
                content_x + content_w - 8.0 - f_btn_w * 2.0 - f_gap,
                y + 4.0,
                f_btn_w,
                24.0,
            ),
        ),
        (
            FindingFilterMode::BlockerOnly,
            safe_rect(
                content_x + content_w - 8.0 - f_btn_w,
                y + 4.0,
                f_btn_w,
                24.0,
            ),
        ),
    ];
    let mut finding_rows = [safe_rect(0.0, 0.0, 0.0, 0.0); DDP_VERIFY_MAX_VISIBLE_FINDINGS];
    for (idx, row) in finding_rows.iter_mut().enumerate() {
        *row = safe_rect(
            content_x + 8.0,
            y + FINDING_FILTER_HEIGHT + 4.0 + idx as f32 * FINDING_ROW_HEIGHT,
            (content_w - 16.0).max(0.0),
            FINDING_ROW_HEIGHT - 2.0,
        );
    }
    y += findings_h + SECTION_GAP;

    let footer_y = y.min((h - OUTER_PAD - FOOTER_HEIGHT).max(y));
    let footer = safe_rect(content_x, footer_y, content_w, FOOTER_HEIGHT);
    let b_gap = 8.0;
    let b_w = 116.0;
    let btn_seal = safe_rect(
        content_x + content_w - 10.0 - b_w,
        footer_y + 10.0,
        b_w,
        28.0,
    );
    let btn_approve = safe_rect(btn_seal.origin.x - b_gap - b_w, footer_y + 10.0, b_w, 28.0);
    let btn_toggle_md5 = safe_rect(
        btn_approve.origin.x - b_gap - b_w,
        footer_y + 10.0,
        b_w,
        28.0,
    );
    let btn_verify_all = safe_rect(
        btn_toggle_md5.origin.x - b_gap - 128.0,
        footer_y + 10.0,
        128.0,
        28.0,
    );

    DdpVerifyPanelLayout {
        bounds,
        header,
        kpi_cards,
        files_section,
        file_rows,
        platforms_section,
        platform_cards,
        findings_section,
        filter_buttons,
        finding_rows,
        footer,
        btn_verify_all,
        btn_toggle_md5,
        btn_approve,
        btn_seal,
    }
}

#[must_use]
pub fn hit_test_ddp_verify_panel(
    layout: &DdpVerifyPanelLayout,
    point: Vec2,
) -> Option<DdpVerifyHitTarget> {
    if contains(layout.btn_verify_all, point) {
        return Some(DdpVerifyHitTarget::VerifyAllButton);
    }
    if contains(layout.btn_toggle_md5, point) {
        return Some(DdpVerifyHitTarget::ToggleMd5Button);
    }
    if contains(layout.btn_approve, point) {
        return Some(DdpVerifyHitTarget::ApproveReleaseButton);
    }
    if contains(layout.btn_seal, point) {
        return Some(DdpVerifyHitTarget::SealPackageButton);
    }
    for (mode, rect) in layout.filter_buttons {
        if contains(rect, point) {
            return Some(DdpVerifyHitTarget::FilterButton(mode));
        }
    }
    for (idx, rect) in layout.file_rows.iter().enumerate() {
        if contains(*rect, point) {
            return Some(DdpVerifyHitTarget::FileRow(idx));
        }
    }
    for (idx, rect) in layout.platform_cards.iter().enumerate() {
        if contains(*rect, point) {
            return Some(DdpVerifyHitTarget::PlatformCard(idx));
        }
    }
    for (idx, rect) in layout.finding_rows.iter().enumerate() {
        if contains(*rect, point) {
            return Some(DdpVerifyHitTarget::FindingRow(idx));
        }
    }
    None
}
