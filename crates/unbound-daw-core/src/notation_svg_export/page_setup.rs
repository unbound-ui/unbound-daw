use crate::notation_layout::input_contract::{LayoutConfig, LayoutMode};
use crate::notation_layout::metrics::MM_PER_STAFF_SPACE;
use crate::notation_svg_export::{SvgExportError, TemplateKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageSize {
    A4,
    Letter,
}

impl PageSize {
    pub fn dimensions_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::Letter => (215.9, 279.4),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageMargins {
    pub left_mm: f32,
    pub right_mm: f32,
    pub top_mm: f32,
    pub bottom_mm: f32,
}

impl Default for PageMargins {
    fn default() -> Self {
        Self {
            left_mm: 15.0,
            right_mm: 15.0,
            top_mm: 15.0,
            bottom_mm: 15.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageSetup {
    pub size: PageSize,
    pub orientation: Orientation,
    pub margins: PageMargins,
    pub header_height_mm: f32,
    pub footer_height_mm: f32,
    pub first_page_title_height_mm: f32,
}

impl Default for PageSetup {
    fn default() -> Self {
        Self {
            size: PageSize::A4,
            orientation: Orientation::Portrait,
            margins: PageMargins::default(),
            header_height_mm: 10.0,
            footer_height_mm: 10.0,
            first_page_title_height_mm: 24.0,
        }
    }
}

impl PageSetup {
    pub fn a4_portrait() -> Self {
        Self::default()
    }

    pub fn a4_landscape() -> Self {
        Self {
            orientation: Orientation::Landscape,
            ..Self::default()
        }
    }

    pub fn letter_portrait() -> Self {
        Self {
            size: PageSize::Letter,
            ..Self::default()
        }
    }

    pub fn letter_landscape() -> Self {
        Self {
            size: PageSize::Letter,
            orientation: Orientation::Landscape,
            ..Self::default()
        }
    }

    pub fn width_mm(&self) -> f32 {
        let (w, h) = self.size.dimensions_mm();
        match self.orientation {
            Orientation::Portrait => w,
            Orientation::Landscape => h,
        }
    }

    pub fn height_mm(&self) -> f32 {
        let (w, h) = self.size.dimensions_mm();
        match self.orientation {
            Orientation::Portrait => h,
            Orientation::Landscape => w,
        }
    }

    pub fn safe_rect_mm(&self) -> (f32, f32, f32, f32) {
        let x = self.margins.left_mm;
        let y = self.margins.top_mm;
        let w = (self.width_mm() - self.margins.left_mm - self.margins.right_mm).max(0.0);
        let h = (self.height_mm() - self.margins.top_mm - self.margins.bottom_mm).max(0.0);
        (x, y, w, h)
    }

    pub fn validate(&self) -> Result<(), SvgExportError> {
        let (_, _, w, h) = self.safe_rect_mm();
        if self.margins.left_mm < 0.0
            || self.margins.right_mm < 0.0
            || self.margins.top_mm < 0.0
            || self.margins.bottom_mm < 0.0
        {
            return Err(SvgExportError::InvalidPageSetup {
                reason: "page margins must be non-negative".to_string(),
            });
        }
        if w < 40.0 || h < 60.0 {
            return Err(SvgExportError::InvalidPageSetup {
                reason: "usable page content area is too small".to_string(),
            });
        }
        Ok(())
    }

    pub fn to_layout_config(&self, template: TemplateKind) -> LayoutConfig {
        let page_width_sp = self.width_mm() / MM_PER_STAFF_SPACE;
        let page_height_sp = self.height_mm() / MM_PER_STAFF_SPACE;
        let margin_left_sp = self.margins.left_mm / MM_PER_STAFF_SPACE;
        let margin_right_sp = self.margins.right_mm / MM_PER_STAFF_SPACE;
        let top_reserve_mm =
            self.margins.top_mm + self.first_page_title_height_mm + self.header_height_mm;
        let bottom_reserve_mm = self.margins.bottom_mm + self.footer_height_mm;
        let system_gap_sp = match template {
            TemplateKind::StaffOnly => 10.0,
            TemplateKind::JianpuOnly => 8.5,
            TemplateKind::DualStaffJianpu => 15.5,
            TemplateKind::LeadSheetWithChords => 18.0,
        };
        LayoutConfig {
            mode: LayoutMode::Page,
            page_width_sp,
            page_height_sp,
            margin_left_sp,
            margin_right_sp,
            margin_top_sp: top_reserve_mm / MM_PER_STAFF_SPACE,
            margin_bottom_sp: bottom_reserve_mm / MM_PER_STAFF_SPACE,
            staff_distance_sp: 7.0,
            system_gap_sp,
            first_system_indent_sp: 4.0,
            gourlay_scale: 1.55,
            gourlay_base_offset: 1.35,
            min_duration_quarters: 0.25,
            last_system_justify_threshold: 0.60,
            max_beam_slope: 0.25,
            min_stem_length_sp: 2.5,
        }
    }
}
