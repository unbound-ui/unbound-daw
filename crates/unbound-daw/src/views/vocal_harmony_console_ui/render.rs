use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::vocal_harmony_console_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ALIGN_AXIS_END, COPY_ALIGN_AXIS_MID,
    COPY_ALIGN_AXIS_START, COPY_ALIGN_LEGEND_AFTER, COPY_ALIGN_LEGEND_BEFORE, COPY_ALIGN_PENDING,
    COPY_ALIGN_READY, COPY_BADGE_ENABLED, COPY_BADGE_MUTE, COPY_BADGE_SOLO, COPY_BTN_RUN_ALIGN,
    COPY_BTN_SNAP_ALL, COPY_LABEL_CORRECTION_STRENGTH, COPY_LABEL_NATURAL_DRIFT,
    COPY_LABEL_PITCH_TIGHTNESS, COPY_LABEL_RETUNE_SPEED, COPY_LABEL_SIBILANCE_SENS,
    COPY_LABEL_TIME_TIGHTNESS, COPY_LABEL_VIBRATO_PRESERVE, COPY_LEAD_BADGE, COPY_LEAD_GAIN,
    COPY_LEAD_SUBTITLE, COPY_LEAD_TITLE, COPY_SECTION_ALIGN, COPY_SECTION_MACRO,
    COPY_SECTION_MIXER, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, audition_mode_zh,
    format_follow_track_zh, format_formant_zh, format_gain_db_zh, format_guide_track_zh,
    format_interval_zh, format_key_summary_zh, format_mean_after_zh, format_mean_before_zh,
    format_pan_zh, format_percent_zh, format_retune_ms_zh, format_root_selector_zh,
    format_scale_selector_zh, format_tighten_ratio_zh, theme_name_zh, voice_role_zh,
};
use crate::views::vocal_harmony_console_ui::state::{
    AlignAuditionMode, ConsoleVoiceStripState, RETUNE_SPEED_MAX_MS, VOCAL_CONSOLE_MAX_PRIMITIVES,
    VOICE_FORMANT_MAX_CENTS, VOICE_GAIN_MAX_DB, VOICE_GAIN_MIN_DB, VocalHarmonyConsoleAction,
    VocalHarmonyConsoleLayout, VocalHarmonyConsoleState, VoiceStripLayout,
};
use crate::views::vocal_harmony_console_ui::theme_bridge::VocalHarmonyConsoleColors;

const fn console_key(name: &str) -> u64 {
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

pub const KEY_VOCAL_CONSOLE_ROOT: u64 = console_key("daw_vocal_harmony_console_root");
pub const KEY_VOCAL_CONSOLE_CANVAS: u64 = console_key("daw_vocal_harmony_console_canvas");

const METER_SEGMENTS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalHarmonyConsoleRenderStats {
    pub header_primitives: usize,
    pub macro_primitives: usize,
    pub mixer_primitives: usize,
    pub align_primitives: usize,
    pub total_primitives: usize,
}

pub struct VocalHarmonyConsoleHarnessApp {
    pub state: VocalHarmonyConsoleState,
    pub width: f32,
    pub height: f32,
}

impl VocalHarmonyConsoleHarnessApp {
    #[must_use]
    pub fn new(state: VocalHarmonyConsoleState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for VocalHarmonyConsoleHarnessApp {
    type State = VocalHarmonyConsoleState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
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
        let _ = build_vocal_harmony_console_view(state, self.width, self.height, builder);
    }
}

#[must_use]
pub fn render_vocal_harmony_console_with_stats(
    state: &VocalHarmonyConsoleState,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, VocalHarmonyConsoleRenderStats) {
    let layout = VocalHarmonyConsoleLayout::compute(width, height);
    let colors = VocalHarmonyConsoleColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(VOCAL_CONSOLE_MAX_PRIMITIVES);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let macro_start = cmds.len();
    push_macro_bar(&mut cmds, state, &layout, &colors);
    let macro_primitives = cmds.len().saturating_sub(macro_start);

    let mixer_start = cmds.len();
    push_mixer_section(&mut cmds, state, &layout, &colors);
    let mixer_primitives = cmds.len().saturating_sub(mixer_start);

    let align_start = cmds.len();
    push_align_panel(&mut cmds, state, &layout, &colors);
    let align_primitives = cmds.len().saturating_sub(align_start);

    cmds.truncate(VOCAL_CONSOLE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        VocalHarmonyConsoleRenderStats {
            header_primitives,
            macro_primitives,
            mixer_primitives,
            align_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn render_vocal_harmony_console(
    state: &VocalHarmonyConsoleState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_vocal_harmony_console_with_stats(state, width, height).0
}

pub fn build_vocal_harmony_console_view(
    state: &VocalHarmonyConsoleState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = VocalHarmonyConsoleLayout::compute(width, height);
    let colors = VocalHarmonyConsoleColors::for_theme(state.theme_id);
    let (cmds, stats) = render_vocal_harmony_console_with_stats(state, width, height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_VOCAL_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCAL_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_VOCAL_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_VOCAL_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_console_pointer(
    width: f32,
    height: f32,
    pointer_pos: Vec2,
) -> Option<VocalHarmonyConsoleAction> {
    let layout = VocalHarmonyConsoleLayout::compute(width, height);

    if VocalHarmonyConsoleLayout::rect_contains(layout.root_btn_rect, pointer_pos) {
        return Some(VocalHarmonyConsoleAction::CycleRootPitchClass);
    }
    if VocalHarmonyConsoleLayout::rect_contains(layout.scale_btn_rect, pointer_pos) {
        return Some(VocalHarmonyConsoleAction::CycleScalePreset);
    }
    if VocalHarmonyConsoleLayout::rect_contains(layout.snap_btn_rect, pointer_pos) {
        return Some(VocalHarmonyConsoleAction::SnapAllToScale);
    }

    for (idx, track) in layout.macro_slider_tracks.iter().enumerate() {
        let hit_rect = expand_rect(*track, 4.0, 10.0);
        if VocalHarmonyConsoleLayout::rect_contains(hit_rect, pointer_pos) {
            let norm = norm_x(*track, pointer_pos.x);
            let pct = (norm * 100.0).round() as u8;
            return match idx {
                0 => Some(VocalHarmonyConsoleAction::SetCorrectionStrength(pct)),
                1 => {
                    let ms = (norm * f32::from(RETUNE_SPEED_MAX_MS)).round() as u16;
                    Some(VocalHarmonyConsoleAction::SetRetuneSpeedMs(ms))
                }
                2 => Some(VocalHarmonyConsoleAction::SetVibratoPreserve(pct)),
                3 => Some(VocalHarmonyConsoleAction::SetNaturalDrift(pct)),
                _ => Some(VocalHarmonyConsoleAction::SetSibilanceSensitivity(pct)),
            };
        }
    }

    for (idx, strip) in layout.voice_strips.iter().enumerate() {
        let voice_index = idx as u8;
        if VocalHarmonyConsoleLayout::rect_contains(strip.enable_btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::ToggleVoiceEnabled(voice_index));
        }
        if VocalHarmonyConsoleLayout::rect_contains(strip.mute_btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::ToggleVoiceMute(voice_index));
        }
        if VocalHarmonyConsoleLayout::rect_contains(strip.solo_btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::ToggleVoiceSolo(voice_index));
        }
        if VocalHarmonyConsoleLayout::rect_contains(strip.interval_dec_btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::NudgeVoiceInterval {
                voice_index,
                delta: -1,
            });
        }
        if VocalHarmonyConsoleLayout::rect_contains(strip.interval_inc_btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::NudgeVoiceInterval {
                voice_index,
                delta: 1,
            });
        }
        let pan_hit = expand_rect(strip.pan_track_rect, 4.0, 8.0);
        if VocalHarmonyConsoleLayout::rect_contains(pan_hit, pointer_pos) {
            let pan = norm_x(strip.pan_track_rect, pointer_pos.x) * 2.0 - 1.0;
            return Some(VocalHarmonyConsoleAction::SetVoicePan { voice_index, pan });
        }
        let fader_hit = expand_rect(strip.fader_track_rect, 12.0, 4.0);
        if VocalHarmonyConsoleLayout::rect_contains(fader_hit, pointer_pos) {
            let norm_y = 1.0 - norm_y(strip.fader_track_rect, pointer_pos.y);
            let gain_db = VOICE_GAIN_MIN_DB + norm_y * (VOICE_GAIN_MAX_DB - VOICE_GAIN_MIN_DB);
            return Some(VocalHarmonyConsoleAction::SetVoiceGainDb {
                voice_index,
                gain_db,
            });
        }
    }

    if VocalHarmonyConsoleLayout::rect_contains(
        expand_rect(layout.align_time_track, 4.0, 10.0),
        pointer_pos,
    ) {
        let pct = (norm_x(layout.align_time_track, pointer_pos.x) * 100.0).round() as u8;
        return Some(VocalHarmonyConsoleAction::SetAlignTimeTightness(pct));
    }
    if VocalHarmonyConsoleLayout::rect_contains(
        expand_rect(layout.align_pitch_track, 4.0, 10.0),
        pointer_pos,
    ) {
        let pct = (norm_x(layout.align_pitch_track, pointer_pos.x) * 100.0).round() as u8;
        return Some(VocalHarmonyConsoleAction::SetAlignPitchTightness(pct));
    }
    if VocalHarmonyConsoleLayout::rect_contains(layout.align_run_btn, pointer_pos) {
        return Some(VocalHarmonyConsoleAction::RunMultitrackAlign);
    }
    for (idx, btn) in layout.align_audition_btns.iter().enumerate() {
        if VocalHarmonyConsoleLayout::rect_contains(*btn, pointer_pos) {
            return Some(VocalHarmonyConsoleAction::SetAlignAuditionMode(
                AlignAuditionMode::ALL[idx],
            ));
        }
    }

    None
}

fn expand_rect(rect: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(
        rect.origin.x - dx,
        rect.origin.y - dy,
        rect.size.x + dx * 2.0,
        rect.size.y + dy * 2.0,
    )
}

fn norm_x(rect: Rect, x: f32) -> f32 {
    let span = rect.size.x.max(1.0);
    ((x - rect.origin.x) / span).clamp(0.0, 1.0)
}

fn norm_y(rect: Rect, y: f32) -> f32 {
    let span = rect.size.y.max(1.0);
    ((y - rect.origin.y) / span).clamp(0.0, 1.0)
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyConsoleState,
    layout: &VocalHarmonyConsoleLayout,
    colors: &VocalHarmonyConsoleColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: VocalHarmonyConsoleColors::draw2d(colors.canvas_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.panel_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let hx = layout.header_rect.origin.x;
    let hy = layout.header_rect.origin.y;
    let hw = layout.header_rect.size.x;

    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 7.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 14.0, hy + 27.0, 340.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    let badge_h = 26.0_f32;
    let badge_y = hy + 11.0;

    let theme_w = 104.0_f32;
    let theme_rect = Rect::new(hx + hw - theme_w - 12.0, badge_y, theme_w, badge_h);
    push_pill(
        cmds,
        theme_rect,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        theme_name_zh(state.theme_id),
        11.0,
    );

    let align_badge_w = 96.0_f32;
    let align_rect = Rect::new(
        theme_rect.origin.x - align_badge_w - 8.0,
        badge_y,
        align_badge_w,
        badge_h,
    );
    let align_bg = if state.align_panel.aligned_ready {
        colors.status_success
    } else {
        colors.status_warning
    };
    let align_fg = colors.best_readable_text_on(align_bg);
    push_pill(
        cmds,
        align_rect,
        align_bg,
        colors.border_strong,
        align_fg,
        if state.align_panel.aligned_ready {
            COPY_ALIGN_READY
        } else {
            COPY_ALIGN_PENDING
        },
        11.0,
    );

    let key_w = 166.0_f32;
    let key_rect = Rect::new(align_rect.origin.x - key_w - 8.0, badge_y, key_w, badge_h);
    push_pill(
        cmds,
        key_rect,
        colors.card_bg,
        colors.accent_primary,
        colors.text_primary,
        &format_key_summary_zh(state.root_pc, state.scale_preset),
        11.0,
    );
}

fn push_macro_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyConsoleState,
    layout: &VocalHarmonyConsoleLayout,
    colors: &VocalHarmonyConsoleColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.macro_panel_rect,
        radii: [8.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.panel_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.macro_panel_rect.origin.x + 14.0,
            layout.macro_panel_rect.origin.y + 8.0,
            200.0,
            18.0,
        ),
        COPY_SECTION_MACRO,
        12.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    push_pill(
        cmds,
        layout.root_btn_rect,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &format_root_selector_zh(state.root_pc),
        11.5,
    );

    push_pill(
        cmds,
        layout.scale_btn_rect,
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
        &format_scale_selector_zh(state.scale_preset),
        11.5,
    );

    let snap_fg = colors.best_readable_text_on(colors.accent_primary);
    push_pill(
        cmds,
        layout.snap_btn_rect,
        colors.accent_primary,
        colors.focus_ring,
        snap_fg,
        COPY_BTN_SNAP_ALL,
        12.0,
    );

    let slider_specs: [(&str, String, f32); 5] = [
        (
            COPY_LABEL_CORRECTION_STRENGTH,
            format_percent_zh(state.correction_strength_pct),
            f32::from(state.correction_strength_pct.min(100)) / 100.0,
        ),
        (
            COPY_LABEL_RETUNE_SPEED,
            format_retune_ms_zh(state.retune_speed_ms),
            (f32::from(state.retune_speed_ms) / f32::from(RETUNE_SPEED_MAX_MS)).clamp(0.0, 1.0),
        ),
        (
            COPY_LABEL_VIBRATO_PRESERVE,
            format_percent_zh(state.vibrato_preserve_pct),
            f32::from(state.vibrato_preserve_pct.min(100)) / 100.0,
        ),
        (
            COPY_LABEL_NATURAL_DRIFT,
            format_percent_zh(state.natural_drift_pct),
            f32::from(state.natural_drift_pct.min(100)) / 100.0,
        ),
        (
            COPY_LABEL_SIBILANCE_SENS,
            format_percent_zh(state.sibilance_sensitivity_pct),
            f32::from(state.sibilance_sensitivity_pct.min(100)) / 100.0,
        ),
    ];

    for (idx, (label, readout, norm)) in slider_specs.iter().enumerate() {
        push_horizontal_slider(
            cmds,
            layout.macro_slider_tracks[idx],
            label,
            readout,
            *norm,
            colors.accent_primary,
            colors,
        );
    }
}

fn push_mixer_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyConsoleState,
    layout: &VocalHarmonyConsoleLayout,
    colors: &VocalHarmonyConsoleColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mixer_panel_rect,
        radii: [8.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.panel_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mixer_panel_rect.origin.x + 14.0,
            layout.mixer_panel_rect.origin.y + 8.0,
            260.0,
            18.0,
        ),
        COPY_SECTION_MIXER,
        12.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    push_lead_strip(cmds, state, layout, colors);

    for (idx, voice) in state.voices.iter().enumerate() {
        push_voice_strip(
            cmds,
            voice,
            &layout.voice_strips[idx],
            colors.voice_accents[idx],
            colors,
        );
    }
}

fn push_lead_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyConsoleState,
    layout: &VocalHarmonyConsoleLayout,
    colors: &VocalHarmonyConsoleColors,
) {
    let card = layout.lead_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.card_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            card.origin.x + 1.0,
            card.origin.y + 1.0,
            card.size.x - 2.0,
            4.0,
        ),
        radii: [2.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.lead_accent),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.lead_accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 10.0,
            card.size.x - 20.0,
            18.0,
        ),
        COPY_LEAD_TITLE,
        12.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 28.0,
            card.size.x - 20.0,
            14.0,
        ),
        COPY_LEAD_SUBTITLE,
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    let badge_rect = Rect::new(
        card.origin.x + 10.0,
        card.origin.y + 44.0,
        card.size.x - 20.0,
        18.0,
    );
    let badge_fg = colors.best_readable_text_on(colors.accent_primary);
    push_pill(
        cmds,
        badge_rect,
        colors.accent_primary,
        colors.control_border,
        badge_fg,
        COPY_LEAD_BADGE,
        10.0,
    );

    push_segmented_meter(cmds, layout.lead_meter_rect, state.lead_meter_level, colors);

    let gain_norm = ((state
        .lead_dry_gain_db
        .clamp(VOICE_GAIN_MIN_DB, VOICE_GAIN_MAX_DB)
        - VOICE_GAIN_MIN_DB)
        / (VOICE_GAIN_MAX_DB - VOICE_GAIN_MIN_DB))
        .clamp(0.0, 1.0);
    push_vertical_fader(
        cmds,
        layout.lead_fader_rect,
        gain_norm,
        colors.lead_accent,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + card.size.y - 28.0,
            card.size.x - 20.0,
            14.0,
        ),
        format!(
            "{}: {}",
            COPY_LEAD_GAIN,
            format_gain_db_zh(state.lead_dry_gain_db)
        ),
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));
}

fn push_voice_strip(
    cmds: &mut Vec<Draw2dCommand>,
    voice: &ConsoleVoiceStripState,
    strip: &VoiceStripLayout,
    accent: Rgba8,
    colors: &VocalHarmonyConsoleColors,
) {
    let card = strip.card_rect;
    let border = if voice.solo {
        colors.status_warning
    } else if voice.enabled && !voice.mute {
        colors.control_border
    } else {
        colors.border_subtle
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card,
        radii: [7.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.card_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(border),
        stroke_width: if voice.solo { 1.5 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            card.origin.x + 1.0,
            card.origin.y + 1.0,
            card.size.x - 2.0,
            4.0,
        ),
        radii: [2.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(accent),
        stroke: VocalHarmonyConsoleColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: if voice.enabled { 1.0 } else { 0.45 },
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + 10.0,
            card.size.x - 20.0,
            18.0,
        ),
        voice_role_zh(voice.voice_index),
        12.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    let en_bg = if voice.enabled {
        colors.status_success
    } else {
        colors.panel_bg
    };
    let en_fg = if voice.enabled {
        colors.best_readable_text_on(en_bg)
    } else {
        colors.text_secondary
    };
    push_pill(
        cmds,
        strip.enable_btn,
        en_bg,
        colors.control_border,
        en_fg,
        COPY_BADGE_ENABLED,
        10.5,
    );

    let mute_bg = if voice.mute {
        colors.status_danger
    } else {
        colors.panel_bg
    };
    let mute_fg = if voice.mute {
        colors.best_readable_text_on(mute_bg)
    } else {
        colors.text_secondary
    };
    push_pill(
        cmds,
        strip.mute_btn,
        mute_bg,
        colors.control_border,
        mute_fg,
        COPY_BADGE_MUTE,
        10.5,
    );

    let solo_bg = if voice.solo {
        colors.status_warning
    } else {
        colors.panel_bg
    };
    let solo_fg = if voice.solo {
        colors.best_readable_text_on(solo_bg)
    } else {
        colors.text_secondary
    };
    push_pill(
        cmds,
        strip.solo_btn,
        solo_bg,
        colors.control_border,
        solo_fg,
        COPY_BADGE_SOLO,
        10.5,
    );

    push_pill(
        cmds,
        strip.interval_dec_btn,
        colors.panel_bg,
        colors.control_border,
        colors.text_primary,
        "-",
        12.0,
    );
    push_pill(
        cmds,
        strip.interval_inc_btn,
        colors.panel_bg,
        colors.control_border,
        colors.text_primary,
        "+",
        12.0,
    );

    let interval_text_x = strip.interval_dec_btn.origin.x + strip.interval_dec_btn.size.x + 4.0;
    let interval_text_w = (strip.interval_inc_btn.origin.x - interval_text_x - 4.0).max(40.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            interval_text_x,
            strip.interval_dec_btn.origin.y + 4.0,
            interval_text_w,
            16.0,
        ),
        format_interval_zh(voice.interval_semitones),
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            strip.formant_bar_rect.origin.x,
            strip.formant_bar_rect.origin.y - 16.0,
            strip.formant_bar_rect.size.x,
            14.0,
        ),
        format_formant_zh(voice.formant_shift_cents),
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    let formant_norm = (f32::from(voice.formant_shift_cents) / f32::from(VOICE_FORMANT_MAX_CENTS))
        .clamp(-1.0, 1.0);
    push_bipolar_bar(cmds, strip.formant_bar_rect, formant_norm, accent, colors);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            strip.pan_track_rect.origin.x,
            strip.pan_track_rect.origin.y - 16.0,
            strip.pan_track_rect.size.x,
            14.0,
        ),
        format!("声像：{}", format_pan_zh(voice.pan)),
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));
    push_bipolar_bar(
        cmds,
        strip.pan_track_rect,
        voice.pan.clamp(-1.0, 1.0),
        colors.accent_primary,
        colors,
    );

    let effective_meter = if voice.enabled && !voice.mute {
        voice.meter_level
    } else {
        0.0
    };
    push_segmented_meter(cmds, strip.meter_rect, effective_meter, colors);

    let gain_norm = ((voice.gain_db.clamp(VOICE_GAIN_MIN_DB, VOICE_GAIN_MAX_DB)
        - VOICE_GAIN_MIN_DB)
        / (VOICE_GAIN_MAX_DB - VOICE_GAIN_MIN_DB))
        .clamp(0.0, 1.0);
    push_vertical_fader(cmds, strip.fader_track_rect, gain_norm, accent, colors);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.origin.x + 10.0,
            card.origin.y + card.size.y - 24.0,
            card.size.x - 20.0,
            14.0,
        ),
        format_gain_db_zh(voice.gain_db),
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));
}

fn push_align_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalHarmonyConsoleState,
    layout: &VocalHarmonyConsoleLayout,
    colors: &VocalHarmonyConsoleColors,
) {
    let panel = layout.align_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.panel_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 8.0, 260.0, 18.0),
        COPY_SECTION_ALIGN,
        12.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));

    let ap = &state.align_panel;
    let info_y = panel.origin.y + 32.0;
    let info_w = (layout.align_time_track.size.x - 8.0) * 0.5;
    push_pill(
        cmds,
        Rect::new(layout.align_time_track.origin.x, info_y, info_w, 24.0),
        colors.card_bg,
        colors.border_subtle,
        colors.text_primary,
        &format_guide_track_zh(ap.guide_track_index),
        10.5,
    );
    push_pill(
        cmds,
        Rect::new(
            layout.align_time_track.origin.x + info_w + 8.0,
            info_y,
            info_w,
            24.0,
        ),
        colors.card_bg,
        colors.border_subtle,
        colors.text_primary,
        &format_follow_track_zh(ap.follow_track_index, ap.track_count),
        10.5,
    );

    push_horizontal_slider(
        cmds,
        layout.align_time_track,
        COPY_LABEL_TIME_TIGHTNESS,
        &format_percent_zh(ap.time_tightness_pct),
        f32::from(ap.time_tightness_pct.min(100)) / 100.0,
        colors.accent_primary,
        colors,
    );

    push_horizontal_slider(
        cmds,
        layout.align_pitch_track,
        COPY_LABEL_PITCH_TIGHTNESS,
        &format_percent_zh(ap.pitch_tightness_pct),
        f32::from(ap.pitch_tightness_pct.min(100)) / 100.0,
        colors.status_success,
        colors,
    );

    let run_fg = colors.best_readable_text_on(colors.accent_primary);
    push_pill(
        cmds,
        layout.align_run_btn,
        colors.accent_primary,
        colors.focus_ring,
        run_fg,
        COPY_BTN_RUN_ALIGN,
        12.0,
    );

    for (idx, mode) in AlignAuditionMode::ALL.iter().enumerate() {
        let active = ap.audition_mode == *mode;
        let bg = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let fg = if active {
            colors.best_readable_text_on(bg)
        } else {
            colors.text_primary
        };
        let border = if active {
            colors.focus_ring
        } else {
            colors.control_border
        };
        push_pill(
            cmds,
            layout.align_audition_btns[idx],
            bg,
            border,
            fg,
            audition_mode_zh(*mode),
            11.0,
        );
    }

    let chart = layout.align_chart_rect;
    let stat_y = panel.origin.y + 32.0;
    let stat_w = (chart.size.x - 16.0) / 3.0;
    push_pill(
        cmds,
        Rect::new(chart.origin.x, stat_y, stat_w, 26.0),
        colors.card_bg,
        colors.align_before_bar,
        colors.text_primary,
        &format_mean_before_zh(ap.mean_before_ms),
        10.5,
    );
    push_pill(
        cmds,
        Rect::new(chart.origin.x + stat_w + 8.0, stat_y, stat_w, 26.0),
        colors.card_bg,
        colors.align_after_bar,
        colors.text_primary,
        &format_mean_after_zh(ap.mean_after_ms),
        10.5,
    );
    let ratio_bg = colors.status_success;
    let ratio_fg = colors.best_readable_text_on(ratio_bg);
    push_pill(
        cmds,
        Rect::new(chart.origin.x + (stat_w + 8.0) * 2.0, stat_y, stat_w, 26.0),
        ratio_bg,
        colors.border_strong,
        ratio_fg,
        &format_tighten_ratio_zh(ap.mean_before_ms, ap.mean_after_ms),
        10.5,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart,
        radii: [6.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.canvas_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_y = chart.origin.y + chart.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(chart.origin.x + 8.0, center_y),
        end: Vec2::new(chart.origin.x + chart.size.x - 8.0, center_y),
        color: VocalHarmonyConsoleColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.85,
    });

    let inner_x = chart.origin.x + 12.0;
    let inner_w = (chart.size.x - 24.0).max(64.0);
    let max_half_h = (chart.size.y * 0.42).max(12.0);
    let slot_w = inner_w / 16.0;
    let bar_w = (slot_w * 0.34).clamp(4.0, 14.0);

    for idx in 0..16 {
        let sx = inner_x + idx as f32 * slot_w + slot_w * 0.14;
        let b_norm = (ap.transient_offsets_before[idx] / 50.0).clamp(-1.0, 1.0);
        let a_norm = (ap.transient_offsets_after[idx] / 50.0).clamp(-1.0, 1.0);

        let b_h = (b_norm.abs() * max_half_h).max(2.0);
        let b_y = if b_norm >= 0.0 {
            center_y - b_h
        } else {
            center_y
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx, b_y, bar_w, b_h),
            fill: VocalHarmonyConsoleColors::draw2d_alpha(colors.align_before_bar, 195),
            stroke: VocalHarmonyConsoleColors::draw2d(colors.align_before_bar),
            stroke_width: 0.5,
            opacity: 0.9,
        });

        let a_h = (a_norm.abs() * max_half_h).max(2.0);
        let a_y = if a_norm >= 0.0 {
            center_y - a_h
        } else {
            center_y
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sx + bar_w + 2.0, a_y, bar_w, a_h),
            fill: VocalHarmonyConsoleColors::draw2d(colors.align_after_bar),
            stroke: VocalHarmonyConsoleColors::draw2d(colors.align_after_bar),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }

    let footer_y = chart.origin.y + chart.size.y + 6.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(chart.origin.x, footer_y, 60.0, 14.0),
        COPY_ALIGN_AXIS_START,
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(chart.origin.x + chart.size.x * 0.45, footer_y, 60.0, 14.0),
        COPY_ALIGN_AXIS_MID,
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(chart.origin.x + chart.size.x - 54.0, footer_y, 54.0, 14.0),
        COPY_ALIGN_AXIS_END,
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    let legend_x = chart.origin.x + 76.0;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(legend_x, footer_y + 3.0, 10.0, 8.0),
        fill: VocalHarmonyConsoleColors::draw2d(colors.align_before_bar),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.align_before_bar),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend_x + 14.0, footer_y, 110.0, 14.0),
        COPY_ALIGN_LEGEND_BEFORE,
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    let legend2_x = chart.origin.x + chart.size.x * 0.58;
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(legend2_x, footer_y + 3.0, 10.0, 8.0),
        fill: VocalHarmonyConsoleColors::draw2d(colors.align_after_bar),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.align_after_bar),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(legend2_x + 14.0, footer_y, 110.0, 14.0),
        COPY_ALIGN_LEGEND_AFTER,
        10.0,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    label: &str,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(fill),
        stroke: VocalHarmonyConsoleColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let text_y = rect.origin.y + ((rect.size.y - font_size) * 0.45).max(2.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            text_y,
            (rect.size.x - 12.0).max(8.0),
            (rect.size.y - 4.0).max(10.0),
        ),
        label,
        font_size,
        VocalHarmonyConsoleColors::draw2d(text_color),
    ));
}

fn push_horizontal_slider(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    label: &str,
    readout: &str,
    norm: f32,
    fill_color: Rgba8,
    colors: &VocalHarmonyConsoleColors,
) {
    let clamped = norm.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x,
            track.origin.y - 18.0,
            track.size.x * 0.65,
            14.0,
        ),
        label,
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x + track.size.x * 0.62,
            track.origin.y - 18.0,
            track.size.x * 0.38,
            14.0,
        ),
        readout,
        10.5,
        VocalHarmonyConsoleColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.meter_track_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let fill_w = (track.size.x * clamped).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [4.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(fill_color),
        stroke: VocalHarmonyConsoleColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let knob_x = (track.origin.x + track.size.x * clamped)
        .clamp(track.origin.x + 5.0, track.origin.x + track.size.x - 5.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(knob_x, track.origin.y + track.size.y * 0.5),
        radius: 5.5,
        fill: VocalHarmonyConsoleColors::draw2d(colors.text_primary),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

fn push_bipolar_bar(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    value_norm: f32,
    fill_color: Rgba8,
    colors: &VocalHarmonyConsoleColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [3.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.meter_track_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let mid_x = track.origin.x + track.size.x * 0.5;
    let clamped = value_norm.clamp(-1.0, 1.0);
    let span = (clamped.abs() * (track.size.x * 0.5)).max(2.0);
    let fill_x = if clamped >= 0.0 { mid_x } else { mid_x - span };
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            fill_x,
            track.origin.y + 1.0,
            span,
            (track.size.y - 2.0).max(2.0),
        ),
        fill: VocalHarmonyConsoleColors::draw2d(fill_color),
        stroke: VocalHarmonyConsoleColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, track.origin.y),
        end: Vec2::new(mid_x, track.origin.y + track.size.y),
        color: VocalHarmonyConsoleColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 1.0,
    });
}

fn push_segmented_meter(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    level: f32,
    colors: &VocalHarmonyConsoleColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.meter_track_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let clamped = level.clamp(0.0, 1.0);
    let seg_gap = 2.0_f32;
    let inner_h = (rect.size.y - 6.0).max(20.0);
    let seg_h =
        ((inner_h - seg_gap * (METER_SEGMENTS as f32 - 1.0)) / METER_SEGMENTS as f32).max(2.0);
    let active_count = (clamped * METER_SEGMENTS as f32).round() as usize;

    for idx in 0..METER_SEGMENTS {
        let seg_y =
            rect.origin.y + rect.size.y - 3.0 - (idx as f32 + 1.0) * seg_h - idx as f32 * seg_gap;
        let lit = idx < active_count;
        let seg_color = if !lit {
            colors.meter_segment_off
        } else if idx >= METER_SEGMENTS - 2 {
            colors.meter_red
        } else if idx >= METER_SEGMENTS - 4 {
            colors.meter_yellow
        } else {
            colors.meter_green
        };
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 3.0,
                seg_y,
                (rect.size.x - 6.0).max(4.0),
                seg_h,
            ),
            fill: VocalHarmonyConsoleColors::draw2d(seg_color),
            stroke: VocalHarmonyConsoleColors::draw2d(seg_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_vertical_fader(
    cmds: &mut Vec<Draw2dCommand>,
    track: Rect,
    norm: f32,
    accent: Rgba8,
    colors: &VocalHarmonyConsoleColors,
) {
    let clamped = norm.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [4.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.meter_track_bg),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let fill_h = (track.size.y * clamped).max(2.0);
    let fill_y = track.origin.y + track.size.y - fill_h;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, fill_y, track.size.x, fill_h),
        radii: [4.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(accent),
        stroke: VocalHarmonyConsoleColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let cap_h = 12.0_f32;
    let cap_w = 24.0_f32;
    let cap_y = (fill_y - cap_h * 0.5).clamp(track.origin.y, track.origin.y + track.size.y - cap_h);
    let cap_x = track.origin.x + (track.size.x - cap_w) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(cap_x, cap_y, cap_w, cap_h),
        radii: [3.0; 4],
        fill: VocalHarmonyConsoleColors::draw2d(colors.text_primary),
        stroke: VocalHarmonyConsoleColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
}
