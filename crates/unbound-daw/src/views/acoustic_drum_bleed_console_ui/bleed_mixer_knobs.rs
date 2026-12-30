use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_drum_bleed_console_ui::copy::{
    COPY_KNOBS_SECTION_TITLE, COPY_MIC_MUTE, COPY_MIC_PHASE, COPY_MIC_SOLO,
    COPY_MIXER_SECTION_TITLE, COPY_ROOM_LABEL, format_knob_value_zh, format_mic_bleed_zh,
    knob_label_zh, mic_bus_name_zh, room_profile_name_zh,
};
use crate::views::acoustic_drum_bleed_console_ui::state::{
    ACDRUM_CONSOLE_MIC_COUNT, AcousticDrumConsoleHit, AcousticDrumConsoleLayout,
    AcousticDrumConsoleViewState, DrumKnobId, DrumRoomProfile, rect_contains,
};
use crate::views::acoustic_drum_bleed_console_ui::theme_bridge::AcousticDrumConsoleThemeColors;
use crate::views::studio_theme::palette::Rgba8;

pub const BLEED_MIXER_SECTION_MAX_PRIMITIVES: usize = 340;
pub const KNOB_SECTION_MAX_PRIMITIVES: usize = 450;

pub fn push_bleed_mixer_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumConsoleViewState,
    layout: &AcousticDrumConsoleLayout,
    colors: &AcousticDrumConsoleThemeColors,
) {
    let border_panel = colors.high_contrast_border_on(colors.panel_bg);
    let border_card = colors.high_contrast_border_on(colors.card_bg);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bleed_panel_rect,
        radii: [8.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(border_panel),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mixer_title_rect.origin.x + 2.0,
            layout.mixer_title_rect.origin.y + 5.0,
            layout.mixer_title_rect.size.x,
            18.0,
        ),
        COPY_MIXER_SECTION_TITLE,
        11.0,
        AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.room_label_rect.origin.x + 2.0,
            layout.room_label_rect.origin.y + 6.0,
            layout.room_label_rect.size.x,
            16.0,
        ),
        COPY_ROOM_LABEL,
        10.0,
        AcousticDrumConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    for (idx, room) in DrumRoomProfile::ALL.iter().enumerate() {
        let btn = layout.room_btns[idx];
        let active = state.room_profile == *room;
        let fill = if active {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.focus_ring
        } else {
            border_panel
        };
        let text_color = if active {
            colors.best_readable_text_on(fill)
        } else {
            colors.text_primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(fill),
            stroke: AcousticDrumConsoleThemeColors::draw2d(stroke),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn.origin.x + 6.0,
                btn.origin.y + 5.0,
                (btn.size.x - 12.0).max(20.0),
                (btn.size.y - 10.0).max(12.0),
            ),
            room_profile_name_zh(*room),
            10.0,
            AcousticDrumConsoleThemeColors::draw2d(text_color),
        ));
    }

    for idx in 0..ACDRUM_CONSOLE_MIC_COUNT {
        let strip = layout.mic_strips[idx];
        let track = layout.mic_fader_tracks[idx];
        let ch = state.mic_channels[idx];
        let accent = colors.mic_accents[idx];
        let fader = ch.sanitized_fader();
        let bleed = ch.sanitized_bleed();

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip,
            radii: [7.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.card_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(if ch.soloed {
                colors.focus_ring
            } else {
                border_card
            }),
            stroke_width: if ch.soloed { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                strip.origin.x + 6.0,
                strip.origin.y + 5.0,
                (strip.size.x - 12.0).max(16.0),
                3.5,
            ),
            radii: [2.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(if ch.muted {
                colors.meter_track_bg
            } else {
                accent
            }),
            stroke: AcousticDrumConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.origin.x + 6.0,
                strip.origin.y + 12.0,
                (strip.size.x - 12.0).max(20.0),
                15.0,
            ),
            mic_bus_name_zh(idx),
            10.0,
            AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(border_card),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let inner_h = (track.size.y - 6.0).max(10.0);
        let fill_h = (inner_h * fader).clamp(2.0, inner_h);
        let fill_w = (track.size.x * 0.44).max(6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x + 3.0,
                track.origin.y + track.size.y - 3.0 - fill_h,
                fill_w,
                fill_h,
            ),
            radii: [2.5; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(if ch.muted {
                colors.text_secondary
            } else {
                accent
            }),
            stroke: AcousticDrumConsoleThemeColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let bleed_h = (inner_h * bleed).clamp(2.0, inner_h);
        let bleed_w = (track.size.x - fill_w - 8.0).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track.origin.x + track.size.x - 3.0 - bleed_w,
                track.origin.y + track.size.y - 3.0 - bleed_h,
                bleed_w,
                bleed_h,
            ),
            radii: [2.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.status_warning),
            stroke: AcousticDrumConsoleThemeColors::draw2d(colors.status_warning),
            stroke_width: 0.0,
            opacity: 0.9,
        });

        let thumb_y = (track.origin.y + track.size.y - 5.0 - fill_h)
            .clamp(track.origin.y + 2.0, track.origin.y + track.size.y - 8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track.origin.x - 2.0, thumb_y, track.size.x + 4.0, 6.0),
            radii: [3.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
            stroke: AcousticDrumConsoleThemeColors::draw2d(colors.canvas_bg),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.origin.x + 6.0,
                track.origin.y + track.size.y + 5.0,
                (strip.size.x - 12.0).max(20.0),
                14.0,
            ),
            format_mic_bleed_zh(bleed),
            9.5,
            AcousticDrumConsoleThemeColors::draw2d(colors.text_secondary),
        ));

        push_mic_toggle_btn(
            cmds,
            layout.mic_phase_btns[idx],
            COPY_MIC_PHASE,
            ch.phase_inverted,
            colors.accent_primary,
            colors,
            border_card,
        );
        push_mic_toggle_btn(
            cmds,
            layout.mic_mute_btns[idx],
            COPY_MIC_MUTE,
            ch.muted,
            colors.status_danger,
            colors,
            border_card,
        );
        push_mic_toggle_btn(
            cmds,
            layout.mic_solo_btns[idx],
            COPY_MIC_SOLO,
            ch.soloed,
            colors.status_warning,
            colors,
            border_card,
        );
    }
}

pub fn push_precision_knobs_section(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AcousticDrumConsoleViewState,
    layout: &AcousticDrumConsoleLayout,
    colors: &AcousticDrumConsoleThemeColors,
) {
    let border_panel = colors.high_contrast_border_on(colors.panel_bg);
    let border_card = colors.high_contrast_border_on(colors.card_bg);
    let track_color = colors.knob_track_color();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.knob_panel_rect,
        radii: [8.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: AcousticDrumConsoleThemeColors::draw2d(border_panel),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.knobs_title_rect.origin.x + 2.0,
            layout.knobs_title_rect.origin.y + 2.0,
            layout.knobs_title_rect.size.x,
            18.0,
        ),
        COPY_KNOBS_SECTION_TITLE,
        11.0,
        AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
    ));

    for (idx, knob) in DrumKnobId::ALL.iter().enumerate() {
        let card = layout.knob_cards[idx];
        let dial_rect = layout.knob_dial_rects[idx];
        let norm = state.knob_norm(*knob);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [7.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.card_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(border_card),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 6.0,
                (card.size.x - 16.0).max(24.0),
                16.0,
            ),
            knob_label_zh(*knob),
            10.5,
            AcousticDrumConsoleThemeColors::draw2d(colors.text_primary),
        ));

        let cx = dial_rect.origin.x + dial_rect.size.x * 0.5;
        let cy = dial_rect.origin.y + dial_rect.size.y * 0.5;
        let outer_r = (dial_rect.size.x.min(dial_rect.size.y) * 0.38).max(16.0);
        let arc_r = outer_r + 4.0;
        let cap_r = outer_r * 0.72;

        let start_deg = 135.0_f32;
        let sweep_deg = 270.0_f32;

        cmds.push(Draw2dCommand::Polyline {
            points: arc_points(cx, cy, arc_r, start_deg, start_deg + sweep_deg, 17),
            color: AcousticDrumConsoleThemeColors::draw2d(track_color),
            width: 3.2,
            closed: false,
            opacity: 1.0,
        });

        let val_deg = start_deg + norm * sweep_deg;
        let (active_start, active_end) = if knob.is_bipolar() {
            let center_deg = start_deg + sweep_deg * 0.5;
            if val_deg >= center_deg {
                (center_deg, val_deg)
            } else {
                (val_deg, center_deg)
            }
        } else {
            (start_deg, val_deg)
        };

        if (active_end - active_start).abs() > 1.0 {
            let arc_color = if idx == 0 {
                colors.accent_primary
            } else {
                colors.mic_accents[idx]
            };
            cmds.push(Draw2dCommand::Polyline {
                points: arc_points(cx, cy, arc_r, active_start, active_end, 13),
                color: AcousticDrumConsoleThemeColors::draw2d(arc_color),
                width: 3.6,
                closed: false,
                opacity: 1.0,
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: outer_r,
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.overlay_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(border_card),
            stroke_width: 1.2,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: cap_r,
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.panel_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(colors.border_subtle),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let rad = val_deg * PI / 180.0;
        let ptr_start = Vec2::new(
            cx + rad.cos() * (cap_r * 0.25),
            cy + rad.sin() * (cap_r * 0.25),
        );
        let ptr_end = Vec2::new(
            cx + rad.cos() * (outer_r * 0.88),
            cy + rad.sin() * (outer_r * 0.88),
        );
        cmds.push(Draw2dCommand::Line {
            start: ptr_start,
            end: ptr_end,
            color: AcousticDrumConsoleThemeColors::draw2d(colors.accent_primary),
            width: 2.2,
            opacity: 1.0,
        });

        let val_rect = Rect::new(
            card.origin.x + 8.0,
            card.origin.y + card.size.y - 26.0,
            (card.size.x - 16.0).max(24.0),
            20.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: val_rect,
            radii: [4.0; 4],
            fill: AcousticDrumConsoleThemeColors::draw2d(colors.lcd_bg),
            stroke: AcousticDrumConsoleThemeColors::draw2d(colors.lcd_border),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                val_rect.origin.x + 6.0,
                val_rect.origin.y + 3.0,
                (val_rect.size.x - 12.0).max(16.0),
                14.0,
            ),
            format_knob_value_zh(*knob, norm),
            10.0,
            AcousticDrumConsoleThemeColors::draw2d(colors.lcd_digits),
        ));
    }
}

#[must_use]
pub fn hit_test_bleed_mixer_and_knobs(
    layout: &AcousticDrumConsoleLayout,
    point: Vec2,
) -> Option<AcousticDrumConsoleHit> {
    for (idx, room) in DrumRoomProfile::ALL.iter().enumerate() {
        if rect_contains(layout.room_btns[idx], point) {
            return Some(AcousticDrumConsoleHit::SelectRoomProfile(*room));
        }
    }
    for idx in 0..ACDRUM_CONSOLE_MIC_COUNT {
        if rect_contains(layout.mic_phase_btns[idx], point) {
            return Some(AcousticDrumConsoleHit::ToggleMicPhase(idx));
        }
        if rect_contains(layout.mic_mute_btns[idx], point) {
            return Some(AcousticDrumConsoleHit::ToggleMicMute(idx));
        }
        if rect_contains(layout.mic_solo_btns[idx], point) {
            return Some(AcousticDrumConsoleHit::ToggleMicSolo(idx));
        }
        let track = layout.mic_fader_tracks[idx];
        if rect_contains(track, point) {
            let ratio = 1.0 - ((point.y - track.origin.y) / track.size.y.max(1.0)).clamp(0.0, 1.0);
            return Some(AcousticDrumConsoleHit::AdjustMicFader {
                mic_index: idx,
                ratio,
            });
        }
    }
    for (idx, knob) in DrumKnobId::ALL.iter().enumerate() {
        if rect_contains(layout.knob_cards[idx], point) {
            return Some(AcousticDrumConsoleHit::SelectKnob(*knob));
        }
    }
    None
}

fn push_mic_toggle_btn(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_bg: Rgba8,
    colors: &AcousticDrumConsoleThemeColors,
    inactive_border: Rgba8,
) {
    let fill = if active { active_bg } else { colors.overlay_bg };
    let stroke = if active {
        colors.focus_ring
    } else {
        inactive_border
    };
    let text_color = if active {
        colors.best_readable_text_on(fill)
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: AcousticDrumConsoleThemeColors::draw2d(fill),
        stroke: AcousticDrumConsoleThemeColors::draw2d(stroke),
        stroke_width: if active { 1.3 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 4.0,
            rect.origin.y + 4.0,
            (rect.size.x - 8.0).max(10.0),
            (rect.size.y - 8.0).max(10.0),
        ),
        label,
        9.5,
        AcousticDrumConsoleThemeColors::draw2d(text_color),
    ));
}

fn arc_points(
    cx: f32,
    cy: f32,
    radius: f32,
    start_deg: f32,
    end_deg: f32,
    segments: usize,
) -> Vec<Vec2> {
    let steps = segments.max(2);
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let deg = start_deg + (end_deg - start_deg) * t;
        let rad = deg * PI / 180.0;
        pts.push(Vec2::new(cx + rad.cos() * radius, cy + rad.sin() * radius));
    }
    pts
}
