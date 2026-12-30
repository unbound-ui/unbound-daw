use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::physical_exciter_panel_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_AUDITION_MAIN, COPY_BTN_AUDITION_SHORT,
    COPY_CURVE_TITLE, COPY_FOOTER_HINT, COPY_MACRO_BODY_MIX, COPY_MACRO_BODY_SIZE,
    COPY_MACRO_DISPERSION, COPY_MACRO_HF_DAMPING, COPY_PANEL_TITLE, COPY_PARAM_BOW_POS,
    COPY_PARAM_BOW_PRESSURE, COPY_PARAM_BOW_ROSIN, COPY_PARAM_BOW_VELOCITY,
    COPY_PARAM_BREATH_NOISE, COPY_PARAM_MALLET_FORCE, COPY_PARAM_MALLET_HARDNESS,
    COPY_PARAM_MALLET_MASS, COPY_PARAM_MALLET_POS, COPY_PARAM_PLUCK_DECAY, COPY_PARAM_PLUCK_POS,
    COPY_PARAM_PLUCK_STIFFNESS, COPY_PARAM_PLUCK_WIDTH, COPY_PARAM_REED_POS,
    COPY_PARAM_REED_PRESSURE, COPY_PARAM_REED_STIFFNESS, COPY_SECTION_BODY_MACRO,
    COPY_SECTION_EXCITER, COPY_SECTION_PRESETS, COPY_STATUS_AUDITION_ACTIVE,
    COPY_STATUS_AUDITION_IDLE, body_kind_label, category_filter_label, exciter_kind_desc,
    exciter_kind_label, format_active_patch_subtitle, format_audition_summary,
    format_decay_seconds, format_percent, format_preset_count, format_topology_badge,
};
use crate::views::physical_exciter_panel_ui::state::{
    AcousticBodyKind, Draw2dContext, ExciterKind, PhysicalExciterPanelLayout,
    PhysicalExciterPanelRenderStats, PhysicalExciterPanelState, PhysicalPresetCategoryFilter,
};
use crate::views::physical_exciter_panel_ui::theme::PhysicalExciterStyle;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn canvas_key(name: &str) -> u64 {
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

pub const KEY_PHYSICAL_EXCITER_PANEL_ROOT: u64 = canvas_key("daw_physical_exciter_panel_root");
pub const KEY_PHYSICAL_EXCITER_PANEL_CANVAS: u64 = canvas_key("daw_physical_exciter_panel_canvas");

fn push_pill(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    active: bool,
    active_palette: (Rgba8, Rgba8),
    font_size: f32,
    style: &PhysicalExciterStyle,
) {
    let (fill, stroke, text_color) = if active {
        (active_palette.0, active_palette.0, active_palette.1)
    } else {
        (style.card_bg, style.control_border, style.text_primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: PhysicalExciterStyle::draw2d(fill),
        stroke: PhysicalExciterStyle::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size) * 0.42).max(2.0),
            (rect.size.x - 12.0).max(16.0),
            font_size + 5.0,
        ),
        label,
        font_size,
        PhysicalExciterStyle::draw2d(text_color),
    ));
}

fn push_header(
    state: &PhysicalExciterPanelState,
    rect: Rect,
    style: &PhysicalExciterStyle,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.panel_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let btn_w = 106.0;
    let status_w = 112.0;
    let right_x = rect.origin.x + rect.size.x - 12.0;
    let btn_rect = Rect::new(right_x - btn_w, rect.origin.y + 11.0, btn_w, 32.0);
    let status_rect = Rect::new(
        btn_rect.origin.x - 10.0 - status_w,
        rect.origin.y + 11.0,
        status_w,
        32.0,
    );
    let title_max_w = (status_rect.origin.x - rect.origin.x - 24.0).max(180.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 7.0, title_max_w, 20.0),
        COPY_PANEL_TITLE,
        15.0,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
    let subtitle = format_active_patch_subtitle(
        &state.patch.name_zh,
        state.patch.exciter.kind,
        state.patch.resonator_kind,
        state.patch.body.kind,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 29.0,
            title_max_w,
            17.0,
        ),
        &subtitle,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: status_rect,
        radii: [6.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.card_bg),
        stroke: PhysicalExciterStyle::draw2d(style.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let led_color = if state.preview_active {
        style.status_success
    } else {
        style.meter_off
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            status_rect.origin.x + 14.0,
            status_rect.origin.y + status_rect.size.y * 0.5,
        ),
        radius: 4.5,
        fill: PhysicalExciterStyle::draw2d(led_color),
        stroke: PhysicalExciterStyle::draw2d(style.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let status_label = if state.preview_active {
        COPY_STATUS_AUDITION_ACTIVE
    } else {
        COPY_STATUS_AUDITION_IDLE
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            status_rect.origin.x + 24.0,
            status_rect.origin.y + 8.0,
            status_rect.size.x - 30.0,
            16.0,
        ),
        status_label,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));

    push_pill(
        cmds,
        btn_rect,
        COPY_BTN_AUDITION_MAIN,
        true,
        (style.accent_primary, style.text_on_accent),
        12.5,
        style,
    );

    cmds.len() - start
}

fn exciter_profile_sample(state: &PhysicalExciterPanelState, t: f32) -> f32 {
    let e = &state.patch.exciter;
    match e.kind {
        ExciterKind::Mallet => {
            let width = 0.14 + (1.0 - e.mallet_hardness) * 0.24;
            let center = 0.18 + e.mallet_mass * 0.10;
            let d = (t - center) / width;
            ((-d * d * 2.6).exp() * (0.35 + e.mallet_force * 0.65)).clamp(0.0, 1.0)
        }
        ExciterKind::Pluck => {
            let release = 0.12 + e.pluck_width * 0.18;
            if t < release {
                (t / release * (0.5 + e.pluck_stiffness * 0.5)).clamp(0.0, 1.0)
            } else {
                let tail = (t - release) / (1.0 - release).max(0.05);
                let decay_rate =
                    1.6 + (1.0 - (state.patch.decay_seconds / 16.0).clamp(0.0, 1.0)) * 3.0;
                ((-tail * decay_rate).exp() * (0.5 + e.pluck_stiffness * 0.5)).clamp(0.0, 1.0)
            }
        }
        ExciterKind::Bow => {
            let ramp = (t / 0.22).min(1.0);
            let ripple = (t * 28.0).sin() * 0.08 * e.bow_rosin_friction;
            (ramp * (0.35 + e.bow_pressure * 0.35 + e.bow_velocity * 0.22) + ripple)
                .clamp(0.05, 0.98)
        }
        ExciterKind::BlownReed => {
            let ramp = (t / 0.16).min(1.0);
            let flutter = (t * 22.0).sin() * (0.04 + e.breath_noise_level * 0.12);
            let breath = 0.32 + e.reed_air_pressure * 0.44 + (1.0 - e.reed_stiffness) * 0.14;
            (ramp * breath + flutter).clamp(0.05, 0.98)
        }
    }
}

fn push_knob_card(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    value_norm: f32,
    value_text: &str,
    accent: Rgba8,
    style: &PhysicalExciterStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.card_bg),
        stroke: PhysicalExciterStyle::draw2d(style.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            rect.size.x - 16.0,
            16.0,
        ),
        label,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    let norm = value_norm.clamp(0.0, 1.0);
    let dial_r = ((rect.size.y - 54.0) * 0.42).clamp(15.0, 24.0);
    let center = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + 24.0 + dial_r + 2.0,
    );
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: dial_r,
        fill: PhysicalExciterStyle::draw2d(style.overlay_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_strong),
        stroke_width: 2.0,
        opacity: 1.0,
    });

    let start_angle = 2.356_194_5_f32;
    let sweep = 4.712_389_f32;
    let angle = start_angle + norm * sweep;
    let tip = Vec2::new(
        center.x + angle.cos() * (dial_r - 3.5),
        center.y + angle.sin() * (dial_r - 3.5),
    );
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: tip,
        color: PhysicalExciterStyle::draw2d(accent),
        width: 2.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: 3.0,
        fill: PhysicalExciterStyle::draw2d(accent),
        stroke: PhysicalExciterStyle::draw2d(accent),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let bar_y = rect.origin.y + rect.size.y - 12.0;
    let bar_x = rect.origin.x + 10.0;
    let bar_w = (rect.size.x - 20.0).max(24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 5.0),
        radii: [2.5; 4],
        fill: PhysicalExciterStyle::draw2d(style.meter_track),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, (bar_w * norm).max(3.0), 5.0),
        radii: [2.5; 4],
        fill: PhysicalExciterStyle::draw2d(accent),
        stroke: PhysicalExciterStyle::draw2d(accent),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, bar_y - 17.0, rect.size.x - 16.0, 15.0),
        value_text,
        12.0,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
}

fn push_horizontal_slider(
    cmds: &mut Draw2dContext,
    rect: Rect,
    label: &str,
    value_norm: f32,
    value_text: &str,
    accent: Rgba8,
    style: &PhysicalExciterStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.card_bg),
        stroke: PhysicalExciterStyle::draw2d(style.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let pad_x = 10.0;
    let val_w = 54.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + pad_x,
            rect.origin.y + 6.0,
            (rect.size.x - pad_x * 2.0 - val_w).max(40.0),
            15.0,
        ),
        label,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - pad_x - val_w,
            rect.origin.y + 6.0,
            val_w,
            15.0,
        ),
        value_text,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    let norm = value_norm.clamp(0.0, 1.0);
    let track_x = rect.origin.x + pad_x;
    let track_w = (rect.size.x - pad_x * 2.0).max(32.0);
    let track_y = rect.origin.y + rect.size.y - 14.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, 6.0),
        radii: [3.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.meter_track),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, (track_w * norm).max(4.0), 6.0),
        radii: [3.0; 4],
        fill: PhysicalExciterStyle::draw2d(accent),
        stroke: PhysicalExciterStyle::draw2d(accent),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(track_x + track_w * norm, track_y + 3.0),
        radius: 5.5,
        fill: PhysicalExciterStyle::draw2d(style.text_on_accent),
        stroke: PhysicalExciterStyle::draw2d(accent),
        stroke_width: 2.0,
        opacity: 1.0,
    });
}

fn push_exciter_area(
    state: &PhysicalExciterPanelState,
    rect: Rect,
    style: &PhysicalExciterStyle,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.panel_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(200.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 9.0, inner_w * 0.55, 18.0),
        COPY_SECTION_EXCITER,
        13.5,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 28.0, inner_w, 15.0),
        exciter_kind_desc(state.patch.exciter.kind),
        11.0,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    let tab_y = rect.origin.y + 48.0;
    let tab_h = 28.0;
    let tab_gap = 8.0;
    let tab_w = ((inner_w - tab_gap * 3.0) / 4.0).max(48.0);
    for (idx, kind) in ExciterKind::ALL.iter().enumerate() {
        let tx = inner_x + idx as f32 * (tab_w + tab_gap);
        push_pill(
            cmds,
            Rect::new(tx, tab_y, tab_w, tab_h),
            exciter_kind_label(*kind),
            *kind == state.patch.exciter.kind,
            (style.accent_primary, style.text_on_accent),
            12.0,
            style,
        );
    }

    let scope_y = tab_y + tab_h + 10.0;
    let scope_h = ((rect.size.y - 210.0).clamp(52.0, 74.0)).floor();
    let scope_rect = Rect::new(inner_x, scope_y, inner_w, scope_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: scope_rect,
        radii: [6.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.lcd_bg),
        stroke: PhysicalExciterStyle::draw2d(style.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            scope_rect.origin.x + 8.0,
            scope_rect.origin.y + 4.0,
            140.0,
            14.0,
        ),
        COPY_CURVE_TITLE,
        10.5,
        PhysicalExciterStyle::draw2d(style.lcd_digits),
    ));
    let plot_x = scope_rect.origin.x + 10.0;
    let plot_w = (scope_rect.size.x - 20.0).max(80.0);
    let plot_top = scope_rect.origin.y + 19.0;
    let plot_h = (scope_rect.size.y - 26.0).max(18.0);
    let base_y = plot_top + plot_h;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, base_y),
        end: Vec2::new(plot_x + plot_w, base_y),
        color: PhysicalExciterStyle::draw2d(style.border_subtle),
        width: 1.0,
        opacity: 1.0,
    });
    let segments = 16usize;
    let mut prev = Vec2::new(plot_x, base_y - exciter_profile_sample(state, 0.0) * plot_h);
    for step in 1..=segments {
        let t = step as f32 / segments as f32;
        let curr = Vec2::new(
            plot_x + t * plot_w,
            base_y - exciter_profile_sample(state, t) * plot_h,
        );
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: curr,
            color: PhysicalExciterStyle::draw2d(style.lcd_digits),
            width: 2.0,
            opacity: 1.0,
        });
        prev = curr;
    }

    let pos_h = 44.0;
    let pos_y = rect.origin.y + rect.size.y - pad - pos_h;
    let knobs_y = scope_y + scope_h + 10.0;
    let knobs_h = (pos_y - knobs_y - 10.0).max(84.0);
    let knob_gap = 10.0;
    let knob_w = ((inner_w - knob_gap * 2.0) / 3.0).max(70.0);

    let e = &state.patch.exciter;
    let (k1, k2, k3, pos_label) = match e.kind {
        ExciterKind::Mallet => (
            (
                COPY_PARAM_MALLET_HARDNESS,
                e.mallet_hardness,
                format_percent(e.mallet_hardness),
            ),
            (
                COPY_PARAM_MALLET_MASS,
                e.mallet_mass,
                format_percent(e.mallet_mass),
            ),
            (
                COPY_PARAM_MALLET_FORCE,
                e.mallet_force,
                format_percent(e.mallet_force),
            ),
            COPY_PARAM_MALLET_POS,
        ),
        ExciterKind::Pluck => (
            (
                COPY_PARAM_PLUCK_STIFFNESS,
                e.pluck_stiffness,
                format_percent(e.pluck_stiffness),
            ),
            (
                COPY_PARAM_PLUCK_WIDTH,
                e.pluck_width,
                format_percent(e.pluck_width),
            ),
            (
                COPY_PARAM_PLUCK_DECAY,
                ((state.patch.decay_seconds - 0.1) / 15.9).clamp(0.0, 1.0),
                format_decay_seconds(state.patch.decay_seconds),
            ),
            COPY_PARAM_PLUCK_POS,
        ),
        ExciterKind::Bow => (
            (
                COPY_PARAM_BOW_PRESSURE,
                e.bow_pressure,
                format_percent(e.bow_pressure),
            ),
            (
                COPY_PARAM_BOW_VELOCITY,
                e.bow_velocity,
                format_percent(e.bow_velocity),
            ),
            (
                COPY_PARAM_BOW_ROSIN,
                e.bow_rosin_friction,
                format_percent(e.bow_rosin_friction),
            ),
            COPY_PARAM_BOW_POS,
        ),
        ExciterKind::BlownReed => (
            (
                COPY_PARAM_REED_PRESSURE,
                e.reed_air_pressure,
                format_percent(e.reed_air_pressure),
            ),
            (
                COPY_PARAM_REED_STIFFNESS,
                e.reed_stiffness,
                format_percent(e.reed_stiffness),
            ),
            (
                COPY_PARAM_BREATH_NOISE,
                e.breath_noise_level,
                format_percent(e.breath_noise_level),
            ),
            COPY_PARAM_REED_POS,
        ),
    };

    let knobs = [k1, k2, k3];
    for (idx, (label, norm, text)) in knobs.iter().enumerate() {
        let kx = inner_x + idx as f32 * (knob_w + knob_gap);
        push_knob_card(
            cmds,
            Rect::new(kx, knobs_y, knob_w, knobs_h),
            label,
            *norm,
            text,
            style.accent_primary,
            style,
        );
    }

    push_horizontal_slider(
        cmds,
        Rect::new(inner_x, pos_y, inner_w, pos_h),
        pos_label,
        ((e.excitation_position - 0.05) / 0.90).clamp(0.0, 1.0),
        &format_percent(e.excitation_position),
        style.accent_primary,
        style,
    );

    cmds.len() - start
}

fn push_body_macro_area(
    state: &PhysicalExciterPanelState,
    rect: Rect,
    style: &PhysicalExciterStyle,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.panel_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(200.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 9.0, inner_w * 0.65, 18.0),
        COPY_SECTION_BODY_MACRO,
        13.5,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
    let active_body_text = body_kind_label(state.patch.body.kind);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + inner_w - 110.0, rect.origin.y + 10.0, 110.0, 16.0),
        active_body_text,
        11.5,
        PhysicalExciterStyle::draw2d(style.accent_primary),
    ));

    let row1_y = rect.origin.y + 34.0;
    let pill_h = 28.0;
    let pill_gap = 8.0;
    let row1_w = ((inner_w - pill_gap * 3.0) / 4.0).max(52.0);
    for (idx, kind) in AcousticBodyKind::ALL[0..4].iter().enumerate() {
        let px = inner_x + idx as f32 * (row1_w + pill_gap);
        push_pill(
            cmds,
            Rect::new(px, row1_y, row1_w, pill_h),
            body_kind_label(*kind),
            *kind == state.patch.body.kind,
            (style.accent_primary, style.text_on_accent),
            11.5,
            style,
        );
    }

    let row2_y = row1_y + pill_h + 8.0;
    let row2_w = ((inner_w - pill_gap * 2.0) / 3.0).max(64.0);
    for (idx, kind) in AcousticBodyKind::ALL[4..7].iter().enumerate() {
        let px = inner_x + idx as f32 * (row2_w + pill_gap);
        push_pill(
            cmds,
            Rect::new(px, row2_y, row2_w, pill_h),
            body_kind_label(*kind),
            *kind == state.patch.body.kind,
            (style.accent_primary, style.text_on_accent),
            11.5,
            style,
        );
    }

    let macro_top = row2_y + pill_h + 12.0;
    let macro_total_h = (rect.origin.y + rect.size.y - pad - macro_top).max(96.0);
    let macro_gap = 10.0;
    let macro_w = ((inner_w - macro_gap) * 0.5).max(90.0);
    let macro_h = ((macro_total_h - macro_gap) * 0.5).max(42.0);

    let macros = [
        (
            COPY_MACRO_BODY_SIZE,
            state.patch.body.size,
            style.category_plucked,
        ),
        (
            COPY_MACRO_HF_DAMPING,
            state.patch.high_freq_damping,
            style.category_bowed,
        ),
        (
            COPY_MACRO_DISPERSION,
            state.patch.dispersion_amount,
            style.category_percussion,
        ),
        (
            COPY_MACRO_BODY_MIX,
            state.patch.body.coupling_mix,
            style.category_wind,
        ),
    ];

    for (idx, (label, val, accent)) in macros.iter().enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let mx = inner_x + col * (macro_w + macro_gap);
        let my = macro_top + row * (macro_h + macro_gap);
        push_horizontal_slider(
            cmds,
            Rect::new(mx, my, macro_w, macro_h),
            label,
            *val,
            &format_percent(*val),
            *accent,
            style,
        );
    }

    cmds.len() - start
}

fn push_preset_browser_area(
    state: &PhysicalExciterPanelState,
    rect: Rect,
    style: &PhysicalExciterStyle,
    cmds: &mut Draw2dContext,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.panel_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.size.x - pad * 2.0).max(200.0);
    let filtered = state.filtered_presets();

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 9.0, inner_w - 110.0, 18.0),
        COPY_SECTION_PRESETS,
        13.5,
        PhysicalExciterStyle::draw2d(style.text_primary),
    ));
    let count_text = format_preset_count(filtered.len(), state.presets.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + inner_w - 108.0, rect.origin.y + 10.0, 108.0, 16.0),
        &count_text,
        11.5,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    let filter_y = rect.origin.y + 34.0;
    let filter_h = 28.0;
    let filter_gap = 6.0;
    let filter_w = ((inner_w - filter_gap * 4.0) / 5.0).max(38.0);
    for (idx, filter) in PhysicalPresetCategoryFilter::ALL.iter().enumerate() {
        let fx = inner_x + idx as f32 * (filter_w + filter_gap);
        push_pill(
            cmds,
            Rect::new(fx, filter_y, filter_w, filter_h),
            category_filter_label(*filter),
            *filter == state.category_filter,
            (style.category_accent(*filter), style.text_on_accent),
            11.5,
            style,
        );
    }

    let footer_h = 26.0;
    let footer_y = rect.origin.y + rect.size.y - pad - footer_h;
    let grid_top = filter_y + filter_h + 10.0;
    let grid_h = (footer_y - grid_top - 8.0).max(240.0);
    let col_gap = 8.0;
    let row_gap = 8.0;
    let card_w = ((inner_w - col_gap) * 0.5).max(96.0);
    let card_h = ((grid_h - row_gap * 5.0) / 6.0).max(36.0);

    for (idx, preset) in filtered.iter().take(12).enumerate() {
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let cx = inner_x + col * (card_w + col_gap);
        let cy = grid_top + row * (card_h + row_gap);
        let card_rect = Rect::new(cx, cy, card_w, card_h);
        let selected = preset.id == state.selected_preset_id;
        let cat_color = style.category_accent(preset.category);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: PhysicalExciterStyle::draw2d(if selected {
                style.selection_fill
            } else {
                style.card_bg
            }),
            stroke: PhysicalExciterStyle::draw2d(if selected {
                style.selection_border
            } else {
                style.control_border
            }),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx + 3.0, cy + 6.0, 3.5, (card_h - 12.0).max(12.0)),
            radii: [2.0; 4],
            fill: PhysicalExciterStyle::draw2d(cat_color),
            stroke: PhysicalExciterStyle::draw2d(cat_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let btn_w = 42.0;
        let btn_h = 22.0;
        let btn_rect = Rect::new(cx + card_w - btn_w - 6.0, cy + 6.0, btn_w, btn_h);
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 12.0, cy + 7.0, (card_w - btn_w - 22.0).max(40.0), 17.0),
            &preset.name_zh,
            12.0,
            PhysicalExciterStyle::draw2d(style.text_primary),
        ));

        push_pill(
            cmds,
            btn_rect,
            COPY_BTN_AUDITION_SHORT,
            selected && state.preview_active,
            (style.accent_primary, style.text_on_accent),
            10.5,
            style,
        );

        let topo =
            format_topology_badge(preset.exciter.kind, preset.resonator_kind, preset.body.kind);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cx + 12.0,
                cy + card_h - 21.0,
                (card_w - 20.0).max(60.0),
                15.0,
            ),
            &topo,
            10.0,
            PhysicalExciterStyle::draw2d(style.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, footer_y, inner_w, footer_h),
        radii: [5.0; 4],
        fill: PhysicalExciterStyle::draw2d(style.overlay_bg),
        stroke: PhysicalExciterStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let footer_text = if state.preview_active {
        format_audition_summary(
            state.preview_active,
            state.last_audition_pitch,
            state.audition_trigger_count,
        )
    } else {
        String::from(COPY_FOOTER_HINT)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + 8.0, footer_y + 5.0, inner_w - 16.0, 15.0),
        &footer_text,
        10.5,
        PhysicalExciterStyle::draw2d(style.text_secondary),
    ));

    cmds.len() - start
}

pub struct PhysicalExciterPanelView;

impl PhysicalExciterPanelView {
    #[must_use]
    pub fn render_with_stats(
        cmds: &mut Draw2dContext,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &PhysicalExciterPanelState,
    ) -> PhysicalExciterPanelRenderStats {
        let style = PhysicalExciterStyle::from_tokens(theme);
        let layout = PhysicalExciterPanelLayout::compute(rect);

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [0.0; 4],
            fill: PhysicalExciterStyle::draw2d(style.canvas_bg),
            stroke: PhysicalExciterStyle::draw2d(style.canvas_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header_primitives = push_header(state, layout.header_rect, &style, cmds);
        let exciter_area_primitives = push_exciter_area(state, layout.exciter_rect, &style, cmds);
        let body_macro_area_primitives =
            push_body_macro_area(state, layout.body_macro_rect, &style, cmds);
        let preset_browser_area_primitives =
            push_preset_browser_area(state, layout.preset_browser_rect, &style, cmds);

        PhysicalExciterPanelRenderStats {
            header_primitives,
            exciter_area_primitives,
            body_macro_area_primitives,
            preset_browser_area_primitives,
            total_primitives: cmds.len(),
        }
    }
}

#[must_use]
pub fn build_physical_exciter_panel_commands(
    state: &PhysicalExciterPanelState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(0.0, 0.0, canvas_size.x.max(640.0), canvas_size.y.max(480.0));
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = PhysicalExciterPanelView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_physical_exciter_panel_view(
    state: &PhysicalExciterPanelState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme);
    let style = PhysicalExciterStyle::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = PhysicalExciterPanelView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(style.canvas_bg.to_rgba_array());

    view.container(KEY_PHYSICAL_EXCITER_PANEL_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PHYSICAL_EXCITER_PANEL_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_PHYSICAL_EXCITER_PANEL_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_PHYSICAL_EXCITER_PANEL_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}
