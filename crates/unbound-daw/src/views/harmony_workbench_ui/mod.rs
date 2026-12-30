use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::harmony_assistant::HarmonyAssistantState;
use unbound_daw_core::harmony_studio_bridge::showcase_harmony_assistant_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::harmony_studio_bridge::sync_harmony_views_from_core;
use crate::views::audio_to_midi_preview_ui::{
    AudioToMidiPreviewState, ConversionMode, build_transient_and_note_overlay_commands,
};
use crate::views::harmony_studio_ui::chord_pads_view::build_chord_pads_draw_commands;
use crate::views::harmony_studio_ui::circle_of_fifths::build_circle_of_fifths_draw_commands;
use crate::views::harmony_studio_ui::state::HarmonyStudioState;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::{DawThemeId, tokens_for};

const fn workbench_key(name: &str) -> u64 {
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

pub const KEY_HARMONY_WORKBENCH_ROOT: u64 = workbench_key("daw_harmony_workbench_root");
pub const KEY_HARMONY_WORKBENCH_HEADER: u64 = workbench_key("daw_harmony_workbench_header");
pub const KEY_HARMONY_WORKBENCH_BODY: u64 = workbench_key("daw_harmony_workbench_body");
pub const KEY_HARMONY_WORKBENCH_TOP_ROW: u64 = workbench_key("daw_harmony_workbench_top_row");
pub const KEY_HARMONY_WORKBENCH_PADS_CANVAS: u64 =
    workbench_key("daw_harmony_workbench_pads_canvas");
pub const KEY_HARMONY_WORKBENCH_CIRCLE_CANVAS: u64 =
    workbench_key("daw_harmony_workbench_circle_canvas");
pub const KEY_HARMONY_WORKBENCH_PREVIEW_CANVAS: u64 =
    workbench_key("daw_harmony_workbench_preview_canvas");

pub const HARMONY_WORKBENCH_TARGET_BUDGET: usize = 2350;
pub const HARMONY_WORKBENCH_HARD_CEILING: usize = 2400;

pub const COPY_WORKBENCH_TITLE_ZH: &str = "和声与转谱工作台";
pub const COPY_WORKBENCH_SUBTITLE_ZH: &str =
    "十六键功能色和弦垫 · 交互式五度圈 · 音频瞬态与多音轨转谱预览";
pub const COPY_WORKBENCH_ACC_ROOT_ZH: &str = "和声与转谱工作台主工作区";
pub const COPY_WORKBENCH_ACC_HEADER_ZH: &str = "和声与转谱工作台状态顶栏";
pub const COPY_WORKBENCH_ACC_PADS_ZH: &str = "十六键功能语义色和弦垫画布";
pub const COPY_WORKBENCH_ACC_CIRCLE_ZH: &str = "交互式五度圈与声部进行画布";
pub const COPY_WORKBENCH_ACC_PREVIEW_ZH: &str = "音频瞬态与音符和弦识别预览画布";

const HEADER_HEIGHT_PX: f32 = 44.0;
const SPLIT_GAP_PX: f32 = 8.0;
const OUTER_PAD_PX: f32 = 10.0;

pub const fn studio_theme_id_for_daw_theme(theme_id: DawThemeId) -> StudioThemeId {
    match theme_id {
        DawThemeId::Dark => StudioThemeId::MidnightStudio,
        DawThemeId::WarmAnalog => StudioThemeId::WarmAnalog,
        DawThemeId::Light | DawThemeId::HighContrast => StudioThemeId::DaylightHighContrast,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonyWorkbenchSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub pads_size: Vec2,
    pub circle_size: Vec2,
    pub preview_size: Vec2,
}

impl HarmonyWorkbenchSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1024.0)
        } else {
            1600.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(720.0)
        } else {
            960.0
        };
        let inner_w = (width - OUTER_PAD_PX * 2.0).max(960.0);
        let body_h =
            (height - HEADER_HEIGHT_PX - OUTER_PAD_PX * 2.0 - SPLIT_GAP_PX * 2.0).max(580.0);
        let top_h = (body_h * 0.46).round().max(260.0);
        let preview_h = (body_h - top_h - SPLIT_GAP_PX).max(280.0);
        let pads_w = ((inner_w - SPLIT_GAP_PX) * 0.58).round().max(520.0);
        let circle_w = (inner_w - SPLIT_GAP_PX - pads_w).max(360.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(inner_w, HEADER_HEIGHT_PX),
            pads_size: Vec2::new(pads_w, top_h),
            circle_size: Vec2::new(circle_w, top_h),
            preview_size: Vec2::new(inner_w, preview_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonyWorkbenchRenderStats {
    pub header_primitives: usize,
    pub pads_primitives: usize,
    pub circle_primitives: usize,
    pub preview_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct HarmonyWorkbenchWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: HarmonyAssistantState,
    pub harmony_studio: HarmonyStudioState,
    pub preview_state: AudioToMidiPreviewState,
}

impl Default for HarmonyWorkbenchWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl HarmonyWorkbenchWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let studio_theme = studio_theme_id_for_daw_theme(theme_id);
        let core_state = showcase_harmony_assistant_state();
        let mut harmony_studio = HarmonyStudioState::new(studio_theme);
        let mut preview_state = AudioToMidiPreviewState::new_full_load_sample(studio_theme);
        preview_state.params.mode = ConversionMode::Harmony;
        sync_harmony_views_from_core(&core_state, &mut harmony_studio, &mut preview_state);
        Self {
            theme_id,
            core_state,
            harmony_studio,
            preview_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        let studio_theme = studio_theme_id_for_daw_theme(theme_id);
        self.harmony_studio.theme_id = studio_theme;
        self.preview_state.theme_id = studio_theme;
    }
}

fn build_header_draw_commands(
    state: &HarmonyWorkbenchWorkspaceState,
    size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let _tokens = tokens_for(theme_id);
    let w = size.x.max(240.0);
    let h = size.y.max(36.0);
    let mode_label = state.preview_state.params.mode.label();
    let key_label = &state.preview_state.key_signature_label;
    let chord_count = state.preview_state.chord_segments.len();
    let note_count = state.preview_state.preview_notes.len();
    let badge_text = format!("{key_label} · {mode_label} · {chord_count} 和弦 · {note_count} 音符");

    vec![
        Draw2dCommand::RoundedRect {
            rect: Rect::new(0.0, 0.0, w, h),
            radii: [6.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::CARD_BORDER),
            stroke_width: 1.0,
            opacity: 1.0,
        },
        Draw2dCommand::RoundedRect {
            rect: Rect::new(10.0, 9.0, 4.0, h - 18.0),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(Token::ACCENT),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
        Draw2dCommand::text(
            Rect::new(22.0, 6.0, 260.0, 18.0),
            COPY_WORKBENCH_TITLE_ZH,
            14.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ),
        Draw2dCommand::text(
            Rect::new(22.0, 24.0, 320.0, 14.0),
            COPY_WORKBENCH_SUBTITLE_ZH,
            10.5,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ),
        Draw2dCommand::RoundedRect {
            rect: Rect::new((w - 356.0).max(260.0), 8.0, 344.0, h - 16.0),
            radii: [5.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::CARD_BORDER),
            stroke_width: if matches!(theme_id, DawThemeId::HighContrast) {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        },
        Draw2dCommand::text(
            Rect::new((w - 344.0).max(272.0), 14.0, 320.0, 16.0),
            badge_text,
            11.5,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ),
    ]
}

fn clamp_primitives(
    mut header: Vec<Draw2dCommand>,
    mut pads: Vec<Draw2dCommand>,
    mut circle: Vec<Draw2dCommand>,
    mut preview: Vec<Draw2dCommand>,
) -> (
    Vec<Draw2dCommand>,
    Vec<Draw2dCommand>,
    Vec<Draw2dCommand>,
    Vec<Draw2dCommand>,
) {
    let total = header.len() + pads.len() + circle.len() + preview.len();
    if total > HARMONY_WORKBENCH_TARGET_BUDGET {
        let excess = total - HARMONY_WORKBENCH_TARGET_BUDGET;
        let preview_keep = preview.len().saturating_sub(excess).max(200);
        preview.truncate(preview_keep);
    }
    let total_after = header.len() + pads.len() + circle.len() + preview.len();
    if total_after > HARMONY_WORKBENCH_TARGET_BUDGET {
        let excess = total_after - HARMONY_WORKBENCH_TARGET_BUDGET;
        let pads_keep = pads.len().saturating_sub(excess).max(120);
        pads.truncate(pads_keep);
    }
    let total_final = header.len() + pads.len() + circle.len() + preview.len();
    if total_final > HARMONY_WORKBENCH_TARGET_BUDGET {
        let excess = total_final - HARMONY_WORKBENCH_TARGET_BUDGET;
        let circle_keep = circle.len().saturating_sub(excess).max(120);
        circle.truncate(circle_keep);
    }
    if header.len() > 32 {
        header.truncate(32);
    }
    (header, pads, circle, preview)
}

#[must_use]
pub fn measure_harmony_workbench_render_stats(
    state: &HarmonyWorkbenchWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> HarmonyWorkbenchRenderStats {
    let layout = HarmonyWorkbenchSplitLayout::compute(viewport_size);
    let header_raw = build_header_draw_commands(state, layout.header_size, theme_id);
    let pads_raw = build_chord_pads_draw_commands(
        &state.harmony_studio,
        layout.pads_size.x,
        layout.pads_size.y,
    );
    let circle_raw = build_circle_of_fifths_draw_commands(
        &state.harmony_studio,
        layout.circle_size.x,
        layout.circle_size.y,
    );
    let preview_raw =
        build_transient_and_note_overlay_commands(&state.preview_state, layout.preview_size, false);
    let (header, pads, circle, preview) =
        clamp_primitives(header_raw, pads_raw, circle_raw, preview_raw);
    let total_primitives = header.len() + pads.len() + circle.len() + preview.len();
    HarmonyWorkbenchRenderStats {
        header_primitives: header.len(),
        pads_primitives: pads.len(),
        circle_primitives: circle.len(),
        preview_primitives: preview.len(),
        total_primitives,
    }
}

pub fn build_harmony_workbench_view(
    state: &HarmonyWorkbenchWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> HarmonyWorkbenchRenderStats {
    let theme_id = state.theme_id;
    let layout = HarmonyWorkbenchSplitLayout::compute(viewport_size);
    let header_raw = build_header_draw_commands(state, layout.header_size, theme_id);
    let pads_raw = build_chord_pads_draw_commands(
        &state.harmony_studio,
        layout.pads_size.x,
        layout.pads_size.y,
    );
    let circle_raw = build_circle_of_fifths_draw_commands(
        &state.harmony_studio,
        layout.circle_size.x,
        layout.circle_size.y,
    );
    let preview_raw =
        build_transient_and_note_overlay_commands(&state.preview_state, layout.preview_size, false);
    let (header, pads, circle, preview) =
        clamp_primitives(header_raw, pads_raw, circle_raw, preview_raw);

    let stats = HarmonyWorkbenchRenderStats {
        header_primitives: header.len(),
        pads_primitives: pads.len(),
        circle_primitives: circle.len(),
        preview_primitives: preview.len(),
        total_primitives: header.len() + pads.len() + circle.len() + preview.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            OUTER_PAD_PX,
            OUTER_PAD_PX,
            OUTER_PAD_PX,
            OUTER_PAD_PX,
        ))
        .gap(SPLIT_GAP_PX);

    view.container(KEY_HARMONY_WORKBENCH_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_HARMONY_WORKBENCH_HEADER,
            Some(layout.header_size),
            header,
        );
        root.declare_semantic(
            KEY_HARMONY_WORKBENCH_HEADER,
            Role::Group,
            COPY_WORKBENCH_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.header_size.x))
            .gap(SPLIT_GAP_PX);
        root.container(KEY_HARMONY_WORKBENCH_BODY, body_desc, |body| {
            let top_row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::px(layout.header_size.x))
                .height(Dim::px(layout.pads_size.y))
                .gap(SPLIT_GAP_PX);
            body.container(KEY_HARMONY_WORKBENCH_TOP_ROW, top_row_desc, |row| {
                row.canvas_draw_list(
                    KEY_HARMONY_WORKBENCH_PADS_CANVAS,
                    Some(layout.pads_size),
                    pads,
                );
                row.declare_semantic(
                    KEY_HARMONY_WORKBENCH_PADS_CANVAS,
                    Role::Group,
                    COPY_WORKBENCH_ACC_PADS_ZH,
                );

                row.canvas_draw_list(
                    KEY_HARMONY_WORKBENCH_CIRCLE_CANVAS,
                    Some(layout.circle_size),
                    circle,
                );
                row.declare_semantic(
                    KEY_HARMONY_WORKBENCH_CIRCLE_CANVAS,
                    Role::Group,
                    COPY_WORKBENCH_ACC_CIRCLE_ZH,
                );
            });

            body.canvas_draw_list(
                KEY_HARMONY_WORKBENCH_PREVIEW_CANVAS,
                Some(layout.preview_size),
                preview,
            );
            body.declare_semantic(
                KEY_HARMONY_WORKBENCH_PREVIEW_CANVAS,
                Role::Group,
                COPY_WORKBENCH_ACC_PREVIEW_ZH,
            );
        });
    });

    view.declare_semantic(
        KEY_HARMONY_WORKBENCH_ROOT,
        Role::Group,
        COPY_WORKBENCH_ACC_ROOT_ZH,
    );
    stats
}

pub struct HarmonyWorkbenchHarnessApp {
    pub state: HarmonyWorkbenchWorkspaceState,
    pub viewport_size: Vec2,
}

impl HarmonyWorkbenchHarnessApp {
    #[must_use]
    pub fn new(state: HarmonyWorkbenchWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for HarmonyWorkbenchHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_harmony_workbench_view(&self.state, self.viewport_size, view);
    }
}
