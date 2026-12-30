pub mod glyphs;
pub mod lead_sheet;
pub mod page_setup;
pub mod part_extractor;
pub mod renderer;
pub mod xml_escape;

#[cfg(test)]
mod tests;

use crate::notation_layout::input_contract::{NotationDocument, NotationLayoutError, PartId};
use crate::notation_layout::ir::EngravedScore;
use crate::notation_layout::layout_score_with_config;
pub use page_setup::{Orientation, PageMargins, PageSetup, PageSize};
pub use part_extractor::{ExtractedPart, MultiMeasureRestRun, extract_scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;
pub use xml_escape::{
    SvgValidationError, SvgValidationReport, escape_xml_attr, escape_xml_text,
    validate_well_formed_svg,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TemplateKind {
    StaffOnly,
    JianpuOnly,
    DualStaffJianpu,
    LeadSheetWithChords,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportScope {
    FullScore,
    SinglePart(PartId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordDiagramKind {
    Guitar,
    Piano,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgExportOptions {
    pub template: TemplateKind,
    pub scope: ExportScope,
    pub page_setup: PageSetup,
    pub chord_diagram: ChordDiagramKind,
    pub key_label: String,
    pub tempo_label: String,
    pub subtitle: String,
    pub copyright: String,
    pub tonic_pitch_class: u8,
    pub consolidate_multi_rests: bool,
}

impl Default for SvgExportOptions {
    fn default() -> Self {
        Self {
            template: TemplateKind::StaffOnly,
            scope: ExportScope::FullScore,
            page_setup: PageSetup::default(),
            chord_diagram: ChordDiagramKind::Guitar,
            key_label: "1=C  4/4".to_string(),
            tempo_label: "BPM 120".to_string(),
            subtitle: String::new(),
            copyright: String::new(),
            tonic_pitch_class: 0,
            consolidate_multi_rests: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgPageThumbnailMeta {
    pub page_index: usize,
    pub page_number: usize,
    pub total_pages: usize,
    pub width_mm: f32,
    pub height_mm: f32,
    pub system_count: usize,
    pub measure_range: (u32, u32),
    pub byte_len: usize,
    pub element_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgPageArtifact {
    pub page_index: usize,
    pub svg: String,
    pub thumbnail: SvgPageThumbnailMeta,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgExportBundle {
    pub pages: Vec<SvgPageArtifact>,
    pub total_pages: usize,
    pub part_label: String,
    pub estimated_bytes: usize,
    pub consolidated_rest_groups: usize,
    pub consolidated_rest_bars: u32,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SvgExportError {
    #[error("notation document contains zero parts")]
    EmptyDocument,
    #[error("part {0} was not found in notation document")]
    PartNotFound(PartId),
    #[error("invalid page setup: {reason}")]
    InvalidPageSetup { reason: String },
    #[error("layout failed: {0}")]
    LayoutError(#[from] NotationLayoutError),
    #[error("generated svg failed xml validation: {reason}")]
    XmlValidationError { reason: String },
}

pub fn export_notation_svg(
    doc: &NotationDocument,
    options: &SvgExportOptions,
) -> Result<SvgExportBundle, SvgExportError> {
    options.page_setup.validate()?;
    let extracted = extract_scope(doc, options.scope, options.consolidate_multi_rests)?;
    let layout_cfg = options.page_setup.to_layout_config(options.template);
    let engraved = layout_score_with_config(&extracted.document, &layout_cfg)?;
    renderer::render_score_to_bundle(
        &extracted.document,
        &engraved,
        &extracted.part_label,
        &extracted.rest_runs,
        extracted.consolidated_groups,
        extracted.consolidated_bars,
        options,
    )
}

pub fn export_engraved_svg(
    doc: &NotationDocument,
    score: &EngravedScore,
    options: &SvgExportOptions,
) -> Result<SvgExportBundle, SvgExportError> {
    options.page_setup.validate()?;
    let part_label = match options.scope {
        ExportScope::FullScore => "总谱".to_string(),
        ExportScope::SinglePart(pid) => doc
            .parts
            .get(&pid)
            .map(|p| p.name.clone())
            .ok_or(SvgExportError::PartNotFound(pid))?,
    };
    let empty_runs = BTreeMap::new();
    renderer::render_score_to_bundle(doc, score, &part_label, &empty_runs, 0, 0, options)
}
