use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::views::notation_toolbox_ui::copy::{
    COPY_EXPORT_PAPER_A4, COPY_EXPORT_PAPER_LETTER, COPY_EXPORT_SCOPE_FULL,
    COPY_EXPORT_TEMPLATE_DUAL, COPY_EXPORT_TEMPLATE_JIANPU, COPY_EXPORT_TEMPLATE_LEAD_SHEET,
    COPY_EXPORT_TEMPLATE_STAFF, COPY_INVERSION_FIRST, COPY_INVERSION_ROOT, COPY_INVERSION_SECOND,
    COPY_MODE_BOTH, COPY_MODE_GUITAR, COPY_MODE_PIANO, COPY_STATUS_READY,
    COPY_TAB_DYNAMICS_ARTICULATION, COPY_TAB_EXPRESSION_TERMS, COPY_TAB_REPEATS_STRUCTURE,
    format_export_requested_feedback, format_symbol_applied_feedback,
};
use crate::views::notation_toolbox_ui::guitar_chord_db::{
    CapoTransposedVoicing, ChordQuality, MAX_CAPO_FRET, PianoChordVoicing, PianoInversion,
    PitchClass, compute_piano_chord_voicing, lookup_guitar_voicing_for_sounding_with_capo,
    lookup_guitar_voicings,
};
use crate::views::notation_toolbox_ui::symbol_palette::{SymbolEntry, lookup_symbol};
use crate::views::studio_theme::ssot::DawThemeId;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ChordInstrumentMode {
    Guitar,
    Piano,
    #[default]
    Both,
}

impl ChordInstrumentMode {
    pub const ALL: [Self; 3] = [Self::Guitar, Self::Piano, Self::Both];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Guitar => COPY_MODE_GUITAR,
            Self::Piano => COPY_MODE_PIANO,
            Self::Both => COPY_MODE_BOTH,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SymbolCategory {
    #[default]
    DynamicsAndArticulation,
    ExpressionTerms,
    RepeatsAndStructure,
}

impl SymbolCategory {
    pub const ALL: [Self; 3] = [
        Self::DynamicsAndArticulation,
        Self::ExpressionTerms,
        Self::RepeatsAndStructure,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::DynamicsAndArticulation => COPY_TAB_DYNAMICS_ARTICULATION,
            Self::ExpressionTerms => COPY_TAB_EXPRESSION_TERMS,
            Self::RepeatsAndStructure => COPY_TAB_REPEATS_STRUCTURE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolId {
    DynamicPp,
    DynamicP,
    DynamicMp,
    DynamicMf,
    DynamicF,
    DynamicFf,
    Crescendo,
    Diminuendo,
    Accent,
    Staccato,
    Tenuto,
    Fermata,
    Cantabile,
    Ritardando,
    Accelerando,
    ATempo,
    Morendo,
    Maestoso,
    Vivace,
    RepeatStart,
    RepeatEnd,
    VoltaFirst,
    VoltaSecond,
    DaCapo,
    DalSegno,
    Coda,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportScope {
    #[default]
    FullScore,
    SinglePart {
        part_id: u32,
        part_label: String,
    },
}

impl ExportScope {
    #[must_use]
    pub fn label_zh(&self) -> &str {
        match self {
            Self::FullScore => COPY_EXPORT_SCOPE_FULL,
            Self::SinglePart { part_label, .. } => part_label.as_str(),
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ExportTemplateKind {
    StaffOnly,
    JianpuOnly,
    #[default]
    DualStaffJianpu,
    LeadSheetWithChords,
}

impl ExportTemplateKind {
    pub const ALL: [Self; 4] = [
        Self::StaffOnly,
        Self::JianpuOnly,
        Self::DualStaffJianpu,
        Self::LeadSheetWithChords,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StaffOnly => COPY_EXPORT_TEMPLATE_STAFF,
            Self::JianpuOnly => COPY_EXPORT_TEMPLATE_JIANPU,
            Self::DualStaffJianpu => COPY_EXPORT_TEMPLATE_DUAL,
            Self::LeadSheetWithChords => COPY_EXPORT_TEMPLATE_LEAD_SHEET,
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ExportPageSize {
    #[default]
    A4,
    Letter,
}

impl ExportPageSize {
    pub const ALL: [Self; 2] = [Self::A4, Self::Letter];

    #[must_use]
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::Letter => "Letter",
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::A4 => COPY_EXPORT_PAPER_A4,
            Self::Letter => COPY_EXPORT_PAPER_LETTER,
        }
    }

    #[must_use]
    pub const fn dimensions_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::Letter => (215.9, 279.4),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportConfig {
    pub scope: ExportScope,
    pub template: ExportTemplateKind,
    pub page_size: ExportPageSize,
    pub include_chord_diagrams: bool,
    pub consolidate_multi_measure_rests: bool,
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            scope: ExportScope::FullScore,
            template: ExportTemplateKind::DualStaffJianpu,
            page_size: ExportPageSize::A4,
            include_chord_diagrams: true,
            consolidate_multi_measure_rests: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPageThumbnail {
    pub page_number: u16,
    pub start_measure: u32,
    pub end_measure: u32,
    pub system_count: u8,
    pub consolidated_rest_measures: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPreviewSummary {
    pub part_label: String,
    pub active_page: u16,
    pub total_pages: u16,
    pub estimated_bytes: usize,
    pub consolidated_rest_measures: u16,
    pub thumbnails: Vec<ExportPageThumbnail>,
}

impl ExportPreviewSummary {
    #[must_use]
    pub fn sample_pages(part_label: &str, page_count: u16, consolidated_rests: u16) -> Self {
        let count = page_count.max(1);
        let mut thumbnails = Vec::with_capacity(usize::from(count));
        for idx in 0..count {
            let page_num = idx + 1;
            let start_measure = u32::from(idx) * 8 + 1;
            let end_measure = start_measure + 7;
            let rests = if idx == 0 { consolidated_rests } else { 0 };
            thumbnails.push(ExportPageThumbnail {
                page_number: page_num,
                start_measure,
                end_measure,
                system_count: 4,
                consolidated_rest_measures: rests,
            });
        }
        Self {
            part_label: part_label.to_string(),
            active_page: 1,
            total_pages: count,
            estimated_bytes: usize::from(count) * 14_800,
            consolidated_rest_measures: consolidated_rests,
            thumbnails,
        }
    }
}

impl Default for ExportPreviewSummary {
    fn default() -> Self {
        Self::sample_pages(COPY_EXPORT_SCOPE_FULL, 4, 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotationToolboxIntent {
    InsertSymbol {
        symbol_id: SymbolId,
        category: SymbolCategory,
    },
    InsertChordDiagram {
        sounding_root: PitchClass,
        quality: ChordQuality,
        capo_fret: u8,
        voicing_index: usize,
        piano_inversion: PianoInversion,
    },
    UpdateExportConfig(ExportConfig),
    SelectPreviewPage(u16),
    RequestSvgExport(ExportConfig),
}

#[must_use]
pub const fn piano_inversion_label_zh(inversion: PianoInversion) -> &'static str {
    match inversion {
        PianoInversion::RootPosition => COPY_INVERSION_ROOT,
        PianoInversion::FirstInversion => COPY_INVERSION_FIRST,
        PianoInversion::SecondInversion => COPY_INVERSION_SECOND,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationToolboxState {
    pub theme_id: DawThemeId,
    pub selected_root: PitchClass,
    pub selected_quality: ChordQuality,
    pub voicing_index: usize,
    pub capo_fret: u8,
    pub piano_inversion: PianoInversion,
    pub chord_mode: ChordInstrumentMode,
    pub active_symbol_category: SymbolCategory,
    pub hovered_symbol_id: Option<SymbolId>,
    pub selected_symbol_id: Option<SymbolId>,
    pub export_config: ExportConfig,
    pub export_preview: ExportPreviewSummary,
    pub available_parts: BTreeMap<u32, String>,
    pub status_feedback: String,
}

impl Default for NotationToolboxState {
    fn default() -> Self {
        let mut available_parts = BTreeMap::new();
        available_parts.insert(1, "主旋律分谱".to_string());
        available_parts.insert(2, "钢琴伴奏分谱".to_string());
        available_parts.insert(3, "民谣吉他分谱".to_string());

        Self {
            theme_id: DawThemeId::Dark,
            selected_root: PitchClass::C,
            selected_quality: ChordQuality::Maj,
            voicing_index: 0,
            capo_fret: 0,
            piano_inversion: PianoInversion::RootPosition,
            chord_mode: ChordInstrumentMode::Both,
            active_symbol_category: SymbolCategory::DynamicsAndArticulation,
            hovered_symbol_id: None,
            selected_symbol_id: None,
            export_config: ExportConfig::default(),
            export_preview: ExportPreviewSummary::default(),
            available_parts,
            status_feedback: COPY_STATUS_READY.to_string(),
        }
    }
}

impl NotationToolboxState {
    #[must_use]
    pub fn full_load_sample(theme_id: DawThemeId) -> Self {
        let mut state = Self {
            theme_id,
            selected_root: PitchClass::D,
            selected_quality: ChordQuality::Maj,
            voicing_index: 0,
            capo_fret: 2,
            piano_inversion: PianoInversion::FirstInversion,
            chord_mode: ChordInstrumentMode::Both,
            active_symbol_category: SymbolCategory::DynamicsAndArticulation,
            hovered_symbol_id: Some(SymbolId::DynamicMf),
            selected_symbol_id: Some(SymbolId::DynamicMf),
            export_config: ExportConfig {
                scope: ExportScope::SinglePart {
                    part_id: 3,
                    part_label: "民谣吉他分谱".to_string(),
                },
                template: ExportTemplateKind::LeadSheetWithChords,
                page_size: ExportPageSize::A4,
                include_chord_diagrams: true,
                consolidate_multi_measure_rests: true,
            },
            export_preview: ExportPreviewSummary::sample_pages("民谣吉他分谱", 8, 6),
            ..Self::default()
        };
        state.status_feedback = COPY_STATUS_READY.to_string();
        state
    }

    #[must_use]
    pub fn active_guitar_voicing(&self) -> CapoTransposedVoicing {
        lookup_guitar_voicing_for_sounding_with_capo(
            self.selected_root,
            self.selected_quality,
            self.capo_fret,
            self.voicing_index,
        )
    }

    #[must_use]
    pub fn active_piano_voicing(&self) -> PianoChordVoicing {
        compute_piano_chord_voicing(
            self.selected_root,
            self.selected_quality,
            self.piano_inversion,
        )
    }

    pub fn set_capo_fret(&mut self, capo_fret: u8) {
        self.capo_fret = capo_fret.min(MAX_CAPO_FRET);
        self.voicing_index = 0;
    }

    pub fn select_chord(&mut self, root: PitchClass, quality: ChordQuality) {
        self.selected_root = root;
        self.selected_quality = quality;
        self.voicing_index = 0;
    }

    pub fn cycle_guitar_voicing(&mut self) {
        let shape_root = self.selected_root.transpose(-(self.capo_fret as i8));
        let count = lookup_guitar_voicings(shape_root, self.selected_quality)
            .len()
            .max(1);
        self.voicing_index = (self.voicing_index + 1) % count;
    }

    pub fn cycle_piano_inversion(&mut self) {
        self.piano_inversion = self.piano_inversion.next();
    }

    pub fn set_chord_mode(&mut self, mode: ChordInstrumentMode) {
        self.chord_mode = mode;
    }

    pub fn set_symbol_category(&mut self, category: SymbolCategory) {
        self.active_symbol_category = category;
        self.hovered_symbol_id = None;
    }

    pub fn set_hovered_symbol(&mut self, symbol_id: Option<SymbolId>) {
        self.hovered_symbol_id = symbol_id;
    }

    #[must_use]
    pub fn hovered_symbol_entry(&self) -> Option<&'static SymbolEntry> {
        self.hovered_symbol_id.and_then(lookup_symbol)
    }

    pub fn click_symbol(&mut self, symbol_id: SymbolId) -> Option<NotationToolboxIntent> {
        let entry = lookup_symbol(symbol_id)?;
        self.selected_symbol_id = Some(symbol_id);
        self.hovered_symbol_id = Some(symbol_id);
        self.status_feedback = format_symbol_applied_feedback(entry.display_name);
        Some(NotationToolboxIntent::InsertSymbol {
            symbol_id: entry.id,
            category: entry.category,
        })
    }

    #[must_use]
    pub fn emit_insert_chord_intent(&self) -> NotationToolboxIntent {
        NotationToolboxIntent::InsertChordDiagram {
            sounding_root: self.selected_root,
            quality: self.selected_quality,
            capo_fret: self.capo_fret,
            voicing_index: self.voicing_index,
            piano_inversion: self.piano_inversion,
        }
    }

    pub fn set_export_scope(&mut self, scope: ExportScope) -> NotationToolboxIntent {
        let part_label = scope.label_zh().to_string();
        let is_part = matches!(scope, ExportScope::SinglePart { .. });
        self.export_config.scope = scope;
        self.export_preview.part_label = part_label;
        if is_part && self.export_config.consolidate_multi_measure_rests {
            self.export_preview.consolidated_rest_measures =
                self.export_preview.consolidated_rest_measures.max(4);
        } else {
            self.export_preview.consolidated_rest_measures = 0;
        }
        NotationToolboxIntent::UpdateExportConfig(self.export_config.clone())
    }

    pub fn set_export_template(&mut self, template: ExportTemplateKind) -> NotationToolboxIntent {
        self.export_config.template = template;
        self.export_config.include_chord_diagrams =
            matches!(template, ExportTemplateKind::LeadSheetWithChords);
        NotationToolboxIntent::UpdateExportConfig(self.export_config.clone())
    }

    pub fn set_export_page_size(&mut self, page_size: ExportPageSize) -> NotationToolboxIntent {
        self.export_config.page_size = page_size;
        NotationToolboxIntent::UpdateExportConfig(self.export_config.clone())
    }

    pub fn select_preview_page(&mut self, page_number: u16) -> NotationToolboxIntent {
        let clamped = page_number.clamp(1, self.export_preview.total_pages.max(1));
        self.export_preview.active_page = clamped;
        NotationToolboxIntent::SelectPreviewPage(clamped)
    }

    pub fn request_svg_export(&mut self) -> NotationToolboxIntent {
        self.status_feedback = format_export_requested_feedback(
            self.export_config.scope.label_zh(),
            self.export_config.template.label_zh(),
        );
        NotationToolboxIntent::RequestSvgExport(self.export_config.clone())
    }
}
