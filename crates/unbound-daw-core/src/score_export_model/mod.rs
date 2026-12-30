use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const SCORE_EXPORT_MODEL_KEY: &str = "score_export_model_v1";
pub const SCORE_EXPORT_MODEL_VERSION: u32 = 1;
pub const MIN_STAFF_SPACE_MM: f32 = 0.8;
pub const MAX_STAFF_SPACE_MM: f32 = 3.5;
pub const MIN_TEMPO_BPM: u16 = 20;
pub const MAX_TEMPO_BPM: u16 = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScorePaperSize {
    A4,
    A3,
    UsLetter,
    Tabloid,
    B4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreOrientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreExportFormat {
    MusicXml40,
    Pdf14Vector,
    SvgMultiPage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScorePageMarginsMm {
    pub top_mm: f32,
    pub bottom_mm: f32,
    pub left_mm: f32,
    pub right_mm: f32,
    pub binding_gutter_mm: f32,
}

impl ScorePageMarginsMm {
    pub fn has_negative_or_non_finite(&self) -> bool {
        let values = [
            self.top_mm,
            self.bottom_mm,
            self.left_mm,
            self.right_mm,
            self.binding_gutter_mm,
        ];
        values.iter().any(|value| !value.is_finite() || *value < 0.0)
    }

    pub fn horizontal_total_mm(&self) -> f32 {
        self.left_mm + self.right_mm + self.binding_gutter_mm
    }

    pub fn vertical_total_mm(&self) -> f32 {
        self.top_mm + self.bottom_mm
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreMetadata {
    pub title: String,
    pub subtitle: String,
    pub composer: String,
    pub arranger: String,
    pub copyright: String,
    pub tempo_label: String,
    pub quarter_bpm: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScorePartSpec {
    pub part_id: String,
    pub display_name: String,
    pub short_name: String,
    pub clef: ScoreClefKind,
    pub transpose_semitones: i8,
    pub midi_channel: u8,
    pub include_in_full_score: bool,
    pub include_in_part_batch: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreExportOptions {
    pub version: u32,
    pub paper_size: ScorePaperSize,
    pub orientation: ScoreOrientation,
    pub format: ScoreExportFormat,
    pub staff_space_mm: f32,
    pub margins: ScorePageMarginsMm,
    pub show_measure_numbers: bool,
    pub hide_empty_staves: bool,
    pub embed_part_names_every_system: bool,
    pub dpi_hint: u16,
    pub metadata: ScoreMetadata,
    pub parts: Vec<ScorePartSpec>,
    pub extra_options: BTreeMap<String, String>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScoreExportModelError {
    #[error("页面边距无效，必须大于或等于零且不超出纸张尺寸")]
    InvalidMargins,
    #[error("五线谱线距无效，允许范围为 0.8 毫米至 3.5 毫米")]
    InvalidStaffSpace,
    #[error("声部列表为空，无法生成导出配置")]
    EmptyPartList,
    #[error("存在重复的声部标识：{0}")]
    DuplicatePartId(String),
    #[error("曲速参数超出范围，允许范围为 20 至 320 BPM")]
    InvalidTempoBpm,
    #[error("导出配置序列化失败：{0}")]
    SerializationFailed(String),
}

impl ScoreExportOptions {
    pub fn default_a4_portrait() -> Self {
        Self {
            version: SCORE_EXPORT_MODEL_VERSION,
            paper_size: ScorePaperSize::A4,
            orientation: ScoreOrientation::Portrait,
            format: ScoreExportFormat::Pdf14Vector,
            staff_space_mm: 1.75,
            margins: ScorePageMarginsMm {
                top_mm: 16.0,
                bottom_mm: 16.0,
                left_mm: 18.0,
                right_mm: 14.0,
                binding_gutter_mm: 4.0,
            },
            show_measure_numbers: true,
            hide_empty_staves: false,
            embed_part_names_every_system: true,
            dpi_hint: 300,
            metadata: ScoreMetadata {
                title: String::from("未命名总谱"),
                subtitle: String::new(),
                composer: String::new(),
                arranger: String::new(),
                copyright: String::new(),
                tempo_label: String::from("中板"),
                quarter_bpm: 120,
            },
            parts: Vec::new(),
            extra_options: BTreeMap::new(),
        }
    }

    pub fn page_dimensions_mm(&self) -> (f32, f32) {
        let (w, h) = match self.paper_size {
            ScorePaperSize::A4 => (210.0, 297.0),
            ScorePaperSize::A3 => (297.0, 420.0),
            ScorePaperSize::UsLetter => (215.9, 279.4),
            ScorePaperSize::Tabloid => (279.4, 431.8),
            ScorePaperSize::B4 => (250.0, 353.0),
        };
        match self.orientation {
            ScoreOrientation::Portrait => (w, h),
            ScoreOrientation::Landscape => (h, w),
        }
    }

    pub fn printable_area_mm(&self) -> (f32, f32) {
        let (page_w, page_h) = self.page_dimensions_mm();
        (
            page_w - self.margins.horizontal_total_mm(),
            page_h - self.margins.vertical_total_mm(),
        )
    }

    pub fn validate(&self) -> Result<(), ScoreExportModelError> {
        if !self.staff_space_mm.is_finite()
            || !(MIN_STAFF_SPACE_MM..=MAX_STAFF_SPACE_MM).contains(&self.staff_space_mm)
        {
            return Err(ScoreExportModelError::InvalidStaffSpace);
        }

        let (page_w, page_h) = self.page_dimensions_mm();
        let horizontal = self.margins.horizontal_total_mm();
        let vertical = self.margins.vertical_total_mm();
        if self.margins.has_negative_or_non_finite()
            || !horizontal.is_finite()
            || !vertical.is_finite()
            || horizontal >= page_w
            || vertical >= page_h
        {
            return Err(ScoreExportModelError::InvalidMargins);
        }

        if !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&self.metadata.quarter_bpm) {
            return Err(ScoreExportModelError::InvalidTempoBpm);
        }

        if self.parts.is_empty() {
            return Err(ScoreExportModelError::EmptyPartList);
        }

        let mut seen_part_ids = BTreeSet::new();
        for part in &self.parts {
            if !seen_part_ids.insert(part.part_id.as_str()) {
                return Err(ScoreExportModelError::DuplicatePartId(part.part_id.clone()));
            }
        }

        Ok(())
    }

    pub fn to_extra_fields_json(&self) -> Result<String, ScoreExportModelError> {
        serde_json::to_string(self)
            .map_err(|err| ScoreExportModelError::SerializationFailed(err.to_string()))
    }

    pub fn from_extra_fields_json(raw: &str) -> Result<Self, ScoreExportModelError> {
        serde_json::from_str(raw)
            .map_err(|err| ScoreExportModelError::SerializationFailed(err.to_string()))
    }
}

#[cfg(test)]
mod tests;
