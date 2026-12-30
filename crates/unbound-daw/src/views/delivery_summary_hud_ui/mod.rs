pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::delivery_summary_hud_ui::copy::{
    COPY_EMPTY_CHECKS, COPY_EMPTY_FORMATS, COPY_FOOTER_HINT, COPY_HUD_SUBTITLE, COPY_HUD_TITLE,
    COPY_SECTION_ARCHIVE, COPY_SECTION_CHECKS, COPY_SECTION_FORMATS, COPY_SELECTED_BADGE,
    archive_tier_label, check_kind_label, check_status_label, delivery_verdict_label,
    format_budget_detail, format_budget_headline, format_category_label, format_check_counter,
    format_check_summary, format_file_count, format_ratio_percent, format_size_bytes,
    hud_theme_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const MAX_FORMAT_CARDS: usize = 6;
pub const MAX_VERIFICATION_LIGHTS: usize = 6;
pub const DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES: usize = 360;

const fn hud_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_DELIVERY_SUMMARY_HUD_ROOT: u64 = hud_key("daw_delivery_summary_hud_root");
pub const KEY_DELIVERY_SUMMARY_HUD_CANVAS: u64 = hud_key("daw_delivery_summary_hud_canvas");
pub const KEY_DELIVERY_SUMMARY_THEME_PILL: u64 = hud_key("daw_delivery_summary_theme_pill");
pub const KEY_DELIVERY_SUMMARY_ARCHIVE_BAR: u64 = hud_key("daw_delivery_summary_archive_bar");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryFormatKind {
    LosslessWav,
    CompressedFlac,
    StreamingMp3,
    StreamingAac,
    MasterDdp,
    StemBundle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationCheckKind {
    FileIntegrity,
    LoudnessPeak,
    SampleRateSpec,
    NamingConvention,
    ChecksumHash,
    ArchivePackage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Passed,
    Warning,
    Failed,
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryVerdict {
    Ready,
    Caution,
    Blocked,
    InProgress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveBudgetTier {
    Comfortable,
    Elevated,
    Critical,
    Exceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatManifestCard {
    pub kind: DeliveryFormatKind,
    pub spec_text: &'static str,
    pub file_count: u32,
    pub raw_bytes: u64,
    pub archived_bytes: u64,
    pub status: CheckStatus,
    pub selected: bool,
    pub hovered: bool,
}

impl FormatManifestCard {
    #[must_use]
    pub const fn new(
        kind: DeliveryFormatKind,
        spec_text: &'static str,
        file_count: u32,
        raw_bytes: u64,
        archived_bytes: u64,
        status: CheckStatus,
    ) -> Self {
        Self {
            kind,
            spec_text,
            file_count,
            raw_bytes,
            archived_bytes,
            status,
            selected: false,
            hovered: false,
        }
    }

    #[must_use]
    pub fn compression_ratio(self) -> f32 {
        if self.raw_bytes == 0 {
            return 0.0;
        }
        let ratio = self.archived_bytes as f64 / self.raw_bytes as f64;
        if ratio.is_finite() {
            ratio.clamp(0.0, 2.0) as f32
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerificationLight {
    pub kind: VerificationCheckKind,
    pub status: CheckStatus,
    pub passed_items: u16,
    pub total_items: u16,
}

impl VerificationLight {
    #[must_use]
    pub const fn new(
        kind: VerificationCheckKind,
        status: CheckStatus,
        passed_items: u16,
        total_items: u16,
    ) -> Self {
        Self {
            kind,
            status,
            passed_items,
            total_items,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeliverySummaryHudState {
    pub active_theme: DawThemeId,
    pub cards: [FormatManifestCard; MAX_FORMAT_CARDS],
    pub card_count: usize,
    pub checks: [VerificationLight; MAX_VERIFICATION_LIGHTS],
    pub check_count: usize,
    pub budget_bytes: u64,
    pub selected_card_index: Option<usize>,
    pub hovered_card_index: Option<usize>,
}

impl Default for DeliverySummaryHudState {
    fn default() -> Self {
        Self::sample_default()
    }
}

impl DeliverySummaryHudState {
    #[must_use]
    pub fn empty(active_theme: DawThemeId) -> Self {
        let placeholder_card = FormatManifestCard::new(
            DeliveryFormatKind::LosslessWav,
            "",
            0,
            0,
            0,
            CheckStatus::Pending,
        );
        let placeholder_check =
            VerificationLight::new(VerificationCheckKind::FileIntegrity, CheckStatus::Pending, 0, 0);
        Self {
            active_theme,
            cards: [placeholder_card; MAX_FORMAT_CARDS],
            card_count: 0,
            checks: [placeholder_check; MAX_VERIFICATION_LIGHTS],
            check_count: 0,
            budget_bytes: 2 * 1024 * 1024 * 1024,
            selected_card_index: None,
            hovered_card_index: None,
        }
    }

    #[must_use]
    pub fn sample_default() -> Self {
        let mut first = FormatManifestCard::new(
            DeliveryFormatKind::LosslessWav,
            "48 kHz / 24 bit 立体声",
            12,
            780 * 1024 * 1024,
            690 * 1024 * 1024,
            CheckStatus::Passed,
        );
        first.selected = true;
        let cards = [
            first,
            FormatManifestCard::new(
                DeliveryFormatKind::CompressedFlac,
                "48 kHz / 24 bit 无损",
                12,
                780 * 1024 * 1024,
                420 * 1024 * 1024,
                CheckStatus::Passed,
            ),
            FormatManifestCard::new(
                DeliveryFormatKind::StreamingMp3,
                "44.1 kHz / 320 kbps",
                12,
                118 * 1024 * 1024,
                112 * 1024 * 1024,
                CheckStatus::Passed,
            ),
            FormatManifestCard::new(
                DeliveryFormatKind::StreamingAac,
                "48 kHz / 256 kbps",
                12,
                96 * 1024 * 1024,
                91 * 1024 * 1024,
                CheckStatus::Warning,
            ),
            FormatManifestCard::new(
                DeliveryFormatKind::MasterDdp,
                "44.1 kHz / 16 bit 镜像",
                1,
                512 * 1024 * 1024,
                478 * 1024 * 1024,
                CheckStatus::Passed,
            ),
            FormatManifestCard::new(
                DeliveryFormatKind::StemBundle,
                "48 kHz / 24 bit 八轨",
                96,
                1_640 * 1024 * 1024,
                940 * 1024 * 1024,
                CheckStatus::Passed,
            ),
        ];
        let checks = [
            VerificationLight::new(VerificationCheckKind::FileIntegrity, CheckStatus::Passed, 145, 145),
            VerificationLight::new(VerificationCheckKind::LoudnessPeak, CheckStatus::Warning, 143, 145),
            VerificationLight::new(VerificationCheckKind::SampleRateSpec, CheckStatus::Passed, 145, 145),
            VerificationLight::new(VerificationCheckKind::NamingConvention, CheckStatus::Passed, 145, 145),
            VerificationLight::new(VerificationCheckKind::ChecksumHash, CheckStatus::Passed, 6, 6),
            VerificationLight::new(VerificationCheckKind::ArchivePackage, CheckStatus::Passed, 6, 6),
        ];
        Self {
            active_theme: DawThemeId::Dark,
            cards,
            card_count: MAX_FORMAT_CARDS,
            checks,
            check_count: MAX_VERIFICATION_LIGHTS,
            budget_bytes: 3_500 * 1024 * 1024,
            selected_card_index: Some(0),
            hovered_card_index: None,
        }
    }

    #[must_use]
    pub fn active_cards(&self) -> &[FormatManifestCard] {
        let count = self.card_count.min(MAX_FORMAT_CARDS);
        &self.cards[..count]
    }

    #[must_use]
    pub fn active_checks(&self) -> &[VerificationLight] {
        let count = self.check_count.min(MAX_VERIFICATION_LIGHTS);
        &self.checks[..count]
    }

    #[must_use]
    pub fn total_raw_bytes(&self) -> u64 {
        let mut total: u64 = 0;
        for card in self.active_cards() {
            total = total.saturating_add(card.raw_bytes);
        }
        total
    }

    #[must_use]
    pub fn total_archived_bytes(&self) -> u64 {
        let mut total: u64 = 0;
        for card in self.active_cards() {
            total = total.saturating_add(card.archived_bytes);
        }
        total
    }

    #[must_use]
    pub fn total_file_count(&self) -> u32 {
        let mut total: u32 = 0;
        for card in self.active_cards() {
            total = total.saturating_add(card.file_count);
        }
        total
    }

    #[must_use]
    pub fn overall_compression_ratio(&self) -> f32 {
        let raw = self.total_raw_bytes();
        if raw == 0 {
            return 0.0;
        }
        let ratio = self.total_archived_bytes() as f64 / raw as f64;
        if ratio.is_finite() {
            ratio.clamp(0.0, 2.0) as f32
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn budget_utilization(&self) -> f32 {
        if self.budget_bytes == 0 {
            return if self.total_archived_bytes() > 0 { 1.0 } else { 0.0 };
        }
        let ratio = self.total_archived_bytes() as f64 / self.budget_bytes as f64;
        if ratio.is_finite() {
            ratio.clamp(0.0, 2.0) as f32
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn budget_tier(&self) -> ArchiveBudgetTier {
        let total = self.total_archived_bytes();
        if total > self.budget_bytes {
            return ArchiveBudgetTier::Exceeded;
        }
        let util = self.budget_utilization();
        if util >= 0.90 {
            ArchiveBudgetTier::Critical
        } else if util >= 0.72 {
            ArchiveBudgetTier::Elevated
        } else {
            ArchiveBudgetTier::Comfortable
        }
    }

    #[must_use]
    pub fn card_share(&self, index: usize) -> f32 {
        let cards = self.active_cards();
        if index >= cards.len() {
            return 0.0;
        }
        let total = self.total_archived_bytes();
        if total == 0 {
            return 0.0;
        }
        let share = cards[index].archived_bytes as f64 / total as f64;
        if share.is_finite() {
            share.clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn check_counts(&self) -> (usize, usize, usize, usize) {
        let mut passed = 0usize;
        let mut warnings = 0usize;
        let mut failed = 0usize;
        let mut pending = 0usize;
        for light in self.active_checks() {
            match light.status {
                CheckStatus::Passed => passed += 1,
                CheckStatus::Warning => warnings += 1,
                CheckStatus::Failed => failed += 1,
                CheckStatus::Pending => pending += 1,
            }
        }
        (passed, warnings, failed, pending)
    }

    #[must_use]
    pub fn overall_verdict(&self) -> DeliveryVerdict {
        let (passed, warnings, failed, pending) = self.check_counts();
        if failed > 0 {
            DeliveryVerdict::Blocked
        } else if pending > 0 || (passed == 0 && warnings == 0) {
            DeliveryVerdict::InProgress
        } else if warnings > 0 || self.budget_tier() == ArchiveBudgetTier::Exceeded {
            DeliveryVerdict::Caution
        } else {
            DeliveryVerdict::Ready
        }
    }

    pub fn select_card(&mut self, index: Option<usize>) {
        let count = self.card_count.min(MAX_FORMAT_CARDS);
        let valid = match index {
            Some(idx) if idx < count => Some(idx),
            _ => None,
        };
        self.selected_card_index = valid;
        for i in 0..MAX_FORMAT_CARDS {
            self.cards[i].selected = valid == Some(i);
        }
    }

    pub fn set_hover_card(&mut self, index: Option<usize>) {
        let count = self.card_count.min(MAX_FORMAT_CARDS);
        let valid = match index {
            Some(idx) if idx < count => Some(idx),
            _ => None,
        };
        self.hovered_card_index = valid;
        for i in 0..MAX_FORMAT_CARDS {
            self.cards[i].hovered = valid == Some(i);
        }
    }

    pub fn set_theme(&mut self, theme: DawThemeId) {
        self.active_theme = theme;
    }

    pub fn cycle_theme(&mut self) -> DawThemeId {
        self.active_theme = self.active_theme.next();
        self.active_theme
    }

    pub fn set_budget_bytes(&mut self, budget_bytes: u64) {
        self.budget_bytes = budget_bytes;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliverySummaryHudPalette {
    pub canvas: Rgba8,
    pub panel: Rgba8,
    pub card: Rgba8,
    pub overlay: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub border_control: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub success: Rgba8,
    pub success_soft: Rgba8,
    pub warning: Rgba8,
    pub warning_soft: Rgba8,
    pub error: Rgba8,
    pub error_soft: Rgba8,
    pub meter_bg: Rgba8,
    pub segment_off: Rgba8,
    pub format_accents: [Rgba8; MAX_FORMAT_CARDS],
}

impl DeliverySummaryHudPalette {
    #[must_use]
    pub const fn from_theme(theme: DawThemeId) -> Self {
        let t = StudioThemeTokens::for_theme(theme);
        Self {
            canvas: t.surface.canvas,
            panel: t.surface.panel,
            card: t.surface.card,
            overlay: t.surface.overlay,
            text_primary: t.text.primary,
            text_secondary: t.text.secondary,
            text_disabled: t.text.disabled,
            text_on_accent: t.text.on_accent,
            border_subtle: t.border.subtle,
            border_strong: t.border.strong,
            border_control: t.border.control_border,
            divider: t.border.divider,
            focus_ring: t.border.focus_ring,
            accent_primary: t.accent.primary,
            accent_soft: t.accent.soft,
            selection_fill: t.accent.selection_fill,
            selection_border: t.accent.selection_border,
            success: t.status.success,
            success_soft: t.status.success_soft,
            warning: t.status.warning,
            warning_soft: t.status.warning_soft,
            error: t.status.error,
            error_soft: t.status.error_soft,
            meter_bg: t.acoustic_meter.track_bg,
            segment_off: t.acoustic_meter.segment_off,
            format_accents: [
                t.tracks[0].accent_bar,
                t.tracks[1].accent_bar,
                t.tracks[2].accent_bar,
                t.tracks[3].accent_bar,
                t.tracks[4].accent_bar,
                t.tracks[5].accent_bar,
            ],
        }
    }

    #[must_use]
    pub const fn status_color(self, status: CheckStatus) -> Rgba8 {
        match status {
            CheckStatus::Passed => self.success,
            CheckStatus::Warning => self.warning,
            CheckStatus::Failed => self.error,
            CheckStatus::Pending => self.text_disabled,
        }
    }

    #[must_use]
    pub const fn status_soft_color(self, status: CheckStatus) -> Rgba8 {
        match status {
            CheckStatus::Passed => self.success_soft,
            CheckStatus::Warning => self.warning_soft,
            CheckStatus::Failed => self.error_soft,
            CheckStatus::Pending => self.overlay,
        }
    }

    #[must_use]
    pub const fn verdict_color(self, verdict: DeliveryVerdict) -> Rgba8 {
        match verdict {
            DeliveryVerdict::Ready => self.success,
            DeliveryVerdict::Caution => self.warning,
            DeliveryVerdict::Blocked => self.error,
            DeliveryVerdict::InProgress => self.accent_primary,
        }
    }

    #[must_use]
    pub const fn verdict_soft_color(self, verdict: DeliveryVerdict) -> Rgba8 {
        match verdict {
            DeliveryVerdict::Ready => self.success_soft,
            DeliveryVerdict::Caution => self.warning_soft,
            DeliveryVerdict::Blocked => self.error_soft,
            DeliveryVerdict::InProgress => self.accent_soft,
        }
    }

    #[must_use]
    pub const fn tier_color(self, tier: ArchiveBudgetTier) -> Rgba8 {
        match tier {
            ArchiveBudgetTier::Comfortable => self.success,
            ArchiveBudgetTier::Elevated => self.warning,
            ArchiveBudgetTier::Critical | ArchiveBudgetTier::Exceeded => self.error,
        }
    }

    #[must_use]
    pub const fn format_accent(self, kind: DeliveryFormatKind) -> Rgba8 {
        let idx = match kind {
            DeliveryFormatKind::LosslessWav => 0,
            DeliveryFormatKind::CompressedFlac => 1,
            DeliveryFormatKind::StreamingMp3 => 2,
            DeliveryFormatKind::StreamingAac => 3,
            DeliveryFormatKind::MasterDdp => 4,
            DeliveryFormatKind::StemBundle => 5,
        };
        self.format_accents[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudHitTarget {
    ThemePill,
    FormatCard(usize),
    CheckLight(usize),
    ArchiveBar,
}

#[derive(Debug, Clone)]
pub struct DeliverySummaryHudLayout {
    pub root: Rect,
    pub theme_pill: Rect,
    pub verdict_badge: Rect,
    pub format_section: Rect,
    pub card_rects: [Rect; MAX_FORMAT_CARDS],
    pub card_count: usize,
    pub check_section: Rect,
    pub light_rects: [Rect; MAX_VERIFICATION_LIGHTS],
    pub light_count: usize,
    pub archive_section: Rect,
    pub archive_bar_rect: Rect,
    pub footer_rect: Rect,
}

fn sanitize_dim(v: f32, fallback: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        fallback
    }
}

fn sanitize_rect(bounds: Rect) -> Rect {
    let x = if bounds.origin.x.is_finite() {
        bounds.origin.x
    } else {
        0.0
    };
    let y = if bounds.origin.y.is_finite() {
        bounds.origin.y
    } else {
        0.0
    };
    let w = sanitize_dim(bounds.size.x, 760.0).max(320.0);
    let h = sanitize_dim(bounds.size.y, 480.0).max(300.0);
    Rect::new(Vec2::new(x, y), Vec2::new(w, h))
}

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    let min_x = rect.origin.x;
    let min_y = rect.origin.y;
    let max_x = rect.origin.x + rect.size.x.max(0.0);
    let max_y = rect.origin.y + rect.size.y.max(0.0);
    point.x >= min_x && point.x <= max_x && point.y >= min_y && point.y <= max_y
}

fn transparent_color(base: Rgba8) -> Draw2dColor {
    Rgba8 {
        r: base.r,
        g: base.g,
        b: base.b,
        a: 0,
    }
    .to_draw2d()
}

#[must_use]
pub fn compute_delivery_summary_hud_layout(
    state: &DeliverySummaryHudState,
    raw_bounds: Rect,
) -> DeliverySummaryHudLayout {
    let root = sanitize_rect(raw_bounds);
    let pad = 16.0_f32;
    let inner_w = (root.size.x - pad * 2.0).max(200.0);
    let inner_x = root.origin.x + pad;
    let mut cursor_y = root.origin.y + pad;

    let header_h = 46.0_f32;
    let theme_pill_w = 88.0_f32;
    let verdict_w = 88.0_f32;
    let theme_pill = Rect::new(
        Vec2::new(inner_x + inner_w - theme_pill_w, cursor_y + 4.0),
        Vec2::new(theme_pill_w, 26.0),
    );
    let verdict_badge = Rect::new(
        Vec2::new(theme_pill.origin.x - verdict_w - 8.0, cursor_y + 4.0),
        Vec2::new(verdict_w, 26.0),
    );
    cursor_y += header_h + 10.0;

    let footer_h = 22.0_f32;
    let archive_h = 92.0_f32;
    let check_h = 94.0_f32;
    let section_gap = 10.0_f32;
    let reserved = archive_h + check_h + footer_h + section_gap * 3.0 + pad;
    let format_h = (root.origin.y + root.size.y - cursor_y - reserved).max(118.0);
    let format_section = Rect::new(Vec2::new(inner_x, cursor_y), Vec2::new(inner_w, format_h));

    let zero_rect = Rect::new(Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0));
    let mut card_rects = [zero_rect; MAX_FORMAT_CARDS];
    let card_count = state.card_count.min(MAX_FORMAT_CARDS);
    let cols = if inner_w >= 620.0 { 3usize } else { 2usize };
    let rows = if card_count == 0 {
        1usize
    } else {
        card_count.div_ceil(cols)
    };
    let grid_top = format_section.origin.y + 26.0;
    let grid_h = (format_section.size.y - 34.0).max(60.0);
    let gap = 8.0_f32;
    let cell_w = ((inner_w - 16.0 - gap * (cols.saturating_sub(1) as f32)) / (cols as f32)).max(60.0);
    let cell_h = ((grid_h - gap * (rows.saturating_sub(1) as f32)) / (rows as f32)).max(36.0);
    for (idx, slot) in card_rects.iter_mut().enumerate().take(card_count) {
        let col = idx % cols;
        let row = idx / cols;
        let x = format_section.origin.x + 8.0 + (col as f32) * (cell_w + gap);
        let y = grid_top + (row as f32) * (cell_h + gap);
        *slot = Rect::new(Vec2::new(x, y), Vec2::new(cell_w, cell_h));
    }
    cursor_y += format_h + section_gap;

    let check_section = Rect::new(Vec2::new(inner_x, cursor_y), Vec2::new(inner_w, check_h));
    let mut light_rects = [zero_rect; MAX_VERIFICATION_LIGHTS];
    let light_count = state.check_count.min(MAX_VERIFICATION_LIGHTS);
    let light_cols = if inner_w >= 620.0 { 3usize } else { 2usize };
    let light_rows = if light_count == 0 {
        1usize
    } else {
        light_count.div_ceil(light_cols)
    };
    let l_top = check_section.origin.y + 26.0;
    let l_h = (check_section.size.y - 34.0).max(40.0);
    let l_w = ((inner_w - 16.0 - gap * (light_cols.saturating_sub(1) as f32)) / (light_cols as f32))
        .max(60.0);
    let l_cell_h =
        ((l_h - gap * (light_rows.saturating_sub(1) as f32)) / (light_rows as f32)).max(20.0);
    for (idx, slot) in light_rects.iter_mut().enumerate().take(light_count) {
        let col = idx % light_cols;
        let row = idx / light_cols;
        let x = check_section.origin.x + 8.0 + (col as f32) * (l_w + gap);
        let y = l_top + (row as f32) * (l_cell_h + gap);
        *slot = Rect::new(Vec2::new(x, y), Vec2::new(l_w, l_cell_h));
    }
    cursor_y += check_h + section_gap;

    let archive_section = Rect::new(Vec2::new(inner_x, cursor_y), Vec2::new(inner_w, archive_h));
    let archive_bar_rect = Rect::new(
        Vec2::new(archive_section.origin.x + 10.0, archive_section.origin.y + 44.0),
        Vec2::new((archive_section.size.x - 20.0).max(80.0), 16.0),
    );
    cursor_y += archive_h + section_gap;

    let footer_rect = Rect::new(Vec2::new(inner_x, cursor_y), Vec2::new(inner_w, footer_h));

    DeliverySummaryHudLayout {
        root,
        theme_pill,
        verdict_badge,
        format_section,
        card_rects,
        card_count,
        check_section,
        light_rects,
        light_count,
        archive_section,
        archive_bar_rect,
        footer_rect,
    }
}

#[must_use]
pub fn hit_test_delivery_summary_hud(
    state: &DeliverySummaryHudState,
    raw_bounds: Rect,
    pointer: Vec2,
) -> Option<HudHitTarget> {
    if !pointer.x.is_finite() || !pointer.y.is_finite() {
        return None;
    }
    let layout = compute_delivery_summary_hud_layout(state, raw_bounds);
    if rect_contains(layout.theme_pill, pointer) {
        return Some(HudHitTarget::ThemePill);
    }
    for idx in 0..layout.card_count {
        if rect_contains(layout.card_rects[idx], pointer) {
            return Some(HudHitTarget::FormatCard(idx));
        }
    }
    for idx in 0..layout.light_count {
        if rect_contains(layout.light_rects[idx], pointer) {
            return Some(HudHitTarget::CheckLight(idx));
        }
    }
    if rect_contains(layout.archive_bar_rect, pointer) {
        return Some(HudHitTarget::ArchiveBar);
    }
    None
}

pub fn apply_delivery_summary_pointer(
    state: &mut DeliverySummaryHudState,
    raw_bounds: Rect,
    pointer: Vec2,
    clicked: bool,
) -> Option<HudHitTarget> {
    let target = hit_test_delivery_summary_hud(state, raw_bounds, pointer);
    match target {
        Some(HudHitTarget::FormatCard(idx)) => {
            state.set_hover_card(Some(idx));
            if clicked {
                state.select_card(Some(idx));
            }
        }
        Some(HudHitTarget::ThemePill) => {
            state.set_hover_card(None);
            if clicked {
                state.cycle_theme();
            }
        }
        _ => {
            state.set_hover_card(None);
        }
    }
    target
}

#[must_use]
pub fn build_delivery_summary_hud_commands(
    state: &DeliverySummaryHudState,
    raw_bounds: Rect,
) -> Vec<Draw2dCommand> {
    let palette = DeliverySummaryHudPalette::from_theme(state.active_theme);
    let layout = compute_delivery_summary_hud_layout(state, raw_bounds);
    let mut cmds: Vec<Draw2dCommand> = Vec::with_capacity(140);
    let clear = transparent_color(palette.panel);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root,
        radii: [10.0, 10.0, 10.0, 10.0],
        fill: palette.panel.to_draw2d(),
        stroke: palette.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            Vec2::new(layout.root.origin.x + 12.0, layout.root.origin.y + 1.0),
            Vec2::new((layout.root.size.x - 24.0).max(0.0), 2.5),
        ),
        fill: palette.accent_primary.to_draw2d(),
        stroke: clear,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let title_x = layout.root.origin.x + 16.0;
    let title_y = layout.root.origin.y + 16.0;
    let title_w = (layout.verdict_badge.origin.x - title_x - 10.0).max(80.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(Vec2::new(title_x, title_y), Vec2::new(title_w, 24.0)),
        COPY_HUD_TITLE,
        16.0,
        palette.text_primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(Vec2::new(title_x, title_y + 22.0), Vec2::new(title_w, 16.0)),
        COPY_HUD_SUBTITLE,
        10.5,
        palette.text_secondary.to_draw2d(),
    ));

    let verdict = state.overall_verdict();
    let v_color = palette.verdict_color(verdict);
    let v_soft = palette.verdict_soft_color(verdict);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.verdict_badge,
        radii: [13.0, 13.0, 13.0, 13.0],
        fill: v_soft.to_draw2d(),
        stroke: v_color.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            layout.verdict_badge.origin.x + 13.0,
            layout.verdict_badge.origin.y + layout.verdict_badge.size.y * 0.5,
        ),
        radius: 4.5,
        fill: v_color.to_draw2d(),
        stroke: clear,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.verdict_badge.origin.x + 22.0, layout.verdict_badge.origin.y),
            Vec2::new((layout.verdict_badge.size.x - 28.0).max(20.0), layout.verdict_badge.size.y),
        ),
        delivery_verdict_label(verdict),
        11.0,
        palette.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.theme_pill,
        radii: [13.0, 13.0, 13.0, 13.0],
        fill: palette.overlay.to_draw2d(),
        stroke: palette.border_control.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.theme_pill.origin.x + 10.0, layout.theme_pill.origin.y),
            Vec2::new((layout.theme_pill.size.x - 16.0).max(24.0), layout.theme_pill.size.y),
        ),
        hud_theme_label(state.active_theme),
        10.5,
        palette.text_secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.format_section,
        radii: [8.0, 8.0, 8.0, 8.0],
        fill: palette.canvas.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.format_section.origin.x + 10.0, layout.format_section.origin.y + 6.0),
            Vec2::new(160.0, 16.0),
        ),
        COPY_SECTION_FORMATS,
        11.5,
        palette.text_primary.to_draw2d(),
    ));

    if layout.card_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                Vec2::new(
                    layout.format_section.origin.x + 12.0,
                    layout.format_section.origin.y + 38.0,
                ),
                Vec2::new((layout.format_section.size.x - 24.0).max(40.0), 24.0),
            ),
            COPY_EMPTY_FORMATS,
            11.0,
            palette.text_disabled.to_draw2d(),
        ));
    } else {
        for idx in 0..layout.card_count {
            let card = state.cards[idx];
            let rect = layout.card_rects[idx];
            let accent = palette.format_accent(card.kind);
            let status_color = palette.status_color(card.status);
            let fill = if card.selected {
                palette.selection_fill
            } else if card.hovered {
                palette.overlay
            } else {
                palette.card
            };
            let stroke = if card.selected {
                palette.selection_border
            } else if card.hovered {
                palette.focus_ring
            } else {
                palette.border_subtle
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [6.0, 6.0, 6.0, 6.0],
                fill: fill.to_draw2d(),
                stroke: stroke.to_draw2d(),
                stroke_width: if card.selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    Vec2::new(rect.origin.x + 2.0, rect.origin.y + 8.0),
                    Vec2::new(3.5, (rect.size.y - 16.0).max(8.0)),
                ),
                fill: accent.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(rect.origin.x + rect.size.x - 13.0, rect.origin.y + 14.0),
                radius: 4.0,
                fill: status_color.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let inner_text_w = (rect.size.x - 32.0).max(40.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    Vec2::new(rect.origin.x + 11.0, rect.origin.y + 6.0),
                    Vec2::new(inner_text_w, 16.0),
                ),
                format_category_label(card.kind),
                11.0,
                palette.text_primary.to_draw2d(),
            ));
            let spec_line = if card.selected {
                format!("{} · {}", card.spec_text, COPY_SELECTED_BADGE)
            } else {
                card.spec_text.to_string()
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    Vec2::new(rect.origin.x + 11.0, rect.origin.y + 22.0),
                    Vec2::new((rect.size.x - 18.0).max(40.0), 14.0),
                ),
                spec_line,
                9.5,
                palette.text_secondary.to_draw2d(),
            ));
            let share = state.card_share(idx);
            let meta_line = format!(
                "{} · {} ({})",
                format_file_count(card.file_count),
                format_size_bytes(card.archived_bytes),
                format_ratio_percent(share)
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    Vec2::new(rect.origin.x + 11.0, rect.origin.y + 37.0),
                    Vec2::new((rect.size.x - 18.0).max(40.0), 14.0),
                ),
                meta_line,
                9.5,
                palette.text_primary.to_draw2d(),
            ));
            let mini_track_y = (rect.origin.y + rect.size.y - 9.0).max(rect.origin.y + 42.0);
            let mini_track_w = (rect.size.x - 20.0).max(20.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    Vec2::new(rect.origin.x + 11.0, mini_track_y),
                    Vec2::new(mini_track_w, 4.0),
                ),
                radii: [2.0, 2.0, 2.0, 2.0],
                fill: palette.meter_bg.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let mini_fill_w = (mini_track_w * share.clamp(0.0, 1.0)).max(2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    Vec2::new(rect.origin.x + 11.0, mini_track_y),
                    Vec2::new(mini_fill_w, 4.0),
                ),
                radii: [2.0, 2.0, 2.0, 2.0],
                fill: accent.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.check_section,
        radii: [8.0, 8.0, 8.0, 8.0],
        fill: palette.canvas.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.check_section.origin.x + 10.0, layout.check_section.origin.y + 6.0),
            Vec2::new(120.0, 16.0),
        ),
        COPY_SECTION_CHECKS,
        11.5,
        palette.text_primary.to_draw2d(),
    ));
    let (passed, warnings, failed, pending) = state.check_counts();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.check_section.origin.x + 130.0, layout.check_section.origin.y + 6.0),
            Vec2::new((layout.check_section.size.x - 140.0).max(80.0), 16.0),
        ),
        format_check_summary(passed, warnings, failed, pending),
        10.0,
        palette.text_secondary.to_draw2d(),
    ));

    if layout.light_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                Vec2::new(
                    layout.check_section.origin.x + 12.0,
                    layout.check_section.origin.y + 38.0,
                ),
                Vec2::new((layout.check_section.size.x - 24.0).max(40.0), 22.0),
            ),
            COPY_EMPTY_CHECKS,
            11.0,
            palette.text_disabled.to_draw2d(),
        ));
    } else {
        for idx in 0..layout.light_count {
            let light = state.checks[idx];
            let rect = layout.light_rects[idx];
            let led_color = palette.status_color(light.status);
            let soft_color = palette.status_soft_color(light.status);
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [5.0, 5.0, 5.0, 5.0],
                fill: soft_color.to_draw2d(),
                stroke: palette.border_subtle.to_draw2d(),
                stroke_width: 0.75,
                opacity: 1.0,
            });
            let cy = rect.origin.y + rect.size.y * 0.5;
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(rect.origin.x + 13.0, cy),
                radius: 6.5,
                fill: led_color.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 0.25,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(rect.origin.x + 13.0, cy),
                radius: 3.8,
                fill: led_color.to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let label = format!(
                "{} · {} ({})",
                check_kind_label(light.kind),
                check_status_label(light.status),
                format_check_counter(light.passed_items, light.total_items)
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    Vec2::new(rect.origin.x + 24.0, rect.origin.y),
                    Vec2::new((rect.size.x - 30.0).max(24.0), rect.size.y),
                ),
                label,
                9.5,
                palette.text_primary.to_draw2d(),
            ));
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.archive_section,
        radii: [8.0, 8.0, 8.0, 8.0],
        fill: palette.canvas.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let tier = state.budget_tier();
    let tier_color = palette.tier_color(tier);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(layout.archive_section.origin.x + 10.0, layout.archive_section.origin.y + 6.0),
            Vec2::new(100.0, 16.0),
        ),
        COPY_SECTION_ARCHIVE,
        11.5,
        palette.text_primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(
                layout.archive_section.origin.x + 112.0,
                layout.archive_section.origin.y + 6.0,
            ),
            Vec2::new((layout.archive_section.size.x - 122.0).max(80.0), 16.0),
        ),
        archive_tier_label(tier),
        10.5,
        tier_color.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(
                layout.archive_section.origin.x + 10.0,
                layout.archive_section.origin.y + 24.0,
            ),
            Vec2::new((layout.archive_section.size.x - 20.0).max(80.0), 16.0),
        ),
        format_budget_headline(state.total_archived_bytes(), state.budget_bytes, tier),
        10.5,
        palette.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.archive_bar_rect,
        radii: [6.0, 6.0, 6.0, 6.0],
        fill: palette.meter_bg.to_draw2d(),
        stroke: palette.border_control.to_draw2d(),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    let bar_w = layout.archive_bar_rect.size.x;
    let bar_h = layout.archive_bar_rect.size.y;
    let scale_denom = state.budget_bytes.max(state.total_archived_bytes()).max(1);
    let mut seg_x = layout.archive_bar_rect.origin.x;
    for card in state.active_cards() {
        let seg_ratio = (card.archived_bytes as f64 / scale_denom as f64).clamp(0.0, 1.0) as f32;
        let seg_w = (bar_w * seg_ratio).min(layout.archive_bar_rect.origin.x + bar_w - seg_x);
        if seg_w >= 1.5 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(
                    Vec2::new(seg_x, layout.archive_bar_rect.origin.y + 1.5),
                    Vec2::new(seg_w, (bar_h - 3.0).max(2.0)),
                ),
                fill: palette.format_accent(card.kind).to_draw2d(),
                stroke: clear,
                stroke_width: 0.0,
                opacity: 1.0,
            });
            seg_x += seg_w;
        }
    }
    if state.total_archived_bytes() > state.budget_bytes && state.budget_bytes > 0 {
        let cap_ratio = (state.budget_bytes as f64 / scale_denom as f64).clamp(0.0, 1.0) as f32;
        let cap_x = layout.archive_bar_rect.origin.x + bar_w * cap_ratio;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cap_x, layout.archive_bar_rect.origin.y - 3.0),
            end: Vec2::new(cap_x, layout.archive_bar_rect.origin.y + bar_h + 3.0),
            color: palette.error.to_draw2d(),
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            Vec2::new(
                layout.archive_section.origin.x + 10.0,
                layout.archive_section.origin.y + 66.0,
            ),
            Vec2::new((layout.archive_section.size.x - 20.0).max(80.0), 16.0),
        ),
        format_budget_detail(
            state.total_archived_bytes(),
            state.budget_bytes,
            state.overall_compression_ratio(),
            state.total_file_count(),
        ),
        10.0,
        palette.text_secondary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        layout.footer_rect,
        COPY_FOOTER_HINT,
        9.5,
        palette.text_disabled.to_draw2d(),
    ));

    if cmds.len() > DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES {
        cmds.truncate(DELIVERY_SUMMARY_HUD_MAX_PRIMITIVES);
    }
    cmds
}
