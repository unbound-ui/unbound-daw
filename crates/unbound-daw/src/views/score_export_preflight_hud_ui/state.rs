use std::collections::BTreeMap;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::score_export_preflight_hud_ui::copy::{
    COPY_CHECK_BEAM_SLOPE, COPY_CHECK_FILENAME_SAFE, COPY_CHECK_LYRIC_GAP, COPY_CHECK_MARGINS,
    COPY_CHECK_NOTEHEAD_COLLISION, COPY_CHECK_STAFF_SPACE, COPY_CHECK_TEMPO,
    COPY_CHECK_VECTOR_STRUCTURE, COPY_CLEF_ALTO, COPY_CLEF_BASS, COPY_CLEF_PERCUSSION,
    COPY_CLEF_TENOR, COPY_CLEF_TREBLE, COPY_ERR_FILENAME_UNSAFE, COPY_ERR_MARGIN_INVALID,
    COPY_ERR_STAFF_SPACE_RANGE, COPY_ERR_TEMPO_RANGE, COPY_ERR_VECTOR_INVALID,
    COPY_FORMAT_MUSICXML, COPY_FORMAT_PDF, COPY_FORMAT_SVG, COPY_ORIENT_LANDSCAPE,
    COPY_ORIENT_PORTRAIT, COPY_PAPER_A3, COPY_PAPER_A4, COPY_PAPER_B4, COPY_PAPER_LETTER,
    COPY_PAPER_TABLOID,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES: usize = 420;
pub const MAX_VISIBLE_PARTS: usize = 16;
pub const MIN_STAFF_SPACE_MM: f32 = 0.8;
pub const MAX_STAFF_SPACE_MM: f32 = 3.5;
pub const MIN_TEMPO_BPM: u16 = 20;
pub const MAX_TEMPO_BPM: u16 = 320;
pub const MAX_BEAM_SLOPE: f32 = 0.25;
pub const MIN_LYRIC_GAP_SP: f32 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaperSizePreset {
    A4,
    A3,
    UsLetter,
    Tabloid,
    B4,
}

impl PaperSizePreset {
    #[must_use]
    pub const fn dimensions_mm(self, orientation: PageOrientation) -> (f32, f32) {
        let (w, h) = match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::UsLetter => (215.9, 279.4),
            Self::Tabloid => (279.4, 431.8),
            Self::B4 => (250.0, 353.0),
        };
        match orientation {
            PageOrientation::Portrait => (w, h),
            PageOrientation::Landscape => (h, w),
        }
    }

    #[must_use]
    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::A4 => COPY_PAPER_A4,
            Self::A3 => COPY_PAPER_A3,
            Self::UsLetter => COPY_PAPER_LETTER,
            Self::Tabloid => COPY_PAPER_TABLOID,
            Self::B4 => COPY_PAPER_B4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

impl PageOrientation {
    #[must_use]
    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::Portrait => COPY_ORIENT_PORTRAIT,
            Self::Landscape => COPY_ORIENT_LANDSCAPE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportVectorFormat {
    Pdf14Vector,
    SvgMultiPage,
    MusicXml40,
}

impl ExportVectorFormat {
    #[must_use]
    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::Pdf14Vector => COPY_FORMAT_PDF,
            Self::SvgMultiPage => COPY_FORMAT_SVG,
            Self::MusicXml40 => COPY_FORMAT_MUSICXML,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
}

impl PartClefKind {
    #[must_use]
    pub const fn copy_label(self) -> &'static str {
        match self {
            Self::Treble => COPY_CLEF_TREBLE,
            Self::Bass => COPY_CLEF_BASS,
            Self::Alto => COPY_CLEF_ALTO,
            Self::Tenor => COPY_CLEF_TENOR,
            Self::Percussion => COPY_CLEF_PERCUSSION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreflightSeverity {
    Pass,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreflightMarginsMm {
    pub top_mm: f32,
    pub bottom_mm: f32,
    pub left_mm: f32,
    pub right_mm: f32,
    pub binding_gutter_mm: f32,
}

impl Default for PreflightMarginsMm {
    fn default() -> Self {
        Self {
            top_mm: 16.0,
            bottom_mm: 16.0,
            left_mm: 14.0,
            right_mm: 14.0,
            binding_gutter_mm: 6.0,
        }
    }
}

impl PreflightMarginsMm {
    #[must_use]
    pub fn has_invalid_value(&self) -> bool {
        let values = [
            self.top_mm,
            self.bottom_mm,
            self.left_mm,
            self.right_mm,
            self.binding_gutter_mm,
        ];
        values.iter().any(|v| !v.is_finite() || *v < 0.0)
    }

    #[must_use]
    pub fn horizontal_total_mm(&self) -> f32 {
        self.left_mm + self.right_mm + self.binding_gutter_mm
    }

    #[must_use]
    pub fn vertical_total_mm(&self) -> f32 {
        self.top_mm + self.bottom_mm
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartHeaderVm {
    pub part_id: String,
    pub display_name: String,
    pub short_name: String,
    pub clef: PartClefKind,
    pub transpose_semitones: i8,
    pub folded_rest_bars: u16,
    pub export_filename: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreflightCheckItem {
    pub title: &'static str,
    pub severity: PreflightSeverity,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreflightAuditSummary {
    pub items: Vec<PreflightCheckItem>,
    pub pass_count: usize,
    pub warning_count: usize,
    pub blocker_count: usize,
    pub overall: PreflightSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreExportPreflightHudState {
    pub theme_id: DawThemeId,
    pub title: String,
    pub subtitle: String,
    pub composer: String,
    pub arranger: String,
    pub tempo_bpm: u16,
    pub paper_size: PaperSizePreset,
    pub orientation: PageOrientation,
    pub format: ExportVectorFormat,
    pub margins_mm: PreflightMarginsMm,
    pub staff_space_mm: f32,
    pub extracted_part_mode: bool,
    pub hide_empty_staves: bool,
    pub preview_odd_page: bool,
    pub current_page: u16,
    pub total_pages: u16,
    pub active_part_id: String,
    pub parts: BTreeMap<String, PartHeaderVm>,
    pub max_notehead_overlap_area: f32,
    pub min_lyric_gap_sp: f32,
    pub max_beam_slope_abs: f32,
    pub vector_structure_valid: bool,
}

impl Default for ScoreExportPreflightHudState {
    fn default() -> Self {
        let mut parts = BTreeMap::new();
        parts.insert(
            "flute".to_string(),
            PartHeaderVm {
                part_id: "flute".to_string(),
                display_name: "第一长笛".to_string(),
                short_name: "笛一".to_string(),
                clef: PartClefKind::Treble,
                transpose_semitones: 0,
                folded_rest_bars: 4,
                export_filename: "长笛一分谱".to_string(),
            },
        );
        parts.insert(
            "clarinet_bb".to_string(),
            PartHeaderVm {
                part_id: "clarinet_bb".to_string(),
                display_name: "降B单簧管".to_string(),
                short_name: "单簧".to_string(),
                clef: PartClefKind::Treble,
                transpose_semitones: 2,
                folded_rest_bars: 6,
                export_filename: "降B单簧管分谱".to_string(),
            },
        );
        parts.insert(
            "cello".to_string(),
            PartHeaderVm {
                part_id: "cello".to_string(),
                display_name: "大提琴".to_string(),
                short_name: "大提".to_string(),
                clef: PartClefKind::Bass,
                transpose_semitones: 0,
                folded_rest_bars: 2,
                export_filename: "大提琴分谱".to_string(),
            },
        );

        Self {
            theme_id: DawThemeId::Dark,
            title: "交响序曲第一乐章".to_string(),
            subtitle: "总谱与分谱出版校样".to_string(),
            composer: "示范作曲".to_string(),
            arranger: "示范编曲".to_string(),
            tempo_bpm: 112,
            paper_size: PaperSizePreset::A4,
            orientation: PageOrientation::Portrait,
            format: ExportVectorFormat::Pdf14Vector,
            margins_mm: PreflightMarginsMm::default(),
            staff_space_mm: 1.75,
            extracted_part_mode: true,
            hide_empty_staves: true,
            preview_odd_page: true,
            current_page: 1,
            total_pages: 8,
            active_part_id: "clarinet_bb".to_string(),
            parts,
            max_notehead_overlap_area: 0.0,
            min_lyric_gap_sp: 0.35,
            max_beam_slope_abs: 0.18,
            vector_structure_valid: true,
        }
    }
}

impl ScoreExportPreflightHudState {
    #[must_use]
    pub fn active_part(&self) -> Option<&PartHeaderVm> {
        self.parts
            .get(&self.active_part_id)
            .or_else(|| self.parts.values().next())
    }

    #[must_use]
    pub fn is_filename_safe(name: &str) -> bool {
        if name.trim().is_empty() {
            return false;
        }
        if name.contains('/') || name.contains('\\') || name.contains("..") || name.contains(':') {
            return false;
        }
        let upper = name.trim().to_ascii_uppercase();
        !matches!(
            upper.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "LPT1" | "LPT2"
        )
    }

    #[must_use]
    pub fn run_preflight_audit(&self) -> PreflightAuditSummary {
        let mut items = Vec::with_capacity(8);
        let (page_w, page_h) = self.paper_size.dimensions_mm(self.orientation);
        let margin_invalid = self.margins_mm.has_invalid_value()
            || self.margins_mm.horizontal_total_mm() >= page_w
            || self.margins_mm.vertical_total_mm() >= page_h;
        items.push(if margin_invalid {
            PreflightCheckItem {
                title: COPY_CHECK_MARGINS,
                severity: PreflightSeverity::Blocker,
                detail: COPY_ERR_MARGIN_INVALID.to_string(),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_MARGINS,
                severity: PreflightSeverity::Pass,
                detail: format!(
                    "可用宽度 {:.1} / 高度 {:.1} 毫米",
                    page_w - self.margins_mm.horizontal_total_mm(),
                    page_h - self.margins_mm.vertical_total_mm()
                ),
            }
        });

        let staff_ok = self.staff_space_mm.is_finite()
            && self.staff_space_mm >= MIN_STAFF_SPACE_MM
            && self.staff_space_mm <= MAX_STAFF_SPACE_MM;
        items.push(if staff_ok {
            PreflightCheckItem {
                title: COPY_CHECK_STAFF_SPACE,
                severity: PreflightSeverity::Pass,
                detail: format!("当前线距 {:.2} 毫米", self.staff_space_mm),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_STAFF_SPACE,
                severity: PreflightSeverity::Blocker,
                detail: COPY_ERR_STAFF_SPACE_RANGE.to_string(),
            }
        });

        let tempo_ok = self.tempo_bpm >= MIN_TEMPO_BPM && self.tempo_bpm <= MAX_TEMPO_BPM;
        items.push(if tempo_ok {
            PreflightCheckItem {
                title: COPY_CHECK_TEMPO,
                severity: PreflightSeverity::Pass,
                detail: format!("当前每分钟 {} 拍", self.tempo_bpm),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_TEMPO,
                severity: PreflightSeverity::Warning,
                detail: COPY_ERR_TEMPO_RANGE.to_string(),
            }
        });

        let overlap_ok =
            self.max_notehead_overlap_area.is_finite() && self.max_notehead_overlap_area <= 0.0;
        items.push(if overlap_ok {
            PreflightCheckItem {
                title: COPY_CHECK_NOTEHEAD_COLLISION,
                severity: PreflightSeverity::Pass,
                detail: "重叠面积 0.00 平方线距".to_string(),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_NOTEHEAD_COLLISION,
                severity: PreflightSeverity::Blocker,
                detail: format!("检测到重叠 {:.2} 平方线距", self.max_notehead_overlap_area),
            }
        });

        let lyric_ok =
            self.min_lyric_gap_sp.is_finite() && self.min_lyric_gap_sp >= MIN_LYRIC_GAP_SP;
        items.push(if lyric_ok {
            PreflightCheckItem {
                title: COPY_CHECK_LYRIC_GAP,
                severity: PreflightSeverity::Pass,
                detail: format!("最小间距 {:.2} 线距", self.min_lyric_gap_sp),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_LYRIC_GAP,
                severity: PreflightSeverity::Warning,
                detail: format!("间距偏紧 {:.2} 线距", self.min_lyric_gap_sp),
            }
        });

        let beam_ok =
            self.max_beam_slope_abs.is_finite() && self.max_beam_slope_abs <= MAX_BEAM_SLOPE;
        items.push(if beam_ok {
            PreflightCheckItem {
                title: COPY_CHECK_BEAM_SLOPE,
                severity: PreflightSeverity::Pass,
                detail: format!("最大斜率 {:.2}", self.max_beam_slope_abs),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_BEAM_SLOPE,
                severity: PreflightSeverity::Warning,
                detail: format!("斜率超限 {:.2}", self.max_beam_slope_abs),
            }
        });

        let all_names_safe = self
            .parts
            .values()
            .all(|part| Self::is_filename_safe(&part.export_filename));
        items.push(if all_names_safe {
            PreflightCheckItem {
                title: COPY_CHECK_FILENAME_SAFE,
                severity: PreflightSeverity::Pass,
                detail: format!("已校验 {} 份分谱命名", self.parts.len()),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_FILENAME_SAFE,
                severity: PreflightSeverity::Blocker,
                detail: COPY_ERR_FILENAME_UNSAFE.to_string(),
            }
        });

        items.push(if self.vector_structure_valid {
            PreflightCheckItem {
                title: COPY_CHECK_VECTOR_STRUCTURE,
                severity: PreflightSeverity::Pass,
                detail: format!("{} 校验通过", self.format.copy_label()),
            }
        } else {
            PreflightCheckItem {
                title: COPY_CHECK_VECTOR_STRUCTURE,
                severity: PreflightSeverity::Blocker,
                detail: COPY_ERR_VECTOR_INVALID.to_string(),
            }
        });

        let mut pass_count = 0usize;
        let mut warning_count = 0usize;
        let mut blocker_count = 0usize;
        for item in &items {
            match item.severity {
                PreflightSeverity::Pass => pass_count += 1,
                PreflightSeverity::Warning => warning_count += 1,
                PreflightSeverity::Blocker => blocker_count += 1,
            }
        }

        let overall = if blocker_count > 0 {
            PreflightSeverity::Blocker
        } else if warning_count > 0 {
            PreflightSeverity::Warning
        } else {
            PreflightSeverity::Pass
        };

        PreflightAuditSummary {
            items,
            pass_count,
            warning_count,
            blocker_count,
            overall,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScoreExportPreflightAction {
    SelectPaperSize(PaperSizePreset),
    ToggleOrientation,
    SelectFormat(ExportVectorFormat),
    TogglePartMode,
    SelectPart(String),
    ToggleHideEmptyStaves,
    SetBindingGutterMm(f32),
    SetStaffSpaceMm(f32),
    ToggleOddPagePreview,
    SetTheme(DawThemeId),
}

pub fn apply_score_export_preflight_action(
    state: &mut ScoreExportPreflightHudState,
    action: ScoreExportPreflightAction,
) {
    match action {
        ScoreExportPreflightAction::SelectPaperSize(preset) => {
            state.paper_size = preset;
        }
        ScoreExportPreflightAction::ToggleOrientation => {
            state.orientation = match state.orientation {
                PageOrientation::Portrait => PageOrientation::Landscape,
                PageOrientation::Landscape => PageOrientation::Portrait,
            };
        }
        ScoreExportPreflightAction::SelectFormat(format) => {
            state.format = format;
        }
        ScoreExportPreflightAction::TogglePartMode => {
            state.extracted_part_mode = !state.extracted_part_mode;
        }
        ScoreExportPreflightAction::SelectPart(part_id) => {
            if state.parts.contains_key(&part_id) {
                state.active_part_id = part_id;
            }
        }
        ScoreExportPreflightAction::ToggleHideEmptyStaves => {
            state.hide_empty_staves = !state.hide_empty_staves;
        }
        ScoreExportPreflightAction::SetBindingGutterMm(gutter_mm) => {
            if gutter_mm.is_finite() {
                state.margins_mm.binding_gutter_mm = gutter_mm.max(0.0);
            }
        }
        ScoreExportPreflightAction::SetStaffSpaceMm(staff_space_mm) => {
            if staff_space_mm.is_finite() {
                state.staff_space_mm = staff_space_mm;
            }
        }
        ScoreExportPreflightAction::ToggleOddPagePreview => {
            state.preview_odd_page = !state.preview_odd_page;
            state.current_page = if state.preview_odd_page { 1 } else { 2 };
        }
        ScoreExportPreflightAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePreflightHudLayoutMetrics {
    pub root_rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub part_header_rect: Draw2dRect,
    pub checks_rect: Draw2dRect,
    pub wireframe_rect: Draw2dRect,
    pub footer_rect: Draw2dRect,
}

impl ScorePreflightHudLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Draw2dRect) -> Self {
        let x = rect.origin.x;
        let y = rect.origin.y;
        let w = rect.size.x.max(640.0);
        let h = rect.size.y.max(480.0);
        let pad = 12.0;
        let inner_w = (w - pad * 2.0).max(200.0);
        let header_h = 58.0;
        let part_header_h = 84.0;
        let footer_h = 44.0;
        let middle_y = y + pad + header_h + 8.0 + part_header_h + 8.0;
        let middle_h = (h - pad * 2.0 - header_h - part_header_h - footer_h - 24.0).max(160.0);
        let wireframe_w = (inner_w * 0.34).clamp(180.0, 290.0);
        let checks_w = (inner_w - wireframe_w - 10.0).max(220.0);

        Self {
            root_rect: Rect::new(x, y, w, h),
            header_rect: Rect::new(x + pad, y + pad, inner_w, header_h),
            part_header_rect: Rect::new(x + pad, y + pad + header_h + 8.0, inner_w, part_header_h),
            checks_rect: Rect::new(x + pad, middle_y, checks_w, middle_h),
            wireframe_rect: Rect::new(x + pad + checks_w + 10.0, middle_y, wireframe_w, middle_h),
            footer_rect: Rect::new(x + pad, middle_y + middle_h + 8.0, inner_w, footer_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScorePreflightRenderStats {
    pub header_primitives: usize,
    pub part_header_primitives: usize,
    pub checks_primitives: usize,
    pub wireframe_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}
