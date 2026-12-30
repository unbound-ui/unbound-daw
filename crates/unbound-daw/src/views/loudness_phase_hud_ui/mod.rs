pub mod copy;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::loudness_phase_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_RESET_PEAK, COPY_HISTORY_MID, COPY_HISTORY_NOW,
    COPY_HISTORY_OLD, COPY_HISTORY_TITLE, COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_INTEGRATED_SUB,
    COPY_INTEGRATED_TITLE, COPY_LEGEND_INTEGRATED, COPY_LEGEND_PEAK_EVENT, COPY_LEGEND_SHORT_TERM,
    COPY_LEGEND_TARGET, COPY_PHASE_TICK_NEG, COPY_PHASE_TICK_POS, COPY_PHASE_TICK_ZERO,
    COPY_PHASE_TITLE, COPY_PRESET_BROADCAST, COPY_PRESET_MASTERING, COPY_PRESET_STREAMING,
    COPY_SHORT_TERM_SUB, COPY_SHORT_TERM_TITLE, COPY_TRUE_PEAK_ALERT, COPY_TRUE_PEAK_LATCHED,
    COPY_TRUE_PEAK_OK, COPY_TRUE_PEAK_TITLE, format_lufs_zh, format_phase_state_zh,
    format_phase_zh, format_scale_tick, format_target_badge_zh, format_true_peak_zh,
};
use crate::views::studio_theme::palette::{Rgba8, StudioThemePalette};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn fnv1a_key(name: &str) -> u64 {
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

pub const KEY_LOUDNESS_PHASE_HUD_ROOT: u64 = fnv1a_key("daw_loudness_phase_hud_root");
pub const KEY_LOUDNESS_PHASE_HUD_CANVAS: u64 = fnv1a_key("daw_loudness_phase_hud_canvas");

pub const HUD_HEADER_MAX_PRIMITIVES: usize = 28;
pub const HUD_CARDS_MAX_PRIMITIVES: usize = 48;
pub const HUD_PHASE_MAX_PRIMITIVES: usize = 36;
pub const HUD_HISTORY_MAX_PRIMITIVES: usize = 208;
pub const LOUDNESS_PHASE_HUD_MAX_PRIMITIVES: usize = 320;
pub const MAX_HISTORY_SAMPLES: usize = 64;

const LUFS_MIN: f32 = -48.0;
const LUFS_MAX: f32 = 0.0;
const HISTORY_STRIDE_CAP: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoudnessPhaseHudColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub scale_text: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_minor: Rgba8,
    pub track_bg: Rgba8,
    pub curve_short_term: Rgba8,
    pub curve_integrated: Rgba8,
    pub target_baseline: Rgba8,
    pub peak_marker: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
}

impl LoudnessPhaseHudColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        let legacy = StudioThemePalette::for_theme(tokens.id.to_legacy_studio_theme_id());
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            plot_bg: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            scale_text: tokens.acoustic_meter.scale_text,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_minor: tokens.timeline.grid_beat,
            track_bg: tokens.acoustic_meter.track_bg,
            curve_short_term: tokens.accent.primary,
            curve_integrated: tokens.acoustic_meter.green,
            target_baseline: tokens.acoustic_meter.yellow,
            peak_marker: tokens.acoustic_meter.clip,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: legacy.status.error_soft,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn for_studio_theme(theme_id: StudioThemeId) -> Self {
        Self::for_theme(DawThemeId::from_studio_theme_id(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoudnessPhaseTargetPreset {
    #[default]
    Streaming,
    Broadcast,
    Mastering,
}

impl LoudnessPhaseTargetPreset {
    pub const ALL: [Self; 3] = [Self::Streaming, Self::Broadcast, Self::Mastering];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Streaming => COPY_PRESET_STREAMING,
            Self::Broadcast => COPY_PRESET_BROADCAST,
            Self::Mastering => COPY_PRESET_MASTERING,
        }
    }

    #[must_use]
    pub const fn target_lufs(self) -> f32 {
        match self {
            Self::Streaming => -14.0,
            Self::Broadcast => -23.0,
            Self::Mastering => -9.0,
        }
    }

    #[must_use]
    pub const fn comfort_half_lu(self) -> f32 {
        match self {
            Self::Streaming => 1.5,
            Self::Broadcast => 1.0,
            Self::Mastering => 2.0,
        }
    }

    #[must_use]
    pub const fn true_peak_ceiling_dbtp(self) -> f32 {
        match self {
            Self::Streaming | Self::Broadcast => -1.0,
            Self::Mastering => -0.3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessHistoryPoint {
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub phase_correlation: f32,
    pub true_peak_exceeded: bool,
}

impl LoudnessHistoryPoint {
    #[must_use]
    pub fn sanitized(self, ceiling_dbtp: f32) -> Self {
        let short_term_lufs = clamp_finite(self.short_term_lufs, -70.0, 0.0, -24.0);
        let integrated_lufs = clamp_finite(self.integrated_lufs, -70.0, 0.0, -24.0);
        let true_peak_dbtp = clamp_finite(self.true_peak_dbtp, -70.0, 6.0, -12.0);
        let phase_correlation = normalize_phase(self.phase_correlation);
        let ceil = clamp_finite(ceiling_dbtp, -6.0, 0.0, -1.0);
        Self {
            short_term_lufs,
            integrated_lufs,
            true_peak_dbtp,
            phase_correlation,
            true_peak_exceeded: self.true_peak_exceeded || true_peak_dbtp > ceil,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessPhaseHudSnapshot {
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub true_peak_dbtp: f32,
    pub phase_correlation: f32,
    pub target_lufs: f32,
    pub comfort_half_lu: f32,
    pub true_peak_ceiling_dbtp: f32,
    pub true_peak_over_active: bool,
    pub true_peak_over_latched: bool,
}

impl LoudnessPhaseHudSnapshot {
    #[must_use]
    pub fn for_preset(preset: LoudnessPhaseTargetPreset) -> Self {
        Self {
            short_term_lufs: preset.target_lufs() - 0.8,
            integrated_lufs: preset.target_lufs() - 0.3,
            true_peak_dbtp: preset.true_peak_ceiling_dbtp() - 0.6,
            phase_correlation: 0.72,
            target_lufs: preset.target_lufs(),
            comfort_half_lu: preset.comfort_half_lu(),
            true_peak_ceiling_dbtp: preset.true_peak_ceiling_dbtp(),
            true_peak_over_active: false,
            true_peak_over_latched: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessPhaseHudAction {
    SelectPreset(LoudnessPhaseTargetPreset),
    ResetTruePeakLatch,
    ClearHistory,
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessPhaseHudState {
    pub theme_id: DawThemeId,
    pub preset: LoudnessPhaseTargetPreset,
    pub snapshot: LoudnessPhaseHudSnapshot,
    pub history: Vec<LoudnessHistoryPoint>,
}

impl LoudnessPhaseHudState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let preset = LoudnessPhaseTargetPreset::Streaming;
        Self {
            theme_id,
            preset,
            snapshot: LoudnessPhaseHudSnapshot::for_preset(preset),
            history: Vec::new(),
        }
    }

    #[must_use]
    pub fn sample_demo(theme_id: DawThemeId) -> Self {
        let mut state = Self::new(theme_id);
        let samples = [
            (-18.2, -16.8, -2.8, 0.74, false),
            (-16.5, -16.2, -2.1, 0.68, false),
            (-15.1, -15.6, -1.6, 0.61, false),
            (-14.2, -15.0, -1.2, 0.55, false),
            (-13.4, -14.7, -0.7, 0.42, true),
            (-13.9, -14.5, -1.4, 0.58, false),
            (-14.6, -14.4, -1.8, 0.64, false),
            (-15.3, -14.5, -2.0, 0.70, false),
            (-13.8, -14.3, -1.1, 0.49, false),
            (-13.1, -14.1, -0.8, 0.28, true),
            (-14.0, -14.1, -1.5, 0.62, false),
            (-14.4, -14.1, -1.7, 0.76, false),
        ];
        for (st, intg, tp, ph, over) in samples {
            state.push_sample(LoudnessHistoryPoint {
                short_term_lufs: st,
                integrated_lufs: intg,
                true_peak_dbtp: tp,
                phase_correlation: ph,
                true_peak_exceeded: over,
            });
        }
        state
    }

    pub fn push_sample(&mut self, sample: LoudnessHistoryPoint) {
        let clean = sample.sanitized(self.snapshot.true_peak_ceiling_dbtp);
        self.snapshot.short_term_lufs = clean.short_term_lufs;
        self.snapshot.integrated_lufs = clean.integrated_lufs;
        self.snapshot.true_peak_dbtp = clean.true_peak_dbtp;
        self.snapshot.phase_correlation = clean.phase_correlation;
        self.snapshot.true_peak_over_active = clean.true_peak_exceeded;
        if clean.true_peak_exceeded {
            self.snapshot.true_peak_over_latched = true;
        }
        if self.history.len() >= MAX_HISTORY_SAMPLES {
            self.history.remove(0);
        }
        self.history.push(clean);
    }

    pub fn apply_action(&mut self, action: LoudnessPhaseHudAction) {
        match action {
            LoudnessPhaseHudAction::SelectPreset(preset) => {
                self.preset = preset;
                self.snapshot.target_lufs = preset.target_lufs();
                self.snapshot.comfort_half_lu = preset.comfort_half_lu();
                self.snapshot.true_peak_ceiling_dbtp = preset.true_peak_ceiling_dbtp();
                let over = self.snapshot.true_peak_dbtp > self.snapshot.true_peak_ceiling_dbtp;
                self.snapshot.true_peak_over_active = over;
                if over {
                    self.snapshot.true_peak_over_latched = true;
                }
            }
            LoudnessPhaseHudAction::ResetTruePeakLatch => {
                self.snapshot.true_peak_over_latched = self.snapshot.true_peak_over_active;
            }
            LoudnessPhaseHudAction::ClearHistory => {
                self.history.clear();
                self.snapshot.true_peak_over_active = false;
                self.snapshot.true_peak_over_latched = false;
            }
            LoudnessPhaseHudAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessPhaseHudLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_rects: [Rect; 3],
    pub reset_btn_rect: Rect,
    pub short_term_card_rect: Rect,
    pub integrated_card_rect: Rect,
    pub peak_lamp_card_rect: Rect,
    pub phase_panel_rect: Rect,
    pub history_panel_rect: Rect,
}

impl LoudnessPhaseHudLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = clamp_finite(viewport_size.x, 420.0, 4096.0, 960.0);
        let h = clamp_finite(viewport_size.y, 260.0, 2160.0, 540.0);
        let pad = 12.0;
        let gap = 10.0;
        let inner_w = (w - pad * 2.0).max(360.0);

        let header_h = if h < 420.0 { 42.0 } else { 48.0 };
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let btn_w = if w < 720.0 { 60.0 } else { 72.0 };
        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let reset_w = if w < 720.0 { 72.0 } else { 84.0 };
        let reset_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - reset_w - 10.0,
            btn_y,
            reset_w,
            btn_h,
        );

        let presets_right = reset_btn_rect.origin.x - 10.0;
        let p0_x = presets_right - (btn_w * 3.0 + 6.0 * 2.0);
        let preset_rects = [
            Rect::new(p0_x, btn_y, btn_w, btn_h),
            Rect::new(p0_x + btn_w + 6.0, btn_y, btn_w, btn_h),
            Rect::new(p0_x + (btn_w + 6.0) * 2.0, btn_y, btn_w, btn_h),
        ];

        let top_row_y = header_rect.origin.y + header_h + gap;
        let cards_h = if h < 420.0 { 72.0 } else { 84.0 };
        let card_w = ((inner_w - gap * 2.0) / 3.0).max(110.0);
        let short_term_card_rect = Rect::new(pad, top_row_y, card_w, cards_h);
        let integrated_card_rect = Rect::new(pad + card_w + gap, top_row_y, card_w, cards_h);
        let peak_lamp_card_rect = Rect::new(
            pad + (card_w + gap) * 2.0,
            top_row_y,
            (inner_w - (card_w + gap) * 2.0).max(110.0),
            cards_h,
        );

        let phase_y = top_row_y + cards_h + gap;
        let phase_h = if h < 420.0 { 54.0 } else { 64.0 };
        let phase_panel_rect = Rect::new(pad, phase_y, inner_w, phase_h);

        let hist_y = phase_y + phase_h + gap;
        let hist_h = (h - hist_y - pad).max(60.0);
        let history_panel_rect = Rect::new(pad, hist_y, inner_w, hist_h);

        Self {
            root_rect: Rect::new(0.0, 0.0, w, h),
            header_rect,
            preset_rects,
            reset_btn_rect,
            short_term_card_rect,
            integrated_card_rect,
            peak_lamp_card_rect,
            phase_panel_rect,
            history_panel_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoudnessPhaseHudRenderStats {
    pub header_primitives: usize,
    pub card_primitives: usize,
    pub phase_primitives: usize,
    pub history_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
pub fn normalize_lufs(lufs: f32) -> f32 {
    if !lufs.is_finite() {
        return 0.0;
    }
    ((lufs - LUFS_MIN) / (LUFS_MAX - LUFS_MIN)).clamp(0.0, 1.0)
}

#[must_use]
pub fn normalize_phase(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    phase.clamp(-1.0, 1.0)
}

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn handle_hud_click(viewport_size: Vec2, pointer_pos: Vec2) -> Option<LoudnessPhaseHudAction> {
    let layout = LoudnessPhaseHudLayout::compute(viewport_size);
    for (idx, preset) in LoudnessPhaseTargetPreset::ALL.iter().enumerate() {
        if rect_contains(layout.preset_rects[idx], pointer_pos.x, pointer_pos.y) {
            return Some(LoudnessPhaseHudAction::SelectPreset(*preset));
        }
    }
    if rect_contains(layout.reset_btn_rect, pointer_pos.x, pointer_pos.y) {
        return Some(LoudnessPhaseHudAction::ResetTruePeakLatch);
    }
    None
}

#[must_use]
pub fn build_loudness_phase_hud_commands_with_stats(
    state: &LoudnessPhaseHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, LoudnessPhaseHudRenderStats) {
    let layout = LoudnessPhaseHudLayout::compute(viewport_size);
    let colors = LoudnessPhaseHudColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(LOUDNESS_PHASE_HUD_MAX_PRIMITIVES);

    let header_primitives = push_header(&mut cmds, state, &layout, &colors);
    let card_primitives = push_value_cards(&mut cmds, state, &layout, &colors);
    let phase_primitives = push_phase_bar(&mut cmds, state, &layout, &colors);
    let history_primitives = push_history_curve(&mut cmds, state, &layout, &colors);

    cmds.truncate(LOUDNESS_PHASE_HUD_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        LoudnessPhaseHudRenderStats {
            header_primitives,
            card_primitives,
            phase_primitives,
            history_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_loudness_phase_hud_commands(
    state: &LoudnessPhaseHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_loudness_phase_hud_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_loudness_phase_hud_view(
    state: &LoudnessPhaseHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = LoudnessPhaseHudLayout::compute(viewport_size);
    let colors = LoudnessPhaseHudColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_loudness_phase_hud_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_LOUDNESS_PHASE_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_LOUDNESS_PHASE_HUD_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_LOUDNESS_PHASE_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_LOUDNESS_PHASE_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessPhaseHudState,
    layout: &LoudnessPhaseHudLayout,
    colors: &LoudnessPhaseHudColors,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: LoudnessPhaseHudColors::draw2d(colors.canvas_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.panel_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 6.0, 220.0, 18.0),
        COPY_HUD_TITLE,
        13.5,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 24.0, 300.0, 14.0),
        if hdr.size.y >= 46.0 {
            COPY_HUD_SUBTITLE.to_string()
        } else {
            format_target_badge_zh(
                state.preset.label_zh(),
                state.snapshot.target_lufs,
                state.snapshot.true_peak_ceiling_dbtp,
            )
        },
        9.5,
        LoudnessPhaseHudColors::draw2d(colors.text_secondary),
    ));

    for (idx, preset) in LoudnessPhaseTargetPreset::ALL.iter().enumerate() {
        let rect = layout.preset_rects[idx];
        let active = *preset == state.preset;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: LoudnessPhaseHudColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: LoudnessPhaseHudColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if active { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 6.0,
                rect.size.x - 16.0,
                14.0,
            ),
            preset.label_zh(),
            10.0,
            LoudnessPhaseHudColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
    }

    let rbtn = layout.reset_btn_rect;
    let latched = state.snapshot.true_peak_over_latched;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rbtn,
        radii: [5.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(if latched {
            colors.status_error_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessPhaseHudColors::draw2d(if latched {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rbtn.origin.x + 8.0,
            rbtn.origin.y + 6.0,
            rbtn.size.x - 16.0,
            14.0,
        ),
        COPY_BTN_RESET_PEAK,
        10.0,
        LoudnessPhaseHudColors::draw2d(if latched {
            colors.status_error
        } else {
            colors.text_secondary
        }),
    ));

    clamp_section(cmds, start, HUD_HEADER_MAX_PRIMITIVES)
}

fn push_value_cards(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessPhaseHudState,
    layout: &LoudnessPhaseHudLayout,
    colors: &LoudnessPhaseHudColors,
) -> usize {
    let start = cmds.len();
    let s = state.snapshot;

    let st_alert = s.short_term_lufs > s.target_lufs + s.comfort_half_lu;
    push_lufs_card(
        cmds,
        layout.short_term_card_rect,
        COPY_SHORT_TERM_TITLE,
        COPY_SHORT_TERM_SUB,
        format_lufs_zh(s.short_term_lufs),
        normalize_lufs(s.short_term_lufs),
        colors.curve_short_term,
        st_alert,
        colors,
    );

    let int_alert = s.integrated_lufs > s.target_lufs + s.comfort_half_lu;
    push_lufs_card(
        cmds,
        layout.integrated_card_rect,
        COPY_INTEGRATED_TITLE,
        COPY_INTEGRATED_SUB,
        format_lufs_zh(s.integrated_lufs),
        normalize_lufs(s.integrated_lufs),
        colors.curve_integrated,
        int_alert,
        colors,
    );

    push_true_peak_lamp_card(cmds, layout.peak_lamp_card_rect, s, colors);

    clamp_section(cmds, start, HUD_CARDS_MAX_PRIMITIVES)
}

#[expect(clippy::too_many_arguments)]
fn push_lufs_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    title: &'static str,
    subtitle: &'static str,
    value_text: String,
    ratio: f32,
    meter_color: Rgba8,
    alert: bool,
    colors: &LoudnessPhaseHudColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(if alert {
            colors.status_warning_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessPhaseHudColors::draw2d(if alert {
            colors.status_warning
        } else {
            colors.border_subtle
        }),
        stroke_width: if alert { 1.3 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 8.0,
            rect.size.x - 24.0,
            14.0,
        ),
        title,
        11.0,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 92.0,
            rect.origin.y + 9.0,
            80.0,
            12.0,
        ),
        subtitle,
        8.5,
        LoudnessPhaseHudColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 26.0,
            rect.size.x - 24.0,
            26.0,
        ),
        value_text,
        18.0,
        LoudnessPhaseHudColors::draw2d(if alert {
            colors.status_warning
        } else {
            colors.text_primary
        }),
    ));
    let bar_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + rect.size.y - 14.0,
        (rect.size.x - 24.0).max(32.0),
        6.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [3.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.track_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.border_subtle),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let fill_w = (bar_rect.size.x * ratio.clamp(0.0, 1.0)).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_rect.origin.x, bar_rect.origin.y, fill_w, 6.0),
        radii: [3.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(meter_color),
        stroke: LoudnessPhaseHudColors::draw2d(meter_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_true_peak_lamp_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    snapshot: LoudnessPhaseHudSnapshot,
    colors: &LoudnessPhaseHudColors,
) {
    let over = snapshot.true_peak_over_active || snapshot.true_peak_over_latched;
    let status_text = if snapshot.true_peak_over_active {
        COPY_TRUE_PEAK_ALERT
    } else if snapshot.true_peak_over_latched {
        COPY_TRUE_PEAK_LATCHED
    } else {
        COPY_TRUE_PEAK_OK
    };
    let lamp_color = if over {
        colors.status_error
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(if over {
            colors.status_error_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessPhaseHudColors::draw2d(if over {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: if over { 1.5 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 8.0,
            rect.size.x - 24.0,
            14.0,
        ),
        COPY_TRUE_PEAK_TITLE,
        11.0,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));
    let lamp_center = Vec2::new(
        rect.origin.x + rect.size.x - 24.0,
        rect.origin.y + rect.size.y * 0.5,
    );
    cmds.push(Draw2dCommand::Circle {
        center: lamp_center,
        radius: 13.0,
        fill: LoudnessPhaseHudColors::draw2d(if over {
            colors.status_error_soft
        } else {
            colors.status_success_soft
        }),
        stroke: LoudnessPhaseHudColors::draw2d(lamp_color),
        stroke_width: 1.2,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center: lamp_center,
        radius: 7.5,
        fill: LoudnessPhaseHudColors::draw2d(lamp_color),
        stroke: LoudnessPhaseHudColors::draw2d(colors.panel_bg),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 26.0,
            rect.size.x - 52.0,
            24.0,
        ),
        format_true_peak_zh(snapshot.true_peak_dbtp),
        17.5,
        LoudnessPhaseHudColors::draw2d(if over {
            colors.status_error
        } else {
            colors.text_primary
        }),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + rect.size.y - 18.0,
            rect.size.x - 52.0,
            13.0,
        ),
        status_text,
        9.5,
        LoudnessPhaseHudColors::draw2d(lamp_color),
    ));
}

fn push_phase_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessPhaseHudState,
    layout: &LoudnessPhaseHudLayout,
    colors: &LoudnessPhaseHudColors,
) -> usize {
    let start = cmds.len();
    let panel = layout.phase_panel_rect;
    let phase = normalize_phase(state.snapshot.phase_correlation);
    let bar_color = if phase < 0.0 {
        colors.status_error
    } else if phase < 0.35 {
        colors.status_warning
    } else {
        colors.status_success
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.panel_bg),
        stroke: LoudnessPhaseHudColors::draw2d(if phase < 0.0 {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: if phase < 0.0 { 1.3 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 7.0, 120.0, 14.0),
        COPY_PHASE_TITLE,
        11.0,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 100.0, panel.origin.y + 7.0, 72.0, 14.0),
        format_phase_state_zh(phase),
        9.5,
        LoudnessPhaseHudColors::draw2d(bar_color),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 68.0,
            panel.origin.y + 6.0,
            56.0,
            16.0,
        ),
        format_phase_zh(phase),
        12.5,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));

    let track = Rect::new(
        panel.origin.x + 12.0,
        panel.origin.y + (panel.size.y * 0.47).max(24.0),
        (panel.size.x - 24.0).max(80.0),
        10.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.track_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.border_strong),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let mid_x = track.origin.x + track.size.x * 0.5;
    let marker_x = track.origin.x + (phase + 1.0) * 0.5 * track.size.x;
    let seg_x = mid_x.min(marker_x);
    let seg_w = (marker_x - mid_x).abs().max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(seg_x, track.origin.y + 1.0, seg_w, track.size.y - 2.0),
        radii: [3.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(bar_color),
        stroke: LoudnessPhaseHudColors::draw2d(bar_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    for frac in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
        let tx = track.origin.x + track.size.x * frac;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(tx, track.origin.y - 2.5),
            end: Vec2::new(tx, track.origin.y + track.size.y + 2.5),
            color: LoudnessPhaseHudColors::draw2d(if (frac - 0.5).abs() < 0.01 {
                colors.text_primary
            } else {
                colors.grid_minor
            }),
            width: if (frac - 0.5).abs() < 0.01 { 1.4 } else { 0.8 },
            opacity: 0.85,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(marker_x, track.origin.y + track.size.y * 0.5),
        radius: 5.5,
        fill: LoudnessPhaseHudColors::draw2d(colors.text_on_accent),
        stroke: LoudnessPhaseHudColors::draw2d(bar_color),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    let label_y = track.origin.y + track.size.y + 4.0;
    if label_y + 10.0 <= panel.origin.y + panel.size.y {
        cmds.push(Draw2dCommand::text(
            Rect::new(track.origin.x, label_y, 56.0, 11.0),
            COPY_PHASE_TICK_NEG,
            8.5,
            LoudnessPhaseHudColors::draw2d(colors.scale_text),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(mid_x - 16.0, label_y, 32.0, 11.0),
            COPY_PHASE_TICK_ZERO,
            8.5,
            LoudnessPhaseHudColors::draw2d(colors.scale_text),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(track.origin.x + track.size.x - 40.0, label_y, 40.0, 11.0),
            COPY_PHASE_TICK_POS,
            8.5,
            LoudnessPhaseHudColors::draw2d(colors.scale_text),
        ));
    }

    clamp_section(cmds, start, HUD_PHASE_MAX_PRIMITIVES)
}

fn push_history_curve(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessPhaseHudState,
    layout: &LoudnessPhaseHudLayout,
    colors: &LoudnessPhaseHudColors,
) -> usize {
    let start = cmds.len();
    let panel = layout.history_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.panel_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 160.0, 16.0),
        COPY_HISTORY_TITLE,
        11.5,
        LoudnessPhaseHudColors::draw2d(colors.text_primary),
    ));

    let legends = [
        (colors.curve_short_term, COPY_LEGEND_SHORT_TERM),
        (colors.curve_integrated, COPY_LEGEND_INTEGRATED),
        (colors.target_baseline, COPY_LEGEND_TARGET),
        (colors.peak_marker, COPY_LEGEND_PEAK_EVENT),
    ];
    let mut lx = panel.origin.x + panel.size.x - 216.0;
    let ly = panel.origin.y + 9.0;
    for (swatch, text) in legends {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx, ly + 5.0),
            end: Vec2::new(lx + 10.0, ly + 5.0),
            color: LoudnessPhaseHudColors::draw2d(swatch),
            width: 2.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 13.0, ly, 36.0, 12.0),
            text,
            8.5,
            LoudnessPhaseHudColors::draw2d(colors.text_secondary),
        ));
        lx += 52.0;
    }

    let plot = Rect::new(
        panel.origin.x + 38.0,
        panel.origin.y + 30.0,
        (panel.size.x - 50.0).max(120.0),
        (panel.size.y - 48.0).max(36.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: LoudnessPhaseHudColors::draw2d(colors.plot_bg),
        stroke: LoudnessPhaseHudColors::draw2d(colors.border_strong),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let target = state.snapshot.target_lufs;
    let band = state.snapshot.comfort_half_lu;
    let band_top = lufs_to_plot_y(target + band, plot);
    let band_bot = lufs_to_plot_y(target - band, plot);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            plot.origin.x + 1.0,
            band_top,
            plot.size.x - 2.0,
            (band_bot - band_top).max(2.0),
        ),
        fill: LoudnessPhaseHudColors::draw2d(colors.accent_soft),
        stroke: LoudnessPhaseHudColors::draw2d(colors.accent_soft),
        stroke_width: 0.0,
        opacity: 0.22,
    });

    for tick in [-36.0_f32, -24.0, -14.0, -6.0] {
        let y = lufs_to_plot_y(tick, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: LoudnessPhaseHudColors::draw2d(colors.grid_minor),
            width: 0.7,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 8.0, y - 5.5, 26.0, 11.0),
            format_scale_tick(tick),
            8.5,
            LoudnessPhaseHudColors::draw2d(colors.scale_text),
        ));
    }

    let target_y = lufs_to_plot_y(target, plot);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, target_y),
        end: Vec2::new(plot.origin.x + plot.size.x, target_y),
        color: LoudnessPhaseHudColors::draw2d(colors.target_baseline),
        width: 1.4,
        opacity: 0.9,
    });

    let count = state.history.len();
    if count >= 2 {
        let step = if count > HISTORY_STRIDE_CAP {
            (count / HISTORY_STRIDE_CAP).max(1)
        } else {
            1
        };
        let mut indices = Vec::with_capacity(HISTORY_STRIDE_CAP + 2);
        let mut idx = 0;
        while idx < count {
            indices.push(idx);
            idx += step;
        }
        if indices.last().copied() != Some(count - 1) {
            indices.push(count - 1);
        }
        let denom = (indices.len() - 1).max(1) as f32;
        for pair in 0..(indices.len() - 1) {
            let p0 = state.history[indices[pair]];
            let p1 = state.history[indices[pair + 1]];
            let x0 = plot.origin.x + (pair as f32 / denom) * plot.size.x;
            let x1 = plot.origin.x + ((pair + 1) as f32 / denom) * plot.size.x;

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, lufs_to_plot_y(p0.short_term_lufs, plot)),
                end: Vec2::new(x1, lufs_to_plot_y(p1.short_term_lufs, plot)),
                color: LoudnessPhaseHudColors::draw2d(colors.curve_short_term),
                width: 1.8,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, lufs_to_plot_y(p0.integrated_lufs, plot)),
                end: Vec2::new(x1, lufs_to_plot_y(p1.integrated_lufs, plot)),
                color: LoudnessPhaseHudColors::draw2d(colors.curve_integrated),
                width: 2.0,
                opacity: 1.0,
            });
        }
        for (slot, raw_idx) in indices.iter().enumerate() {
            if state.history[*raw_idx].true_peak_exceeded {
                let x = plot.origin.x + (slot as f32 / denom) * plot.size.x;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, plot.origin.y + 2.0),
                    end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
                    color: LoudnessPhaseHudColors::draw2d(colors.peak_marker),
                    width: 1.3,
                    opacity: 0.8,
                });
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(x, plot.origin.y + 6.0),
                    radius: 2.8,
                    fill: LoudnessPhaseHudColors::draw2d(colors.peak_marker),
                    stroke: LoudnessPhaseHudColors::draw2d(colors.plot_bg),
                    stroke_width: 0.8,
                    opacity: 1.0,
                });
            }
        }
    }

    let axis_y = plot.origin.y + plot.size.y + 3.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x, axis_y, 40.0, 12.0),
        COPY_HISTORY_OLD,
        8.5,
        LoudnessPhaseHudColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + plot.size.x * 0.5 - 16.0, axis_y, 32.0, 12.0),
        COPY_HISTORY_MID,
        8.5,
        LoudnessPhaseHudColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + plot.size.x - 32.0, axis_y, 32.0, 12.0),
        COPY_HISTORY_NOW,
        8.5,
        LoudnessPhaseHudColors::draw2d(colors.scale_text),
    ));

    clamp_section(cmds, start, HUD_HISTORY_MAX_PRIMITIVES)
}

fn lufs_to_plot_y(lufs: f32, plot: Rect) -> f32 {
    let norm = normalize_lufs(lufs);
    plot.origin.y + (1.0 - norm) * plot.size.y
}

fn clamp_section(cmds: &mut Vec<Draw2dCommand>, start: usize, budget: usize) -> usize {
    let used = cmds.len().saturating_sub(start);
    if used > budget {
        cmds.truncate(start + budget);
        budget
    } else {
        used
    }
}
