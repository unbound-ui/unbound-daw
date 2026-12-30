use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, AbSlot, AcousticDrumStudioState, DrumPieceId,
};
use unbound_daw_core::acoustic_drum_planner::{ACDRUM_PRESET_COUNT, commercial_acdrum_presets};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    apply_commercial_preset_by_index_to_studio, preset_index_by_id,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::acoustic_drum_studio_bridge::{
    feed_telemetry_to_stage, sync_views_from_studio_state,
};
use crate::views::acoustic_drum_bleed_console_ui::{
    ACDRUM_W4_W5_COMBINED_BUDGET, ACDRUM_W5_MAX_PRIMITIVES, AcousticDrumConsoleRenderReport,
    AcousticDrumConsoleViewState, KEY_ACDRUM_CONSOLE_CANVAS, render_acoustic_drum_console,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    ACDRUM_STAGE_TOTAL_BUDGET, AcousticDrumStageViewState, KEY_ACDRUM_STAGE_CANVAS,
};
use crate::views::acoustic_drum_kit_stage_ui::{
    AcousticDrumStageRenderReport, render_acoustic_drum_stage,
};
use crate::views::studio_theme::DawThemeId;
use unbound_daw_dsp::acoustic_drum_kit_dsp::AcousticDrumMeterSnapshot;

const fn studio_key(name: &str) -> u64 {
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

pub const KEY_ACOUSTIC_DRUM_STUDIO_ROOT: u64 = studio_key("daw_acoustic_drum_studio_root");
pub const KEY_ACOUSTIC_DRUM_STUDIO_HEADER: u64 = studio_key("daw_acoustic_drum_studio_header");
pub const KEY_ACOUSTIC_DRUM_STUDIO_BODY: u64 = studio_key("daw_acoustic_drum_studio_body");

pub const ACOUSTIC_DRUM_STUDIO_TARGET_BUDGET: usize = ACDRUM_W4_W5_COMBINED_BUDGET;
pub const ACOUSTIC_DRUM_STUDIO_HARD_CEILING: usize = 2400;

pub const COPY_STUDIO_TITLE_ZH: &str = "原声鼓腔与串音工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "多鼓件舞台建模 · 八路话筒串音矩阵 · 鼓腔材质与房间声学";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "原声鼓腔与串音工作室主工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "原声鼓棚状态与图元预算顶栏";

const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDrumStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub stage_size: Vec2,
    pub console_size: Vec2,
}

impl AcousticDrumStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1600.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(820.0)
        } else {
            960.0
        };
        let body_h = (height - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(600.0);
        let stage_h = (body_h * 0.56).round().max(340.0);
        let console_h = (body_h - stage_h).max(260.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(width, STUDIO_HEADER_HEIGHT_PX),
            stage_size: Vec2::new(width, stage_h),
            console_size: Vec2::new(width, console_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumStudioRenderStats {
    pub header_primitives: usize,
    pub stage_report: AcousticDrumStageRenderReport,
    pub console_report: AcousticDrumConsoleRenderReport,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct AcousticDrumStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: AcousticDrumStudioState,
    pub stage_state: AcousticDrumStageViewState,
    pub console_state: AcousticDrumConsoleViewState,
}

impl Default for AcousticDrumStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl AcousticDrumStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut studio_state = AcousticDrumStudioState::default();
        let _ = apply_commercial_preset_by_index_to_studio(&mut studio_state, 0);
        studio_state.selected_piece = DrumPieceId::Snare;

        let mut stage_state = AcousticDrumStageViewState::full_load_showcase();
        let mut console_state = AcousticDrumConsoleViewState::full_load_showcase();
        sync_views_from_studio_state(
            &studio_state,
            &mut stage_state,
            &mut console_state,
            48_000.0,
        );

        let mut snap = AcousticDrumMeterSnapshot {
            piece_levels: [0.84, 0.92, 0.46, 0.35, 0.28, 0.42, 0.30, 0.24],
            mic_peaks: [0.86, 0.94, 0.52, 0.40, 0.34, 0.45, 0.78, 0.66],
            bleed_energy_matrix: stage_state.bleed_matrix,
            snare_sympathetic_level: 0.64,
            output_peak_l: 0.81,
            output_peak_r: 0.79,
            active_voices: 5,
        };
        for p in 0..ACDRUM_PIECE_COUNT {
            for b in 0..ACDRUM_MIC_BUS_COUNT {
                snap.bleed_energy_matrix[p][b] = stage_state.bleed_matrix[p][b];
            }
        }
        feed_telemetry_to_stage(&snap, &mut stage_state);
        stage_state.theme_id = theme_id;

        Self {
            theme_id,
            studio_state,
            stage_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.stage_state.theme_id = theme_id;
    }
}

fn build_studio_header_commands(
    state: &AcousticDrumStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(6);
    let rect = Rect::new(0.0, 0.0, header_size.x, header_size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(16.0, 10.0, 260.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(284.0, 14.0, 440.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = match state.studio_state.active_slot {
        AbSlot::SlotA => "槽位 A",
        AbSlot::SlotB => "槽位 B",
    };
    let preset_idx = preset_index_by_id(&state.studio_state.active_preset_id);
    let preset_name = commercial_acdrum_presets()[preset_idx.min(ACDRUM_PRESET_COUNT - 1)].name_zh;
    let bleed_pct = (state.studio_state.active_engine().global_bleed_scale * 100.0)
        .clamp(0.0, 150.0)
        .round();
    let summary = format!(
        "{} · {} · 串音 {:.0}% · 图元 {}/{}",
        slot_label,
        preset_name,
        bleed_pct,
        total_primitives_hint,
        ACOUSTIC_DRUM_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 460.0).max(740.0), 14.0, 444.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_acoustic_drum_studio_render_stats(
    state: &AcousticDrumStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> AcousticDrumStudioRenderStats {
    let layout = AcousticDrumStudioSplitLayout::compute(viewport_size);
    let mut stage_cmds = Vec::with_capacity(512);
    let stage_bounds = Rect::new(0.0, 0.0, layout.stage_size.x, layout.stage_size.y);
    let stage_report =
        render_acoustic_drum_stage(&mut stage_cmds, stage_bounds, &state.stage_state, theme_id);

    let mut console_cmds = Vec::with_capacity(512);
    let console_bounds = Rect::new(0.0, 0.0, layout.console_size.x, layout.console_size.y);
    let console_report = render_acoustic_drum_console(
        &mut console_cmds,
        console_bounds,
        &state.console_state,
        theme_id,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        4 + stage_report.total_primitives + console_report.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + stage_report.total_primitives + console_report.total_primitives;

    debug_assert!(stage_report.total_primitives <= ACDRUM_STAGE_TOTAL_BUDGET);
    debug_assert!(console_report.total_primitives <= ACDRUM_W5_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= ACOUSTIC_DRUM_STUDIO_HARD_CEILING);

    AcousticDrumStudioRenderStats {
        header_primitives,
        stage_report,
        console_report,
        total_primitives,
    }
}

pub fn build_acoustic_drum_studio_view(
    state: &AcousticDrumStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> AcousticDrumStudioRenderStats {
    let layout = AcousticDrumStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut stage_cmds = Vec::with_capacity(512);
    let stage_bounds = Rect::new(0.0, 0.0, layout.stage_size.x, layout.stage_size.y);
    let stage_report =
        render_acoustic_drum_stage(&mut stage_cmds, stage_bounds, &state.stage_state, theme_id);

    let mut console_cmds = Vec::with_capacity(512);
    let console_bounds = Rect::new(0.0, 0.0, layout.console_size.x, layout.console_size.y);
    let console_report = render_acoustic_drum_console(
        &mut console_cmds,
        console_bounds,
        &state.console_state,
        theme_id,
    );

    let total_est = 4 + stage_report.total_primitives + console_report.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + stage_report.total_primitives + console_report.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_ACOUSTIC_DRUM_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ACOUSTIC_DRUM_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_ACOUSTIC_DRUM_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.stage_size.y + STUDIO_SPLIT_GAP_PX + layout.console_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_ACOUSTIC_DRUM_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_ACDRUM_STAGE_CANVAS, Some(layout.stage_size), stage_cmds);
            body.canvas_draw_list(
                KEY_ACDRUM_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_ACOUSTIC_DRUM_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    AcousticDrumStudioRenderStats {
        header_primitives,
        stage_report,
        console_report,
        total_primitives,
    }
}
