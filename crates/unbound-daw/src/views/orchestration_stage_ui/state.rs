use unbound_ui::math::{Rect, Vec2};

use crate::views::orchestration_stage_ui::copy::{
    COPY_FAMILY_BRASS, COPY_FAMILY_PERCUSSION, COPY_FAMILY_STRINGS, COPY_FAMILY_WOODWINDS,
    COPY_LAYOUT_AMERICAN, COPY_LAYOUT_GERMAN, COPY_MIC_AMBIENT_LEFT, COPY_MIC_AMBIENT_RIGHT,
    COPY_MIC_CLOSE, COPY_MIC_DECCA_CENTER, COPY_MIC_DECCA_LEFT, COPY_MIC_DECCA_RIGHT,
    COPY_MIC_OUTRIGGER_LEFT, COPY_MIC_OUTRIGGER_RIGHT, COPY_SECTION_BASS, COPY_SECTION_BASSOON,
    COPY_SECTION_CELLO, COPY_SECTION_CLARINET, COPY_SECTION_FLUTE, COPY_SECTION_HARP,
    COPY_SECTION_HORN, COPY_SECTION_OBOE, COPY_SECTION_PERC, COPY_SECTION_TIMPANI,
    COPY_SECTION_TROMBONE, COPY_SECTION_TRUMPET, COPY_SECTION_TUBA, COPY_SECTION_VIOLA,
    COPY_SECTION_VIOLIN_1, COPY_SECTION_VIOLIN_2,
};
use crate::views::orchestration_stage_ui::geometry::{
    clamp_stage_coords, estimate_early_reflection_ms,
};
use crate::views::orchestration_stage_ui::theme_bridge::OrchestrationStageColors;
use crate::views::studio_theme::palette::Rgba8;

pub const MAX_ORCHESTRAL_STAGE_SECTIONS: usize = 32;
pub const ORCHESTRATION_STAGE_MAX_PRIMITIVES: usize = 950;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StageLayoutMode {
    American,
    German,
}

impl StageLayoutMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::American => COPY_LAYOUT_AMERICAN,
            Self::German => COPY_LAYOUT_GERMAN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionFamilyKind {
    Strings,
    Woodwinds,
    Brass,
    Percussion,
}

impl SectionFamilyKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Strings => COPY_FAMILY_STRINGS,
            Self::Woodwinds => COPY_FAMILY_WOODWINDS,
            Self::Brass => COPY_FAMILY_BRASS,
            Self::Percussion => COPY_FAMILY_PERCUSSION,
        }
    }

    #[must_use]
    pub const fn color(self, colors: &OrchestrationStageColors) -> Rgba8 {
        match self {
            Self::Strings => colors.family_strings,
            Self::Woodwinds => colors.family_woodwinds,
            Self::Brass => colors.family_brass,
            Self::Percussion => colors.family_percussion,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HallMicKind {
    Close,
    DeccaTree,
    Outrigger,
    Ambient,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageSectionNodeVm {
    pub section_id: String,
    pub label_zh: String,
    pub family: SectionFamilyKind,
    pub players: u8,
    pub desks: u8,
    pub stage_x_meters: f32,
    pub stage_y_meters: f32,
    pub early_reflection_ms: f32,
    pub active_level: f32,
    pub warning_level: u8,
    pub muted: bool,
    pub solo: bool,
}

impl StageSectionNodeVm {
    #[must_use]
    pub fn new(
        section_id: &str,
        label_zh: &str,
        family: SectionFamilyKind,
        players: u8,
        stage_x_meters: f32,
        stage_y_meters: f32,
    ) -> Self {
        let (x, y) = clamp_stage_coords(stage_x_meters, stage_y_meters);
        let desks = players.div_ceil(2).max(1);
        Self {
            section_id: section_id.to_owned(),
            label_zh: label_zh.to_owned(),
            family,
            players: players.max(1),
            desks,
            stage_x_meters: x,
            stage_y_meters: y,
            early_reflection_ms: estimate_early_reflection_ms(x, y),
            active_level: 0.0,
            warning_level: 0,
            muted: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MicArrayPlacementVm {
    pub kind: HallMicKind,
    pub label_zh: String,
    pub x_meters: f32,
    pub y_meters: f32,
    pub gain_norm: f32,
    pub peak_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrchestrationStageLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub stage_panel_rect: Rect,
    pub stage_plot_rect: Rect,
    pub footer_rect: Rect,
    pub podium_rect: Rect,
}

impl OrchestrationStageLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(360.0)
        } else {
            960.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(280.0)
        } else {
            540.0
        };
        let pad = 12.0;
        let header_h = 44.0;
        let footer_h = 34.0;
        let gap = 8.0;
        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, (width - pad * 2.0).max(120.0), header_h);
        let footer_y = (height - pad - footer_h).max(header_rect.origin.y + header_h + gap + 80.0);
        let footer_rect = Rect::new(pad, footer_y, (width - pad * 2.0).max(120.0), footer_h);
        let stage_y = header_rect.origin.y + header_h + gap;
        let stage_h = (footer_y - gap - stage_y).max(140.0);
        let stage_panel_rect = Rect::new(pad, stage_y, (width - pad * 2.0).max(120.0), stage_h);
        let plot_pad_x = 28.0;
        let plot_pad_top = 24.0;
        let plot_pad_bottom = 36.0;
        let stage_plot_rect = Rect::new(
            stage_panel_rect.origin.x + plot_pad_x,
            stage_panel_rect.origin.y + plot_pad_top,
            (stage_panel_rect.size.x - plot_pad_x * 2.0).max(100.0),
            (stage_panel_rect.size.y - plot_pad_top - plot_pad_bottom).max(80.0),
        );
        let podium_w = 56.0;
        let podium_h = 18.0;
        let podium_rect = Rect::new(
            stage_plot_rect.origin.x + (stage_plot_rect.size.x - podium_w) * 0.5,
            stage_plot_rect.origin.y + stage_plot_rect.size.y + 8.0,
            podium_w,
            podium_h,
        );
        Self {
            root_rect,
            header_rect,
            stage_panel_rect,
            stage_plot_rect,
            footer_rect,
            podium_rect,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrchestrationStageUiState {
    pub layout_mode: StageLayoutMode,
    pub show_mic_array: bool,
    pub show_reflection_rays: bool,
    pub selected_section_id: Option<String>,
    pub dragging_section_id: Option<String>,
    pub sections: Vec<StageSectionNodeVm>,
    pub mic_nodes: Vec<MicArrayPlacementVm>,
}

impl Default for OrchestrationStageUiState {
    fn default() -> Self {
        Self::symphonic_default(StageLayoutMode::American)
    }
}

impl OrchestrationStageUiState {
    #[must_use]
    pub fn symphonic_default(layout_mode: StageLayoutMode) -> Self {
        let mut sections = vec![
            StageSectionNodeVm::new(
                "vln1",
                COPY_SECTION_VIOLIN_1,
                SectionFamilyKind::Strings,
                14,
                -5.8,
                2.4,
            ),
            StageSectionNodeVm::new(
                "vln2",
                COPY_SECTION_VIOLIN_2,
                SectionFamilyKind::Strings,
                12,
                -2.6,
                4.0,
            ),
            StageSectionNodeVm::new(
                "vla",
                COPY_SECTION_VIOLA,
                SectionFamilyKind::Strings,
                10,
                2.4,
                4.0,
            ),
            StageSectionNodeVm::new(
                "vc",
                COPY_SECTION_CELLO,
                SectionFamilyKind::Strings,
                8,
                5.4,
                2.4,
            ),
            StageSectionNodeVm::new(
                "cb",
                COPY_SECTION_BASS,
                SectionFamilyKind::Strings,
                6,
                7.2,
                6.2,
            ),
            StageSectionNodeVm::new(
                "harp",
                COPY_SECTION_HARP,
                SectionFamilyKind::Strings,
                2,
                -7.8,
                6.0,
            ),
            StageSectionNodeVm::new(
                "fl",
                COPY_SECTION_FLUTE,
                SectionFamilyKind::Woodwinds,
                3,
                -2.0,
                7.2,
            ),
            StageSectionNodeVm::new(
                "ob",
                COPY_SECTION_OBOE,
                SectionFamilyKind::Woodwinds,
                3,
                2.0,
                7.2,
            ),
            StageSectionNodeVm::new(
                "cl",
                COPY_SECTION_CLARINET,
                SectionFamilyKind::Woodwinds,
                3,
                -2.8,
                8.8,
            ),
            StageSectionNodeVm::new(
                "bsn",
                COPY_SECTION_BASSOON,
                SectionFamilyKind::Woodwinds,
                3,
                2.8,
                8.8,
            ),
            StageSectionNodeVm::new(
                "hn",
                COPY_SECTION_HORN,
                SectionFamilyKind::Brass,
                4,
                -5.6,
                10.0,
            ),
            StageSectionNodeVm::new(
                "tpt",
                COPY_SECTION_TRUMPET,
                SectionFamilyKind::Brass,
                3,
                2.4,
                10.8,
            ),
            StageSectionNodeVm::new(
                "tbn",
                COPY_SECTION_TROMBONE,
                SectionFamilyKind::Brass,
                3,
                5.2,
                10.8,
            ),
            StageSectionNodeVm::new(
                "tba",
                COPY_SECTION_TUBA,
                SectionFamilyKind::Brass,
                1,
                7.2,
                10.8,
            ),
            StageSectionNodeVm::new(
                "timp",
                COPY_SECTION_TIMPANI,
                SectionFamilyKind::Percussion,
                2,
                -1.6,
                12.2,
            ),
            StageSectionNodeVm::new(
                "perc",
                COPY_SECTION_PERC,
                SectionFamilyKind::Percussion,
                4,
                3.6,
                12.4,
            ),
        ];
        if layout_mode == StageLayoutMode::German {
            swap_american_german_coordinates(&mut sections);
        }
        let mic_nodes = default_hall_mic_nodes();
        Self {
            layout_mode,
            show_mic_array: true,
            show_reflection_rays: true,
            selected_section_id: Some("vln1".to_owned()),
            dragging_section_id: None,
            sections,
            mic_nodes,
        }
    }

    #[must_use]
    pub fn full_load_32() -> Self {
        let mut state = Self::symphonic_default(StageLayoutMode::American);
        let mut extra = 1usize;
        while state.sections.len() < MAX_ORCHESTRAL_STAGE_SECTIONS {
            let col = ((extra - 1) % 8) as f32;
            let row = ((extra - 1) / 8) as f32;
            let x = -8.4 + col * 2.4;
            let y = 5.2 + row * 2.6;
            let family = match extra % 4 {
                0 => SectionFamilyKind::Strings,
                1 => SectionFamilyKind::Woodwinds,
                2 => SectionFamilyKind::Brass,
                _ => SectionFamilyKind::Percussion,
            };
            let id = format!("ext_{extra}");
            let label = format!("扩编声部{extra}");
            state
                .sections
                .push(StageSectionNodeVm::new(&id, &label, family, 4, x, y));
            extra += 1;
        }
        state
    }

    #[must_use]
    pub fn selected_section(&self) -> Option<&StageSectionNodeVm> {
        let selected = self.selected_section_id.as_deref()?;
        self.sections.iter().find(|s| s.section_id == selected)
    }

    pub fn set_layout_mode(&mut self, mode: StageLayoutMode) {
        if self.layout_mode == mode {
            return;
        }
        swap_american_german_coordinates(&mut self.sections);
        self.layout_mode = mode;
    }
}

fn swap_american_german_coordinates(sections: &mut [StageSectionNodeVm]) {
    let mut vln2_idx = None;
    let mut vc_idx = None;
    for (idx, section) in sections.iter().enumerate() {
        if section.section_id == "vln2" {
            vln2_idx = Some(idx);
        } else if section.section_id == "vc" {
            vc_idx = Some(idx);
        }
    }
    if let (Some(i), Some(j)) = (vln2_idx, vc_idx) {
        let ax = -sections[i].stage_x_meters;
        let ay = sections[i].stage_y_meters;
        let bx = -sections[j].stage_x_meters;
        let by = sections[j].stage_y_meters;
        sections[i].stage_x_meters = ax;
        sections[i].stage_y_meters = ay;
        sections[i].early_reflection_ms = estimate_early_reflection_ms(ax, ay);
        sections[j].stage_x_meters = bx;
        sections[j].stage_y_meters = by;
        sections[j].early_reflection_ms = estimate_early_reflection_ms(bx, by);
    }
}

#[must_use]
pub fn default_hall_mic_nodes() -> Vec<MicArrayPlacementVm> {
    vec![
        MicArrayPlacementVm {
            kind: HallMicKind::Close,
            label_zh: COPY_MIC_CLOSE.to_owned(),
            x_meters: 0.0,
            y_meters: 5.5,
            gain_norm: 0.55,
            peak_db: -18.0,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::DeccaTree,
            label_zh: COPY_MIC_DECCA_LEFT.to_owned(),
            x_meters: -1.4,
            y_meters: 1.0,
            gain_norm: 0.80,
            peak_db: -12.4,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::DeccaTree,
            label_zh: COPY_MIC_DECCA_CENTER.to_owned(),
            x_meters: 0.0,
            y_meters: 0.4,
            gain_norm: 0.72,
            peak_db: -13.1,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::DeccaTree,
            label_zh: COPY_MIC_DECCA_RIGHT.to_owned(),
            x_meters: 1.4,
            y_meters: 1.0,
            gain_norm: 0.80,
            peak_db: -12.6,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::Outrigger,
            label_zh: COPY_MIC_OUTRIGGER_LEFT.to_owned(),
            x_meters: -4.8,
            y_meters: 0.8,
            gain_norm: 0.62,
            peak_db: -16.2,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::Outrigger,
            label_zh: COPY_MIC_OUTRIGGER_RIGHT.to_owned(),
            x_meters: 4.8,
            y_meters: 0.8,
            gain_norm: 0.62,
            peak_db: -16.0,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::Ambient,
            label_zh: COPY_MIC_AMBIENT_LEFT.to_owned(),
            x_meters: -3.6,
            y_meters: 0.1,
            gain_norm: 0.48,
            peak_db: -21.5,
        },
        MicArrayPlacementVm {
            kind: HallMicKind::Ambient,
            label_zh: COPY_MIC_AMBIENT_RIGHT.to_owned(),
            x_meters: 3.6,
            y_meters: 0.1,
            gain_norm: 0.48,
            peak_db: -21.8,
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrchestrationStageAction {
    SelectSection(String),
    MoveSection {
        section_id: String,
        stage_x_meters: f32,
        stage_y_meters: f32,
    },
    SwitchLayout(StageLayoutMode),
    ToggleMicArray(bool),
    ToggleReflectionRays(bool),
    BeginDrag(String),
    EndDrag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrchestrationStageRenderStats {
    pub chrome_primitives: usize,
    pub stage_primitives: usize,
    pub mic_primitives: usize,
    pub reflection_primitives: usize,
    pub legend_primitives: usize,
    pub total_primitives: usize,
}

pub fn apply_stage_action(state: &mut OrchestrationStageUiState, action: OrchestrationStageAction) {
    match action {
        OrchestrationStageAction::SelectSection(section_id) => {
            if state.sections.iter().any(|s| s.section_id == section_id) {
                state.selected_section_id = Some(section_id);
            }
        }
        OrchestrationStageAction::MoveSection {
            section_id,
            stage_x_meters,
            stage_y_meters,
        } => {
            let (x, y) = clamp_stage_coords(stage_x_meters, stage_y_meters);
            if let Some(section) = state
                .sections
                .iter_mut()
                .find(|s| s.section_id == section_id)
            {
                section.stage_x_meters = x;
                section.stage_y_meters = y;
                section.early_reflection_ms = estimate_early_reflection_ms(x, y);
            }
        }
        OrchestrationStageAction::SwitchLayout(mode) => {
            state.set_layout_mode(mode);
        }
        OrchestrationStageAction::ToggleMicArray(visible) => {
            state.show_mic_array = visible;
        }
        OrchestrationStageAction::ToggleReflectionRays(visible) => {
            state.show_reflection_rays = visible;
        }
        OrchestrationStageAction::BeginDrag(section_id) => {
            if state.sections.iter().any(|s| s.section_id == section_id) {
                state.selected_section_id = Some(section_id.clone());
                state.dragging_section_id = Some(section_id);
            }
        }
        OrchestrationStageAction::EndDrag => {
            state.dragging_section_id = None;
        }
    }
}
