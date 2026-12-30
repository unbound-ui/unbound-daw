use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_daw_core::instrument_builder::InstrumentBuilderDocument;
use unbound_daw_core::instrument_builder_studio_bridge::showcase_instrument_builder_document;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::instrument_builder_bridge::sync_views_from_core_document;
use crate::views::keyzone_mapper_ui::{
    KEY_KEYZONE_MAPPER_CANVAS, KEYZONE_MAPPER_MAX_PRIMITIVES, KeyzoneMapperRenderStats,
    KeyzoneMapperUiState, build_keyzone_mapper_draw_commands,
};
use crate::views::loop_editor_autosampler_ui::{
    KEY_AUTOSAMP_CANVAS, LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES, LoopAutoSamplerRenderStats,
    LoopEditorAutoSamplerUiState, build_loop_editor_autosampler_draw_commands,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const INSTRUMENT_BUILDER_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const STUDIO_COLUMN_GAP_PX: f32 = 12.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "多采样乐器制作工坊";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "钢琴键区力度映射 · 双倍零交叉循环接缝 · 自动采样与音高定音 · 标准音色导出";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "多采样乐器制作工坊复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "多采样乐器制作工坊顶部状态栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
];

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

pub const KEY_INSTRUMENT_BUILDER_STUDIO_ROOT: u64 =
    studio_key("daw_instrument_builder_studio_root");
pub const KEY_INSTRUMENT_BUILDER_STUDIO_HEADER: u64 =
    studio_key("daw_instrument_builder_studio_header");
pub const KEY_INSTRUMENT_BUILDER_STUDIO_BODY: u64 =
    studio_key("daw_instrument_builder_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentBuilderStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_document: InstrumentBuilderDocument,
    pub keyzone_state: KeyzoneMapperUiState,
    pub loop_editor_state: LoopEditorAutoSamplerUiState,
}

impl Default for InstrumentBuilderStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl InstrumentBuilderStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_document = showcase_instrument_builder_document();
        let mut keyzone_state = KeyzoneMapperUiState::new_demo_state(theme_id);
        let mut loop_editor_state = LoopEditorAutoSamplerUiState::new_full_load_sample(theme_id);
        sync_views_from_core_document(
            &core_document,
            None,
            None,
            &mut keyzone_state,
            &mut loop_editor_state,
        );
        keyzone_state.theme_id = theme_id;
        loop_editor_state.theme_id = theme_id;
        Self {
            theme_id,
            core_document,
            keyzone_state,
            loop_editor_state,
        }
    }

    #[must_use]
    pub fn full_load_for_theme(theme_id: DawThemeId) -> Self {
        let core_document = showcase_instrument_builder_document();
        let keyzone_state = KeyzoneMapperUiState::new_full_load_state(theme_id);
        let loop_editor_state = LoopEditorAutoSamplerUiState::new_full_load_sample(theme_id);
        Self {
            theme_id,
            core_document,
            keyzone_state,
            loop_editor_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.keyzone_state.theme_id = theme_id;
        self.loop_editor_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstrumentBuilderStudioRenderStats {
    pub header_primitives: usize,
    pub keyzone_stats: KeyzoneMapperRenderStats,
    pub loop_editor_stats: LoopAutoSamplerRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstrumentBuilderStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub keyzone_size: Vec2,
    pub loop_editor_size: Vec2,
}

impl InstrumentBuilderStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1680.0)
        } else {
            1680.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            760.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(700.0);
        let avail_w = (w - STUDIO_COLUMN_GAP_PX).max(1620.0);
        let keyzone_w = (avail_w * 0.56).round().max(900.0);
        let loop_editor_w = (avail_w - keyzone_w).max(680.0);
        let total_w = keyzone_w + STUDIO_COLUMN_GAP_PX + loop_editor_w;
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h;
        Self {
            root_size: Vec2::new(total_w, total_h),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            keyzone_size: Vec2::new(keyzone_w, body_h),
            loop_editor_size: Vec2::new(loop_editor_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &InstrumentBuilderStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(4);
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
        Rect::new(16.0, 10.0, 220.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(244.0, 14.0, 660.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let zone_count = state.keyzone_state.zones.len();
    let ks_count = state.keyzone_state.keyswitch_chips.len();
    let summary = format!(
        "乐器 {} · 键区 {zone_count} · 演奏法组 {ks_count} · 接缝相位 {:.1}% · 图元 {total_primitives_hint}/{INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES}",
        state.core_document.instrument_name_zh,
        state
            .loop_editor_state
            .loop_editor
            .seam_correlation
            .clamp(0.0, 1.0)
            * 100.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 600.0).max(920.0), 14.0, 584.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_instrument_builder_studio_render_stats(
    state: &InstrumentBuilderStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> InstrumentBuilderStudioRenderStats {
    let layout = InstrumentBuilderStudioSplitLayout::compute(viewport_size);
    let mut kz_state = state.keyzone_state.clone();
    kz_state.theme_id = theme_id;
    let mut le_state = state.loop_editor_state.clone();
    le_state.theme_id = theme_id;

    let (kz_cmds, mut keyzone_stats) =
        build_keyzone_mapper_draw_commands(&kz_state, layout.keyzone_size.x, layout.keyzone_size.y);
    let (le_cmds, mut loop_editor_stats) = build_loop_editor_autosampler_draw_commands(
        &le_state,
        layout.loop_editor_size.x,
        layout.loop_editor_size.y,
    );

    let header_budget = 4usize;
    let max_body = INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    let mut kz_len = kz_cmds.len().min(KEYZONE_MAPPER_MAX_PRIMITIVES);
    let mut le_len = le_cmds.len().min(LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES);
    if kz_len + le_len > max_body {
        le_len = le_len.min(LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES);
        kz_len = max_body.saturating_sub(le_len);
    }
    keyzone_stats.total_primitives = kz_len;
    loop_editor_stats.total_primitives = le_len;

    let header_cmds =
        build_studio_header_commands(state, layout.header_size, header_budget + kz_len + le_len);
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + kz_len + le_len;

    InstrumentBuilderStudioRenderStats {
        header_primitives,
        keyzone_stats,
        loop_editor_stats,
        total_primitives,
    }
}

pub fn build_instrument_builder_studio_view(
    state: &InstrumentBuilderStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> InstrumentBuilderStudioRenderStats {
    let layout = InstrumentBuilderStudioSplitLayout::compute(viewport_size);
    let (mut kz_cmds, mut keyzone_stats) = build_keyzone_mapper_draw_commands(
        &state.keyzone_state,
        layout.keyzone_size.x,
        layout.keyzone_size.y,
    );
    let (mut le_cmds, mut loop_editor_stats) = build_loop_editor_autosampler_draw_commands(
        &state.loop_editor_state,
        layout.loop_editor_size.x,
        layout.loop_editor_size.y,
    );

    let header_budget = 4usize;
    let max_body = INSTRUMENT_BUILDER_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if kz_cmds.len() > KEYZONE_MAPPER_MAX_PRIMITIVES {
        kz_cmds.truncate(KEYZONE_MAPPER_MAX_PRIMITIVES);
    }
    if le_cmds.len() > LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES {
        le_cmds.truncate(LOOP_EDITOR_AUTOSAMPLER_MAX_PRIMITIVES);
    }
    if kz_cmds.len() + le_cmds.len() > max_body {
        let kz_cap = max_body.saturating_sub(le_cmds.len());
        kz_cmds.truncate(kz_cap);
    }
    keyzone_stats.total_primitives = kz_cmds.len();
    loop_editor_stats.total_primitives = le_cmds.len();

    let total_est =
        header_budget + keyzone_stats.total_primitives + loop_editor_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + keyzone_stats.total_primitives + loop_editor_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_INSTRUMENT_BUILDER_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_INSTRUMENT_BUILDER_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_INSTRUMENT_BUILDER_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.keyzone_size.y))
            .gap(STUDIO_COLUMN_GAP_PX);

        root.container(KEY_INSTRUMENT_BUILDER_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_KEYZONE_MAPPER_CANVAS,
                Some(layout.keyzone_size),
                kz_cmds,
            );
            body.canvas_draw_list(KEY_AUTOSAMP_CANVAS, Some(layout.loop_editor_size), le_cmds);
        });
    });

    view.declare_semantic(
        KEY_INSTRUMENT_BUILDER_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    InstrumentBuilderStudioRenderStats {
        header_primitives,
        keyzone_stats,
        loop_editor_stats,
        total_primitives,
    }
}

pub struct InstrumentBuilderStudioHarnessApp {
    pub initial_state: InstrumentBuilderStudioWorkspaceState,
    pub width_px: f32,
    pub height_px: f32,
}

impl InstrumentBuilderStudioHarnessApp {
    #[must_use]
    pub const fn new(
        state: InstrumentBuilderStudioWorkspaceState,
        width_px: f32,
        height_px: f32,
    ) -> Self {
        Self {
            initial_state: state,
            width_px,
            height_px,
        }
    }
}

impl Application for InstrumentBuilderStudioHarnessApp {
    type State = InstrumentBuilderStudioWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_instrument_builder_studio_view(
            state,
            Vec2::new(self.width_px, self.height_px),
            builder,
        );
    }
}
