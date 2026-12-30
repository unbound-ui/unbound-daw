use crate::views::orchestral_stage_ui::geometry::{
    STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS,
    compute_early_reflection_ms,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageLayoutMode {
    #[default]
    American,
    German,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageSectionNodeVm {
    pub section_id: String,
    pub label_zh: String,
    pub family_index: u8,
    pub players: u8,
    pub stage_x_meters: f32,
    pub stage_y_meters: f32,
    pub early_reflection_ms: f32,
    pub warning_level: u8,
    pub active_level: f32,
}

impl StageSectionNodeVm {
    #[must_use]
    pub fn new(
        section_id: impl Into<String>,
        label_zh: impl Into<String>,
        family_index: u8,
        players: u8,
        pos_meters: [f32; 2],
        warning_level: u8,
        active_level: f32,
    ) -> Self {
        let clamped_x = clamp_stage_x(pos_meters[0]);
        let clamped_y = clamp_stage_y(pos_meters[1]);
        let clamped_active = if active_level.is_finite() {
            active_level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            section_id: section_id.into(),
            label_zh: label_zh.into(),
            family_index,
            players,
            stage_x_meters: clamped_x,
            stage_y_meters: clamped_y,
            early_reflection_ms: compute_early_reflection_ms(clamped_x, clamped_y),
            warning_level,
            active_level: clamped_active,
        }
    }

    pub fn set_position(&mut self, stage_x_meters: f32, stage_y_meters: f32) {
        self.stage_x_meters = clamp_stage_x(stage_x_meters);
        self.stage_y_meters = clamp_stage_y(stage_y_meters);
        self.early_reflection_ms =
            compute_early_reflection_ms(self.stage_x_meters, self.stage_y_meters);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrchestralStageUiState {
    pub layout_mode: StageLayoutMode,
    pub show_mic_array: bool,
    pub show_reflection_rays: bool,
    pub selected_section_id: Option<String>,
    pub dragging_section_id: Option<String>,
    pub sections: Vec<StageSectionNodeVm>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrchestralStageAction {
    SelectSection(String),
    MoveSection {
        section_id: String,
        stage_x_meters: f32,
        stage_y_meters: f32,
    },
    SwitchLayout(StageLayoutMode),
    ToggleMicArray(bool),
    ToggleReflectionRays(bool),
}

impl Default for OrchestralStageUiState {
    fn default() -> Self {
        Self::symphonic_default()
    }
}

impl OrchestralStageUiState {
    #[must_use]
    pub fn symphonic_default() -> Self {
        let sections = vec![
            StageSectionNodeVm::new("vln1", "第一小提琴", 0, 16, [-5.8, 2.2], 0, 0.72),
            StageSectionNodeVm::new("vln2", "第二小提琴", 0, 14, [-3.4, 4.4], 0, 0.64),
            StageSectionNodeVm::new("vla", "中提琴", 0, 12, [0.4, 4.6], 0, 0.58),
            StageSectionNodeVm::new("vc", "大提琴", 0, 10, [4.2, 3.0], 0, 0.68),
            StageSectionNodeVm::new("cb", "低音提琴", 0, 8, [6.8, 5.2], 0, 0.52),
            StageSectionNodeVm::new("fl", "长笛", 1, 3, [-2.4, 7.2], 0, 0.48),
            StageSectionNodeVm::new("ob", "双簧管", 1, 3, [2.0, 7.2], 0, 0.44),
            StageSectionNodeVm::new("cl", "单簧管", 1, 3, [-2.4, 9.0], 0, 0.42),
            StageSectionNodeVm::new("bsn", "巴松管", 1, 3, [2.0, 9.0], 0, 0.40),
            StageSectionNodeVm::new("hn", "圆号", 2, 6, [-5.2, 10.6], 1, 0.76),
            StageSectionNodeVm::new("tpt", "小号", 2, 4, [0.2, 11.4], 0, 0.62),
            StageSectionNodeVm::new("tbn", "长号", 2, 3, [3.8, 11.2], 0, 0.55),
            StageSectionNodeVm::new("tba", "大号", 2, 1, [6.4, 11.4], 0, 0.46),
            StageSectionNodeVm::new("timp", "定音鼓", 3, 1, [-1.6, 12.8], 0, 0.54),
            StageSectionNodeVm::new("perc", "打击乐", 3, 4, [2.8, 12.8], 0, 0.49),
            StageSectionNodeVm::new("harp", "竖琴", 4, 2, [-7.8, 6.4], 0, 0.36),
        ];
        Self {
            layout_mode: StageLayoutMode::American,
            show_mic_array: true,
            show_reflection_rays: true,
            selected_section_id: Some("vln1".to_string()),
            dragging_section_id: None,
            sections,
        }
    }

    #[must_use]
    pub fn full_32_sections() -> Self {
        let mut state = Self::symphonic_default();
        let extra = [
            ("picc", "短笛", 1, 1, -4.0, 7.6, 0, 0.35),
            ("eh", "英国管", 1, 1, 3.8, 7.6, 0, 0.32),
            ("bcl", "低音单簧管", 1, 1, -4.0, 9.2, 0, 0.34),
            ("cbsn", "低音巴松", 1, 1, 3.8, 9.2, 0, 0.31),
            ("cel", "钢片琴", 4, 1, -7.6, 8.6, 0, 0.28),
            ("pno", "音乐会钢琴", 4, 1, -7.2, 4.2, 0, 0.50),
            ("cimb", "低音长号", 2, 1, 5.2, 11.6, 0, 0.42),
            ("tubebells", "管钟", 3, 1, 5.4, 12.8, 0, 0.33),
            ("snare", "小军鼓", 3, 1, -4.2, 12.6, 0, 0.40),
            ("cym", "交响钹", 3, 1, 0.4, 13.1, 1, 0.65),
            ("sop", "女高音合唱", 5, 16, -6.4, 13.5, 0, 0.58),
            ("alto", "女低音合唱", 5, 16, -2.2, 13.5, 0, 0.54),
            ("ten", "男高音合唱", 5, 14, 2.2, 13.5, 0, 0.56),
            ("bass", "男低音合唱", 5, 14, 6.4, 13.5, 0, 0.52),
            ("solo_vln", "独奏小提琴", 6, 1, -2.2, 1.4, 0, 0.85),
            ("solo_vc", "独奏大提琴", 6, 1, 2.2, 1.4, 2, 0.88),
        ];
        for (id, label, fam, players, x, y, warn, lvl) in extra {
            state.sections.push(StageSectionNodeVm::new(
                id,
                label,
                fam,
                players,
                [x, y],
                warn,
                lvl,
            ));
        }
        state
    }

    #[must_use]
    pub fn selected_section(&self) -> Option<&StageSectionNodeVm> {
        let target = self.selected_section_id.as_deref()?;
        self.sections.iter().find(|s| s.section_id == target)
    }

    #[must_use]
    pub fn total_players(&self) -> usize {
        self.sections.iter().map(|s| usize::from(s.players)).sum()
    }

    pub fn apply_action(&mut self, action: OrchestralStageAction) {
        match action {
            OrchestralStageAction::SelectSection(section_id) => {
                if self.sections.iter().any(|s| s.section_id == section_id) {
                    self.selected_section_id = Some(section_id);
                }
            }
            OrchestralStageAction::MoveSection {
                section_id,
                stage_x_meters,
                stage_y_meters,
            } => {
                if let Some(sec) = self
                    .sections
                    .iter_mut()
                    .find(|s| s.section_id == section_id)
                {
                    sec.set_position(stage_x_meters, stage_y_meters);
                    self.selected_section_id = Some(section_id);
                }
            }
            OrchestralStageAction::SwitchLayout(mode) => {
                self.switch_layout(mode);
            }
            OrchestralStageAction::ToggleMicArray(enabled) => {
                self.show_mic_array = enabled;
            }
            OrchestralStageAction::ToggleReflectionRays(enabled) => {
                self.show_reflection_rays = enabled;
            }
        }
    }

    pub fn switch_layout(&mut self, target_mode: StageLayoutMode) {
        if self.layout_mode == target_mode {
            return;
        }
        self.layout_mode = target_mode;
        for section in &mut self.sections {
            match section.section_id.as_str() {
                "vln2" | "vc" | "cb" => {
                    let mirrored_x = -section.stage_x_meters;
                    section.set_position(mirrored_x, section.stage_y_meters);
                }
                _ => {}
            }
        }
    }
}

#[must_use]
pub fn clamp_stage_x(x_meters: f32) -> f32 {
    if x_meters.is_finite() {
        x_meters.clamp(STAGE_X_MIN_METERS, STAGE_X_MAX_METERS)
    } else {
        0.0
    }
}

#[must_use]
pub fn clamp_stage_y(y_meters: f32) -> f32 {
    if y_meters.is_finite() {
        y_meters.clamp(STAGE_Y_MIN_METERS, STAGE_Y_MAX_METERS)
    } else {
        0.0
    }
}
