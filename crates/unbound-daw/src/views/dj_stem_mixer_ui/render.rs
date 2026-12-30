use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::dj_stem_mixer_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_ASSIGN_A, COPY_ASSIGN_B, COPY_ASSIGN_THRU,
    COPY_AUTO_TRANSITION_ACTIVE, COPY_AUTO_TRANSITION_IDLE, COPY_BEAT_JUMP_NAMES,
    COPY_CURVE_CENTER_DIP, COPY_CURVE_CONST_POWER, COPY_CURVE_FAST_CUT, COPY_CURVE_LINEAR,
    COPY_DECK_A, COPY_DECK_B, COPY_DECK_C, COPY_DECK_D, COPY_DECK_SHORT_A, COPY_DECK_SHORT_B,
    COPY_DECK_SHORT_C, COPY_DECK_SHORT_D, COPY_EQ_HIGH, COPY_EQ_KILL_SHORT, COPY_EQ_LOW,
    COPY_EQ_MID, COPY_FADER_LABEL, COPY_FILTER_BYPASS, COPY_FILTER_HPF, COPY_FILTER_LABEL,
    COPY_FILTER_LPF, COPY_FX_ACTIVE, COPY_FX_BYPASS, COPY_FX_DIV_LABEL, COPY_FX_DIV_LABELS,
    COPY_FX_ECHO, COPY_FX_FLANGER, COPY_FX_GATE, COPY_FX_REVERB, COPY_FX_ROLL, COPY_HOT_CUE_NAMES,
    COPY_LOOP_ROLL_NAMES, COPY_METER_L, COPY_METER_R, COPY_PAD_MODE_BEAT_JUMP,
    COPY_PAD_MODE_HOT_CUE, COPY_PAD_MODE_LOOP_ROLL, COPY_PAD_MODE_STEM_FX, COPY_PFL_CUE,
    COPY_SECTION_BEAT_FX, COPY_SECTION_CROSSFADER, COPY_SECTION_MIXER, COPY_SECTION_PADS,
    COPY_SECTION_STEMS, COPY_STEM_BASS, COPY_STEM_DRUMS, COPY_STEM_FX_NAMES, COPY_STEM_FX_SEND,
    COPY_STEM_KILL, COPY_STEM_LOSSLESS_BADGE, COPY_STEM_OTHER, COPY_STEM_VOCALS,
    COPY_TRANS_BASS_SWAP, COPY_TRANS_ECHO_OUT, COPY_TRANS_FILTER_SWEEP, COPY_TRANS_STEM_DROP,
    COPY_TRIM_LABEL, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_crossfader_balance_zh,
    format_cue_mix_zh, format_focused_deck_zh, format_fx_wet_zh, format_master_clock_zh,
    format_percent_zh, format_trim_db_zh,
};
use crate::views::dj_stem_mixer_ui::state::{
    BeatFxKind, CrossfaderAssign, CrossfaderCurve, DJ_DECK_COUNT, DJ_FX_DIV_COUNT,
    DJ_FX_KIND_COUNT, DJ_PAD_COUNT, DJ_STEM_COUNT, DJ_STEM_MIXER_MAX_PRIMITIVES, DeckSlot,
    DjStemMixerLayout, DjStemMixerRenderStats, DjStemMixerState, DjStemMixerUiAction, EqBand,
    PadBankMode, PointerPhase, StemKind, TransitionStyle,
};
use crate::views::dj_stem_mixer_ui::theme::DjStemMixerStyle;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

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

pub const KEY_DJ_STEM_MIXER_ROOT: u64 = canvas_key("daw_dj_stem_mixer_root");
pub const KEY_DJ_STEM_MIXER_CANVAS: u64 = canvas_key("daw_dj_stem_mixer_canvas");

#[must_use]
pub fn build_dj_stem_mixer_commands_with_stats(
    state: &DjStemMixerState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DjStemMixerRenderStats) {
    let layout = DjStemMixerLayout::compute(viewport_size);
    let style = DjStemMixerStyle::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(960);

    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: DjStemMixerStyle::draw2d(style.canvas_bg),
        stroke: DjStemMixerStyle::draw2d(style.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &style);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let mixer_start = cmds.len();
    push_mixer_channels(&mut cmds, state, &layout, &style);
    let mixer_channels_primitives = cmds.len().saturating_sub(mixer_start);

    let xf_start = cmds.len();
    push_crossfader_panel(&mut cmds, state, &layout, &style);
    let crossfader_primitives = cmds.len().saturating_sub(xf_start);

    let stem_start = cmds.len();
    push_stem_isolator_panel(&mut cmds, state, &layout, &style);
    let stem_isolator_primitives = cmds.len().saturating_sub(stem_start);

    let fx_start = cmds.len();
    push_beat_fx_panel(&mut cmds, state, &layout, &style);
    let beat_fx_primitives = cmds.len().saturating_sub(fx_start);

    let pads_start = cmds.len();
    push_performance_pads_panel(&mut cmds, state, &layout, &style);
    let pads_primitives = cmds.len().saturating_sub(pads_start);

    cmds.truncate(DJ_STEM_MIXER_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        DjStemMixerRenderStats {
            header_primitives,
            mixer_channels_primitives,
            crossfader_primitives,
            stem_isolator_primitives,
            beat_fx_primitives,
            pads_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_dj_stem_mixer_commands(
    state: &DjStemMixerState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_dj_stem_mixer_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_dj_stem_mixer_view(
    state: &DjStemMixerState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = DjStemMixerLayout::compute(viewport_size);
    let style = DjStemMixerStyle::from_theme(state.theme_id);
    let (cmds, stats) =
        build_dj_stem_mixer_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(style.canvas_bg.to_rgba_array());

    view.container(KEY_DJ_STEM_MIXER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DJ_STEM_MIXER_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DJ_STEM_MIXER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_DJ_STEM_MIXER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<DjStemMixerUiAction> {
    if phase == PointerPhase::Up {
        return None;
    }
    let layout = DjStemMixerLayout::compute(viewport_size);

    if rect_contains(layout.transition_btn_rect, pointer_pos.x, pointer_pos.y)
        && phase == PointerPhase::Down
    {
        return Some(DjStemMixerUiAction::TriggerAutoTransition);
    }

    if rect_contains(
        expand_hit_rect(layout.cue_mix_bar_rect, 4.0),
        pointer_pos.x,
        pointer_pos.y,
    ) {
        let ratio = ((pointer_pos.x - layout.cue_mix_bar_rect.origin.x)
            / layout.cue_mix_bar_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        return Some(DjStemMixerUiAction::SetCueMasterMix(ratio));
    }

    if rect_contains(
        expand_hit_rect(layout.crossfader_rail_rect, 8.0),
        pointer_pos.x,
        pointer_pos.y,
    ) {
        let ratio = ((pointer_pos.x - layout.crossfader_rail_rect.origin.x)
            / layout.crossfader_rail_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        return Some(DjStemMixerUiAction::SetCrossfaderPosition(ratio));
    }

    if phase == PointerPhase::Down {
        for (idx, rect) in layout.curve_btn_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::SetCrossfaderCurve(
                    CrossfaderCurve::ALL[idx],
                ));
            }
        }
    }

    for (deck_idx, strip) in layout.channel_strips.iter().enumerate() {
        let deck = DeckSlot::from_index(deck_idx);
        if phase == PointerPhase::Down
            && rect_contains(strip.header_rect, pointer_pos.x, pointer_pos.y)
        {
            return Some(DjStemMixerUiAction::FocusDeck(deck));
        }
        if phase == PointerPhase::Down {
            let bands = [EqBand::High, EqBand::Mid, EqBand::Low];
            for (b_idx, kill_rect) in strip.eq_kill_rects.iter().enumerate() {
                if rect_contains(*kill_rect, pointer_pos.x, pointer_pos.y) {
                    return Some(DjStemMixerUiAction::ToggleEqKill {
                        deck,
                        band: bands[b_idx],
                    });
                }
            }
            let assigns = [
                CrossfaderAssign::SideA,
                CrossfaderAssign::Thru,
                CrossfaderAssign::SideB,
            ];
            for (a_idx, a_rect) in strip.assign_rects.iter().enumerate() {
                if rect_contains(*a_rect, pointer_pos.x, pointer_pos.y) {
                    return Some(DjStemMixerUiAction::SetCrossfaderAssign {
                        deck,
                        assign: assigns[a_idx],
                    });
                }
            }
            if rect_contains(strip.pfl_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::TogglePflCue(deck));
            }
        }
        if rect_contains(
            expand_hit_rect(strip.fader_rail, 6.0),
            pointer_pos.x,
            pointer_pos.y,
        ) {
            let val = 1.0
                - ((pointer_pos.y - strip.fader_rail.origin.y) / strip.fader_rail.size.y.max(1.0))
                    .clamp(0.0, 1.0);
            return Some(DjStemMixerUiAction::SetChannelFader { deck, value: val });
        }
    }

    if phase == PointerPhase::Down {
        for (idx, rect) in layout.stem_deck_tab_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::FocusDeck(DeckSlot::from_index(idx)));
            }
        }
    }

    for (stem_idx, strip) in layout.stem_strips.iter().enumerate() {
        if rect_contains(
            expand_hit_rect(strip.fader_rail, 6.0),
            pointer_pos.x,
            pointer_pos.y,
        ) {
            let val = 1.0
                - ((pointer_pos.y - strip.fader_rail.origin.y) / strip.fader_rail.size.y.max(1.0))
                    .clamp(0.0, 1.0);
            return Some(DjStemMixerUiAction::SetStemGain {
                stem_index: stem_idx,
                value: val,
            });
        }
        if phase == PointerPhase::Down {
            if rect_contains(strip.kill_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::ToggleStemKill(stem_idx));
            }
            if rect_contains(strip.fx_send_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::ToggleStemFxSend(stem_idx));
            }
        }
    }

    if phase == PointerPhase::Down {
        if rect_contains(layout.fx_toggle_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjStemMixerUiAction::ToggleBeatFxActive);
        }
        for (idx, rect) in layout.fx_kind_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::SelectBeatFxKind(BeatFxKind::ALL[idx]));
            }
        }
        for (idx, rect) in layout.fx_div_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::SelectBeatFxDivision(idx));
            }
        }
    }

    if rect_contains(
        expand_hit_rect(layout.fx_wet_rail_rect, 6.0),
        pointer_pos.x,
        pointer_pos.y,
    ) {
        let wet = ((pointer_pos.x - layout.fx_wet_rail_rect.origin.x)
            / layout.fx_wet_rail_rect.size.x.max(1.0))
        .clamp(0.0, 1.0);
        return Some(DjStemMixerUiAction::SetBeatFxWet(wet));
    }

    if phase == PointerPhase::Down {
        for (idx, rect) in layout.pad_mode_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::SelectPadMode(PadBankMode::ALL[idx]));
            }
        }
        for (idx, rect) in layout.pad_rects.iter().enumerate() {
            if rect_contains(*rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjStemMixerUiAction::TriggerPad(idx));
            }
        }
    }

    None
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 8.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 29.0, 320.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.5,
        DjStemMixerStyle::draw2d(style.text_secondary),
    ));

    let lcd_rect = Rect::new(hdr.origin.x + 344.0, hdr.origin.y + 10.0, 210.0, 34.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [6.0; 4],
        fill: DjStemMixerStyle::draw2d(style.lcd_bg),
        stroke: DjStemMixerStyle::draw2d(style.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 10.0,
            lcd_rect.origin.y + 9.0,
            lcd_rect.size.x - 20.0,
            16.0,
        ),
        format_master_clock_zh(state.master_bpm_milli, &state.master_key_badge),
        12.0,
        DjStemMixerStyle::draw2d(style.lcd_digits),
    ));

    let focus_rect = Rect::new(
        lcd_rect.origin.x + lcd_rect.size.x + 10.0,
        hdr.origin.y + 13.0,
        96.0,
        28.0,
    );
    let focus_accent = style.deck_accent(state.focused_deck.index());
    cmds.push(Draw2dCommand::RoundedRect {
        rect: focus_rect,
        radii: [6.0; 4],
        fill: DjStemMixerStyle::draw2d(style.card_bg),
        stroke: DjStemMixerStyle::draw2d(focus_accent),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            focus_rect.origin.x + 10.0,
            focus_rect.origin.y + 7.0,
            focus_rect.size.x - 20.0,
            14.0,
        ),
        format_focused_deck_zh(state.focused_deck.index()),
        11.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    let cue_bar = layout.cue_mix_bar_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(cue_bar.origin.x, hdr.origin.y + 10.0, cue_bar.size.x, 14.0),
        format_cue_mix_zh(state.cue_master_mix),
        10.5,
        DjStemMixerStyle::draw2d(style.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: cue_bar,
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(style.meter_track),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let mix_fill_w = (cue_bar.size.x * clamp_unit(state.cue_master_mix)).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            cue_bar.origin.x,
            cue_bar.origin.y,
            mix_fill_w,
            cue_bar.size.y,
        ),
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(style.accent_primary),
        stroke: DjStemMixerStyle::draw2d(style.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let t_btn = layout.transition_btn_rect;
    let trans_fill = if state.transition_active {
        style.accent_primary
    } else {
        style.card_bg
    };
    let trans_text_color = if state.transition_active {
        style.text_on_accent
    } else {
        style.text_primary
    };
    let trans_label = if state.transition_active {
        format!(
            "{} · {}",
            COPY_AUTO_TRANSITION_ACTIVE,
            transition_style_label(state.transition_style)
        )
    } else {
        format!(
            "{} · {}",
            COPY_AUTO_TRANSITION_IDLE,
            transition_style_label(state.transition_style)
        )
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: t_btn,
        radii: [6.0; 4],
        fill: DjStemMixerStyle::draw2d(trans_fill),
        stroke: DjStemMixerStyle::draw2d(style.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            t_btn.origin.x + 10.0,
            t_btn.origin.y + 8.0,
            t_btn.size.x - 20.0,
            14.0,
        ),
        trans_label,
        10.5,
        DjStemMixerStyle::draw2d(trans_text_color),
    ));
}

fn push_mixer_channels(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let panel = layout.mixer_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_MIXER,
        12.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    for deck_idx in 0..DJ_DECK_COUNT {
        let ch = &state.channels[deck_idx];
        let strip = &layout.channel_strips[deck_idx];
        let accent = style.deck_accent(deck_idx);
        let is_focused = state.focused_deck.index() == deck_idx;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.outer,
            radii: [6.0; 4],
            fill: DjStemMixerStyle::draw2d(style.card_bg),
            stroke: DjStemMixerStyle::draw2d(if is_focused {
                accent
            } else {
                style.border_subtle
            }),
            stroke_width: if is_focused { 1.6 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                strip.outer.origin.x + 2.0,
                strip.outer.origin.y + 2.0,
                strip.outer.size.x - 4.0,
                4.0,
            ),
            fill: DjStemMixerStyle::draw2d(accent),
            stroke: DjStemMixerStyle::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.header_rect.origin.x + 6.0,
                strip.header_rect.origin.y + 4.0,
                68.0,
                14.0,
            ),
            deck_label(ch.slot),
            11.5,
            DjStemMixerStyle::draw2d(style.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.header_rect.origin.x + strip.header_rect.size.x - 36.0,
                strip.header_rect.origin.y + 4.0,
                32.0,
                14.0,
            ),
            ch.key_badge.as_str(),
            10.5,
            DjStemMixerStyle::draw2d(accent),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.header_rect.origin.x + 6.0,
                strip.header_rect.origin.y + 19.0,
                110.0,
                12.0,
            ),
            format!("{COPY_TRIM_LABEL} {}", format_trim_db_zh(ch.trim_db)),
            9.5,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));

        let trim_norm = ((ch.trim_db + 12.0) / 24.0).clamp(0.0, 1.0);
        push_rotary_knob(cmds, strip.trim_knob_center, 11.0, trim_norm, accent, style);

        let eq_labels = [COPY_EQ_HIGH, COPY_EQ_MID, COPY_EQ_LOW];
        let eq_vals = [ch.eq_high, ch.eq_mid, ch.eq_low];
        let eq_kills = [ch.kill_high, ch.kill_mid, ch.kill_low];
        for band_idx in 0..3 {
            let knob_center = strip.eq_knob_centers[band_idx];
            let killed = eq_kills[band_idx];
            let knob_accent = if killed { style.text_disabled } else { accent };
            push_rotary_knob(
                cmds,
                knob_center,
                11.0,
                eq_vals[band_idx],
                knob_accent,
                style,
            );
            cmds.push(Draw2dCommand::text(
                Rect::new(strip.outer.origin.x + 8.0, knob_center.y - 6.0, 32.0, 12.0),
                eq_labels[band_idx],
                9.5,
                DjStemMixerStyle::draw2d(style.text_secondary),
            ));

            let kill_r = strip.eq_kill_rects[band_idx];
            cmds.push(Draw2dCommand::RoundedRect {
                rect: kill_r,
                radii: [4.0; 4],
                fill: DjStemMixerStyle::draw2d(if killed {
                    style.status_error
                } else {
                    style.panel_bg
                }),
                stroke: DjStemMixerStyle::draw2d(if killed {
                    style.status_error
                } else {
                    style.control_border
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(kill_r.origin.x + 7.0, kill_r.origin.y + 4.0, 16.0, 12.0),
                COPY_EQ_KILL_SHORT,
                9.5,
                DjStemMixerStyle::draw2d(if killed {
                    style.text_on_accent
                } else {
                    style.text_secondary
                }),
            ));
        }

        let filter_norm = ((ch.color_filter + 1.0) * 0.5).clamp(0.0, 1.0);
        let filter_color = if ch.color_filter < -0.06 {
            style.status_warning
        } else if ch.color_filter > 0.06 {
            style.accent_primary
        } else {
            style.border_strong
        };
        push_rotary_knob(
            cmds,
            strip.filter_knob_center,
            12.0,
            filter_norm,
            filter_color,
            style,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.outer.origin.x + 8.0,
                strip.filter_knob_center.y - 6.0,
                32.0,
                12.0,
            ),
            COPY_FILTER_LABEL,
            9.5,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));
        let filter_mode_text = if ch.color_filter < -0.06 {
            COPY_FILTER_LPF
        } else if ch.color_filter > 0.06 {
            COPY_FILTER_HPF
        } else {
            COPY_FILTER_BYPASS
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.outer.origin.x + strip.outer.size.x - 38.0,
                strip.filter_knob_center.y - 6.0,
                32.0,
                12.0,
            ),
            filter_mode_text,
            9.5,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));

        push_vertical_fader(cmds, strip.fader_rail, ch.fader, accent, style);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.fader_rail.origin.x - 8.0,
                strip.fader_rail.origin.y - 14.0,
                34.0,
                12.0,
            ),
            COPY_FADER_LABEL,
            9.0,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));

        push_vu_bar(cmds, strip.vu_l_rail, ch.vu_left, style);
        push_vu_bar(cmds, strip.vu_r_rail, ch.vu_right, style);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.vu_l_rail.origin.x + 1.0,
                strip.vu_l_rail.origin.y - 14.0,
                12.0,
                12.0,
            ),
            COPY_METER_L,
            9.0,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.vu_r_rail.origin.x + 1.0,
                strip.vu_r_rail.origin.y - 14.0,
                12.0,
                12.0,
            ),
            COPY_METER_R,
            9.0,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));

        let assign_opts = [
            (CrossfaderAssign::SideA, COPY_ASSIGN_A),
            (CrossfaderAssign::Thru, COPY_ASSIGN_THRU),
            (CrossfaderAssign::SideB, COPY_ASSIGN_B),
        ];
        for (a_idx, (opt, label)) in assign_opts.iter().enumerate() {
            let r = strip.assign_rects[a_idx];
            let selected = ch.crossfader_assign == *opt;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: r,
                radii: [4.0; 4],
                fill: DjStemMixerStyle::draw2d(if selected { accent } else { style.panel_bg }),
                stroke: DjStemMixerStyle::draw2d(if selected {
                    accent
                } else {
                    style.control_border
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(r.origin.x + 8.0, r.origin.y + 4.0, r.size.x - 10.0, 12.0),
                *label,
                9.5,
                DjStemMixerStyle::draw2d(if selected {
                    style.text_on_accent
                } else {
                    style.text_secondary
                }),
            ));
        }

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.pfl_rect,
            radii: [4.0; 4],
            fill: DjStemMixerStyle::draw2d(if ch.pfl_cue {
                style.status_warning
            } else {
                style.panel_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if ch.pfl_cue {
                style.status_warning
            } else {
                style.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.pfl_rect.origin.x + strip.pfl_rect.size.x * 0.5 - 12.0,
                strip.pfl_rect.origin.y + 5.0,
                32.0,
                12.0,
            ),
            COPY_PFL_CUE,
            10.0,
            DjStemMixerStyle::draw2d(if ch.pfl_cue {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));
    }
}

fn push_crossfader_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let panel = layout.crossfader_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_CROSSFADER,
        12.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    let (gain_a, gain_b) = state
        .crossfader_curve
        .evaluate_gains(state.crossfader_position);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 190.0,
            panel.origin.y + 8.0,
            176.0,
            16.0,
        ),
        format_crossfader_balance_zh(gain_a, gain_b),
        10.5,
        DjStemMixerStyle::draw2d(style.text_secondary),
    ));

    let rail = layout.crossfader_rail_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 16.0, rail.origin.y - 1.0, 20.0, 16.0),
        COPY_DECK_SHORT_A,
        12.0,
        DjStemMixerStyle::draw2d(style.deck_accent(0)),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rail.origin.x + rail.size.x + 12.0,
            rail.origin.y - 1.0,
            20.0,
            16.0,
        ),
        COPY_DECK_SHORT_B,
        12.0,
        DjStemMixerStyle::draw2d(style.deck_accent(1)),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rail,
        radii: [5.0; 4],
        fill: DjStemMixerStyle::draw2d(style.meter_track),
        stroke: DjStemMixerStyle::draw2d(style.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let center_x = rail.origin.x + rail.size.x * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, rail.origin.y - 4.0),
        end: Vec2::new(center_x, rail.origin.y + rail.size.y + 4.0),
        color: DjStemMixerStyle::draw2d(style.divider),
        width: 1.2,
        opacity: 1.0,
    });

    let pos = clamp_unit(state.crossfader_position);
    let thumb_w = 24.0;
    let thumb_x = rail.origin.x + pos * (rail.size.x - thumb_w);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(thumb_x, rail.origin.y - 5.0, thumb_w, rail.size.y + 10.0),
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(style.accent_primary),
        stroke: DjStemMixerStyle::draw2d(style.focus_ring),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let curves = [
        (CrossfaderCurve::Linear, COPY_CURVE_LINEAR),
        (CrossfaderCurve::ConstantPower, COPY_CURVE_CONST_POWER),
        (CrossfaderCurve::FastCutScratch, COPY_CURVE_FAST_CUT),
        (CrossfaderCurve::CenterDip, COPY_CURVE_CENTER_DIP),
    ];
    for (idx, (curve, label)) in curves.iter().enumerate() {
        let r = layout.curve_btn_rects[idx];
        let active = state.crossfader_curve == *curve;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [6.0; 4],
            fill: DjStemMixerStyle::draw2d(if active {
                style.selection_fill
            } else {
                style.card_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if active {
                style.selection_border
            } else {
                style.border_subtle
            }),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                r.origin.x + 8.0,
                r.origin.y + r.size.y - 16.0,
                r.size.x - 16.0,
                13.0,
            ),
            *label,
            9.5,
            DjStemMixerStyle::draw2d(if active {
                style.text_primary
            } else {
                style.text_secondary
            }),
        ));

        let plot_rect = Rect::new(r.origin.x + 12.0, r.origin.y + 8.0, r.size.x - 24.0, 26.0);
        push_crossfader_curve_preview(cmds, plot_rect, *curve, style);
    }
}

fn push_crossfader_curve_preview(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    curve: CrossfaderCurve,
    style: &DjStemMixerStyle,
) {
    const SEGMENTS: usize = 5;
    let color_a = DjStemMixerStyle::draw2d(style.deck_accent(0));
    let color_b = DjStemMixerStyle::draw2d(style.deck_accent(1));
    for seg in 0..SEGMENTS {
        let t0 = seg as f32 / SEGMENTS as f32;
        let t1 = (seg + 1) as f32 / SEGMENTS as f32;
        let (a0, b0) = curve.evaluate_gains(t0);
        let (a1, b1) = curve.evaluate_gains(t1);
        let x0 = rect.origin.x + t0 * rect.size.x;
        let x1 = rect.origin.x + t1 * rect.size.x;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, rect.origin.y + (1.0 - a0) * rect.size.y),
            end: Vec2::new(x1, rect.origin.y + (1.0 - a1) * rect.size.y),
            color: color_a,
            width: 1.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, rect.origin.y + (1.0 - b0) * rect.size.y),
            end: Vec2::new(x1, rect.origin.y + (1.0 - b1) * rect.size.y),
            color: color_b,
            width: 1.6,
            opacity: 1.0,
        });
    }
}

fn push_stem_isolator_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let panel = layout.stem_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 112.0, 16.0),
        COPY_SECTION_STEMS,
        12.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    let deck_shorts = [
        COPY_DECK_SHORT_A,
        COPY_DECK_SHORT_B,
        COPY_DECK_SHORT_C,
        COPY_DECK_SHORT_D,
    ];
    for (idx, tab) in layout.stem_deck_tab_rects.iter().enumerate() {
        let selected = state.focused_deck.index() == idx;
        let accent = style.deck_accent(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *tab,
            radii: [4.0; 4],
            fill: DjStemMixerStyle::draw2d(if selected { accent } else { style.card_bg }),
            stroke: DjStemMixerStyle::draw2d(if selected {
                accent
            } else {
                style.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tab.origin.x + 9.0, tab.origin.y + 4.0, 12.0, 12.0),
            deck_shorts[idx],
            10.0,
            DjStemMixerStyle::draw2d(if selected {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 102.0,
            panel.origin.y + 9.0,
            92.0,
            14.0,
        ),
        COPY_STEM_LOSSLESS_BADGE,
        9.5,
        DjStemMixerStyle::draw2d(style.status_success),
    ));

    let focused = state.focused_channel();
    for stem_idx in 0..DJ_STEM_COUNT {
        let stem = &focused.stems[stem_idx];
        let strip = &layout.stem_strips[stem_idx];
        let accent = style.stem_accent(stem_idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.outer,
            radii: [6.0; 4],
            fill: DjStemMixerStyle::draw2d(style.card_bg),
            stroke: DjStemMixerStyle::draw2d(if stem.killed {
                style.status_error
            } else {
                style.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                strip.outer.origin.x + 2.0,
                strip.outer.origin.y + 2.0,
                strip.outer.size.x - 4.0,
                3.0,
            ),
            fill: DjStemMixerStyle::draw2d(accent),
            stroke: DjStemMixerStyle::draw2d(accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.outer.origin.x + 8.0,
                strip.outer.origin.y + 8.0,
                56.0,
                14.0,
            ),
            stem_label(stem.kind),
            11.0,
            DjStemMixerStyle::draw2d(style.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.outer.origin.x + strip.outer.size.x - 40.0,
                strip.outer.origin.y + 8.0,
                34.0,
                14.0,
            ),
            format_percent_zh(if stem.killed { 0.0 } else { stem.gain }),
            9.5,
            DjStemMixerStyle::draw2d(style.text_secondary),
        ));

        let fader_color = if stem.killed {
            style.text_disabled
        } else {
            accent
        };
        push_vertical_fader(cmds, strip.fader_rail, stem.gain, fader_color, style);
        push_vu_bar(
            cmds,
            strip.meter_rail,
            if stem.killed { 0.0 } else { stem.level },
            style,
        );

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.kill_rect,
            radii: [4.0; 4],
            fill: DjStemMixerStyle::draw2d(if stem.killed {
                style.status_error
            } else {
                style.panel_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if stem.killed {
                style.status_error
            } else {
                style.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.kill_rect.origin.x + 8.0,
                strip.kill_rect.origin.y + 5.0,
                strip.kill_rect.size.x - 10.0,
                12.0,
            ),
            COPY_STEM_KILL,
            9.5,
            DjStemMixerStyle::draw2d(if stem.killed {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: strip.fx_send_rect,
            radii: [4.0; 4],
            fill: DjStemMixerStyle::draw2d(if stem.fx_send {
                style.accent_primary
            } else {
                style.panel_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if stem.fx_send {
                style.accent_primary
            } else {
                style.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                strip.fx_send_rect.origin.x + 12.0,
                strip.fx_send_rect.origin.y + 5.0,
                strip.fx_send_rect.size.x - 14.0,
                12.0,
            ),
            COPY_STEM_FX_SEND,
            9.5,
            DjStemMixerStyle::draw2d(if stem.fx_send {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));
    }
}

fn push_beat_fx_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let panel = layout.beat_fx_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 180.0, 16.0),
        COPY_SECTION_BEAT_FX,
        12.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    let toggle = layout.fx_toggle_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: toggle,
        radii: [5.0; 4],
        fill: DjStemMixerStyle::draw2d(if state.beat_fx.active {
            style.status_success
        } else {
            style.card_bg
        }),
        stroke: DjStemMixerStyle::draw2d(if state.beat_fx.active {
            style.status_success
        } else {
            style.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(toggle.origin.x + 18.0, toggle.origin.y + 5.0, 36.0, 12.0),
        if state.beat_fx.active {
            COPY_FX_ACTIVE
        } else {
            COPY_FX_BYPASS
        },
        10.0,
        DjStemMixerStyle::draw2d(if state.beat_fx.active {
            style.text_on_accent
        } else {
            style.text_secondary
        }),
    ));

    let fx_labels = [
        COPY_FX_ECHO,
        COPY_FX_ROLL,
        COPY_FX_GATE,
        COPY_FX_FLANGER,
        COPY_FX_REVERB,
    ];
    for idx in 0..DJ_FX_KIND_COUNT {
        let r = layout.fx_kind_rects[idx];
        let selected = state.beat_fx.kind.index() == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [5.0; 4],
            fill: DjStemMixerStyle::draw2d(if selected {
                style.selection_fill
            } else {
                style.card_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if selected {
                style.selection_border
            } else {
                style.border_subtle
            }),
            stroke_width: if selected { 1.3 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 8.0, r.origin.y + 7.0, r.size.x - 12.0, 13.0),
            fx_labels[idx],
            10.0,
            DjStemMixerStyle::draw2d(if selected {
                style.text_primary
            } else {
                style.text_secondary
            }),
        ));
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 12.0,
            layout.fx_div_rects[0].origin.y + 5.0,
            32.0,
            13.0,
        ),
        COPY_FX_DIV_LABEL,
        10.0,
        DjStemMixerStyle::draw2d(style.text_secondary),
    ));

    for idx in 0..DJ_FX_DIV_COUNT {
        let r = layout.fx_div_rects[idx];
        let selected = state.beat_fx.division_index == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [4.0; 4],
            fill: DjStemMixerStyle::draw2d(if selected {
                style.accent_primary
            } else {
                style.card_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if selected {
                style.accent_primary
            } else {
                style.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 8.0, r.origin.y + 6.0, r.size.x - 10.0, 12.0),
            COPY_FX_DIV_LABELS[idx],
            9.5,
            DjStemMixerStyle::draw2d(if selected {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));
    }

    let wet_rail = layout.fx_wet_rail_rect;
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, wet_rail.origin.y - 1.0, 78.0, 14.0),
        format_fx_wet_zh(state.beat_fx.wet_depth),
        10.0,
        DjStemMixerStyle::draw2d(style.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: wet_rail,
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(style.meter_track),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let wet_w = (wet_rail.size.x * clamp_unit(state.beat_fx.wet_depth)).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(wet_rail.origin.x, wet_rail.origin.y, wet_w, wet_rail.size.y),
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(if state.beat_fx.active {
            style.accent_primary
        } else {
            style.border_strong
        }),
        stroke: DjStemMixerStyle::draw2d(style.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_performance_pads_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjStemMixerState,
    layout: &DjStemMixerLayout,
    style: &DjStemMixerStyle,
) {
    let panel = layout.pads_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 200.0, 16.0),
        COPY_SECTION_PADS,
        12.0,
        DjStemMixerStyle::draw2d(style.text_primary),
    ));

    let modes = [
        (PadBankMode::HotCue, COPY_PAD_MODE_HOT_CUE),
        (PadBankMode::LoopRoll, COPY_PAD_MODE_LOOP_ROLL),
        (PadBankMode::BeatJump, COPY_PAD_MODE_BEAT_JUMP),
        (PadBankMode::StemFx, COPY_PAD_MODE_STEM_FX),
    ];
    for (idx, (mode, label)) in modes.iter().enumerate() {
        let r = layout.pad_mode_rects[idx];
        let selected = state.pad_mode == *mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [5.0; 4],
            fill: DjStemMixerStyle::draw2d(if selected {
                style.accent_primary
            } else {
                style.card_bg
            }),
            stroke: DjStemMixerStyle::draw2d(if selected {
                style.accent_primary
            } else {
                style.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 10.0, r.origin.y + 6.0, r.size.x - 16.0, 14.0),
            *label,
            10.5,
            DjStemMixerStyle::draw2d(if selected {
                style.text_on_accent
            } else {
                style.text_secondary
            }),
        ));
    }

    let pad_names = match state.pad_mode {
        PadBankMode::HotCue => &COPY_HOT_CUE_NAMES,
        PadBankMode::LoopRoll => &COPY_LOOP_ROLL_NAMES,
        PadBankMode::BeatJump => &COPY_BEAT_JUMP_NAMES,
        PadBankMode::StemFx => &COPY_STEM_FX_NAMES,
    };

    for idx in 0..DJ_PAD_COUNT {
        let pad = &state.pads[idx];
        let r = layout.pad_rects[idx];
        let accent = style.pad_accent(pad.color_index);
        let fill_color = if pad.active {
            style.selection_fill
        } else {
            style.card_bg
        };
        let border_color = if pad.active {
            accent
        } else if pad.assigned {
            style.control_border
        } else {
            style.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: r,
            radii: [7.0; 4],
            fill: DjStemMixerStyle::draw2d(fill_color),
            stroke: DjStemMixerStyle::draw2d(border_color),
            stroke_width: if pad.active { 2.0 } else { 1.1 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(r.origin.x + 3.0, r.origin.y + 3.0, r.size.x - 6.0, 5.0),
            fill: DjStemMixerStyle::draw2d(accent),
            stroke: DjStemMixerStyle::draw2d(accent),
            stroke_width: 0.0,
            opacity: if pad.assigned { 1.0 } else { 0.35 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(r.origin.x + 10.0, r.origin.y + 14.0, 26.0, 14.0),
            format!("P{}", idx + 1),
            10.5,
            DjStemMixerStyle::draw2d(accent),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                r.origin.x + 10.0,
                r.origin.y + r.size.y * 0.52,
                r.size.x - 18.0,
                16.0,
            ),
            pad_names[idx],
            11.0,
            DjStemMixerStyle::draw2d(if pad.assigned {
                style.text_primary
            } else {
                style.text_disabled
            }),
        ));
    }
}

fn push_rotary_knob(
    cmds: &mut Vec<Draw2dCommand>,
    center: Vec2,
    radius: f32,
    norm_0_to_1: f32,
    accent: Rgba8,
    style: &DjStemMixerStyle,
) {
    cmds.push(Draw2dCommand::Circle {
        center,
        radius,
        fill: DjStemMixerStyle::draw2d(style.panel_bg),
        stroke: DjStemMixerStyle::draw2d(accent),
        stroke_width: 1.6,
        opacity: 1.0,
    });
    let angle = -0.75 * PI + clamp_unit(norm_0_to_1) * 1.5 * PI - 0.5 * PI;
    let tip = Vec2::new(
        center.x + angle.cos() * (radius - 2.0),
        center.y + angle.sin() * (radius - 2.0),
    );
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: tip,
        color: DjStemMixerStyle::draw2d(style.text_primary),
        width: 1.8,
        opacity: 1.0,
    });
}

fn push_vertical_fader(
    cmds: &mut Vec<Draw2dCommand>,
    rail: Rect,
    value_0_to_1: f32,
    accent: Rgba8,
    style: &DjStemMixerStyle,
) {
    let val = clamp_unit(value_0_to_1);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rail,
        radii: [4.0; 4],
        fill: DjStemMixerStyle::draw2d(style.meter_track),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_h = (rail.size.y * val).max(2.0);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            rail.origin.x + 2.0,
            rail.origin.y + rail.size.y - fill_h,
            (rail.size.x - 4.0).max(2.0),
            fill_h,
        ),
        fill: DjStemMixerStyle::draw2d(accent),
        stroke: DjStemMixerStyle::draw2d(accent),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let thumb_h = 12.0;
    let thumb_y = rail.origin.y + (1.0 - val) * (rail.size.y - thumb_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(rail.origin.x - 5.0, thumb_y, rail.size.x + 10.0, thumb_h),
        radii: [3.0; 4],
        fill: DjStemMixerStyle::draw2d(style.overlay_bg),
        stroke: DjStemMixerStyle::draw2d(accent),
        stroke_width: 1.2,
        opacity: 1.0,
    });
}

fn push_vu_bar(
    cmds: &mut Vec<Draw2dCommand>,
    rail: Rect,
    level_0_to_1: f32,
    style: &DjStemMixerStyle,
) {
    let level = clamp_unit(level_0_to_1);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: rail,
        radii: [3.0; 4],
        fill: DjStemMixerStyle::draw2d(style.meter_track),
        stroke: DjStemMixerStyle::draw2d(style.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let inner_x = rail.origin.x + 1.5;
    let inner_w = (rail.size.x - 3.0).max(2.0);
    let bottom = rail.origin.y + rail.size.y;

    let green_top = level.min(0.65);
    if green_top > 0.01 {
        let h = rail.size.y * green_top;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, bottom - h, inner_w, h),
            fill: DjStemMixerStyle::draw2d(style.meter_green),
            stroke: DjStemMixerStyle::draw2d(style.meter_green),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    if level > 0.65 {
        let yellow_top = level.min(0.86);
        let y0 = bottom - rail.size.y * yellow_top;
        let y1 = bottom - rail.size.y * 0.65;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, y0, inner_w, (y1 - y0).max(1.0)),
            fill: DjStemMixerStyle::draw2d(style.meter_yellow),
            stroke: DjStemMixerStyle::draw2d(style.meter_yellow),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    if level > 0.86 {
        let y0 = bottom - rail.size.y * level;
        let y1 = bottom - rail.size.y * 0.86;
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(inner_x, y0, inner_w, (y1 - y0).max(1.0)),
            fill: DjStemMixerStyle::draw2d(style.meter_red),
            stroke: DjStemMixerStyle::draw2d(style.meter_red),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

#[must_use]
const fn deck_label(slot: DeckSlot) -> &'static str {
    match slot {
        DeckSlot::A => COPY_DECK_A,
        DeckSlot::B => COPY_DECK_B,
        DeckSlot::C => COPY_DECK_C,
        DeckSlot::D => COPY_DECK_D,
    }
}

#[must_use]
const fn stem_label(kind: StemKind) -> &'static str {
    match kind {
        StemKind::Drums => COPY_STEM_DRUMS,
        StemKind::Bass => COPY_STEM_BASS,
        StemKind::Vocals => COPY_STEM_VOCALS,
        StemKind::Other => COPY_STEM_OTHER,
    }
}

#[must_use]
const fn transition_style_label(style: TransitionStyle) -> &'static str {
    match style {
        TransitionStyle::BassSwap => COPY_TRANS_BASS_SWAP,
        TransitionStyle::EchoOut => COPY_TRANS_ECHO_OUT,
        TransitionStyle::StemAcapellaDrop => COPY_TRANS_STEM_DROP,
        TransitionStyle::FilterSweep => COPY_TRANS_FILTER_SWEEP,
    }
}

#[must_use]
fn clamp_unit(val: f32) -> f32 {
    if val.is_finite() {
        val.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
fn expand_hit_rect(rect: Rect, margin: f32) -> Rect {
    Rect::new(
        rect.origin.x - margin,
        rect.origin.y - margin,
        rect.size.x + margin * 2.0,
        rect.size.y + margin * 2.0,
    )
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
