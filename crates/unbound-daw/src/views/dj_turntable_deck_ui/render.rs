use std::f32::consts::FRAC_PI_2;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::dj_turntable_deck_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CAPSULE_KEY_LOCK, COPY_CAPSULE_QUANTIZE,
    COPY_CAPSULE_SLIP, COPY_CAPSULE_SYNC, COPY_ELAPSED_PREFIX, COPY_MASTER_CLOCK_TITLE,
    COPY_MODE_FOUR_DECK, COPY_MODE_TWO_DECK, COPY_OVERVIEW_LABEL, COPY_PAUSED_BADGE,
    COPY_PHASE_EARLY_SCALE, COPY_PHASE_LATE_SCALE, COPY_PHASE_LOCK_LABEL, COPY_PHASE_METER_TITLE,
    COPY_PLAYING_BADGE, COPY_REMAINING_PREFIX, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    format_bar_number_zh, format_bpm_readout, format_deck_title_zh, format_hot_cue_badge,
    format_loop_beats_zh, format_master_deck_label_zh, format_phase_offset_zh,
    format_pitch_percent, format_time_mmss_tenths,
};
use crate::views::dj_turntable_deck_ui::state::{
    DJ_TURNTABLE_DECK_MAX_PRIMITIVES, DeckCardLayout, DeckId, DeckViewMode, DjTurntableDeckLayout,
    DjTurntableDeckState, DjTurntableRenderStats, DjTurntableUiAction, HOT_CUE_COUNT, PointerPhase,
    TurntableDeckSnapshot,
};
use crate::views::dj_turntable_deck_ui::theme::DjTurntableStyle;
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

pub const KEY_DJ_TURNTABLE_DECK_ROOT: u64 = canvas_key("daw_dj_turntable_deck_root");
pub const KEY_DJ_TURNTABLE_DECK_CANVAS: u64 = canvas_key("daw_dj_turntable_deck_canvas");

#[must_use]
pub fn build_dj_turntable_deck_commands_with_stats(
    state: &DjTurntableDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DjTurntableRenderStats) {
    let layout = DjTurntableDeckLayout::compute(viewport_size, state.view_mode);
    let style = DjTurntableStyle::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(1024);

    let header_start = cmds.len();
    push_master_phase_header(&mut cmds, state, &layout, &style);
    let phase_header_primitives = cmds.len().saturating_sub(header_start);

    let visible_count = state.view_mode.visible_deck_count();
    let mut waveform_overview_primitives = 0usize;
    let mut platter_transport_primitives = 0usize;

    for idx in 0..visible_count {
        let deck = &state.decks[idx];
        let card = &layout.deck_cards[idx];

        let pt_start = cmds.len();
        push_deck_card_chrome_and_platter(&mut cmds, deck, card, state.view_mode, &style);
        platter_transport_primitives += cmds.len().saturating_sub(pt_start);

        let wf_start = cmds.len();
        push_deck_overview_and_waveform(&mut cmds, deck, card, state.view_mode, &style);
        waveform_overview_primitives += cmds.len().saturating_sub(wf_start);
    }

    let footer_start = cmds.len();
    push_footer_bar(&mut cmds, state, &layout, &style);
    let footer_primitives = cmds.len().saturating_sub(footer_start);

    cmds.truncate(DJ_TURNTABLE_DECK_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        DjTurntableRenderStats {
            phase_header_primitives,
            waveform_overview_primitives,
            platter_transport_primitives,
            footer_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_dj_turntable_deck_commands(
    state: &DjTurntableDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_dj_turntable_deck_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_dj_turntable_deck_view(
    state: &DjTurntableDeckState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = DjTurntableDeckLayout::compute(viewport_size, state.view_mode);
    let style = DjTurntableStyle::from_theme(state.theme_id);
    let (cmds, stats) =
        build_dj_turntable_deck_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(style.canvas_bg.to_rgba_array());

    view.container(KEY_DJ_TURNTABLE_DECK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DJ_TURNTABLE_DECK_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DJ_TURNTABLE_DECK_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_DJ_TURNTABLE_DECK_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    view_mode: DeckViewMode,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<DjTurntableUiAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = DjTurntableDeckLayout::compute(viewport_size, view_mode);

    if rect_contains(layout.mode_two_rect, pointer_pos.x, pointer_pos.y) {
        return Some(DjTurntableUiAction::SetViewMode(DeckViewMode::TwoDeck));
    }
    if rect_contains(layout.mode_four_rect, pointer_pos.x, pointer_pos.y) {
        return Some(DjTurntableUiAction::SetViewMode(DeckViewMode::FourDeck));
    }

    let visible_count = view_mode.visible_deck_count();
    for (idx, card) in layout.deck_cards.iter().enumerate().take(visible_count) {
        let Some(deck_id) = DeckId::from_index(idx) else {
            continue;
        };

        if rect_contains(card.master_badge_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::SetMasterDeck(deck_id));
        }
        if rect_contains(card.sync_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::ToggleSync(deck_id));
        }
        if rect_contains(card.key_lock_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::ToggleKeyLock(deck_id));
        }
        if rect_contains(card.quantize_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::ToggleQuantize(deck_id));
        }
        if rect_contains(card.slip_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::ToggleSlipMode(deck_id));
        }
        if rect_contains(card.pitch_bar_rect, pointer_pos.x, pointer_pos.y) {
            let delta = match view_mode {
                DeckViewMode::TwoDeck => {
                    let mid_y = card.pitch_bar_rect.origin.y + card.pitch_bar_rect.size.y * 0.5;
                    if pointer_pos.y < mid_y { 0.5 } else { -0.5 }
                }
                DeckViewMode::FourDeck => {
                    let mid_x = card.pitch_bar_rect.origin.x + card.pitch_bar_rect.size.x * 0.5;
                    if pointer_pos.x >= mid_x { 0.5 } else { -0.5 }
                }
            };
            return Some(DjTurntableUiAction::AdjustPitchPercent {
                deck: deck_id,
                delta_percent: delta,
            });
        }
        for (cue_idx, cue_rect) in card.hot_cue_rects.iter().enumerate().take(HOT_CUE_COUNT) {
            if rect_contains(*cue_rect, pointer_pos.x, pointer_pos.y) {
                return Some(DjTurntableUiAction::TriggerHotCue {
                    deck: deck_id,
                    cue_index: cue_idx as u8,
                });
            }
        }
        if rect_contains(card.platter_hit_rect, pointer_pos.x, pointer_pos.y) {
            return Some(DjTurntableUiAction::TogglePlay(deck_id));
        }
    }

    None
}

fn push_master_phase_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjTurntableDeckState,
    layout: &DjTurntableDeckLayout,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: DjTurntableStyle::draw2d(style.canvas_bg),
        stroke: DjTurntableStyle::draw2d(style.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: DjTurntableStyle::draw2d(style.panel_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 8.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        13.5,
        DjTurntableStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 27.0, 270.0, 14.0),
        COPY_VIEW_SUBTITLE,
        9.5,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));

    let lcd_rect = Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 46.0, 136.0, 28.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(style.lcd_bg),
        stroke: DjTurntableStyle::draw2d(style.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 8.0,
            lcd_rect.origin.y + 6.0,
            lcd_rect.size.x - 16.0,
            16.0,
        ),
        format_bpm_readout(state.master_bpm_milli),
        13.0,
        DjTurntableStyle::draw2d(style.lcd_digits),
    ));

    let master_swatch = style.deck_swatch(state.master_deck.index());
    let master_pill = Rect::new(
        lcd_rect.origin.x + lcd_rect.size.x + 8.0,
        lcd_rect.origin.y,
        104.0,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: master_pill,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(master_swatch.fill),
        stroke: DjTurntableStyle::draw2d(master_swatch.border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            master_pill.origin.x + 8.0,
            master_pill.origin.y + 7.0,
            master_pill.size.x - 16.0,
            14.0,
        ),
        format!(
            "{} · {}",
            COPY_MASTER_CLOCK_TITLE,
            format_master_deck_label_zh(state.master_deck.letter())
        ),
        10.0,
        DjTurntableStyle::draw2d(master_swatch.label_on_fill),
    ));

    push_phase_meter_panel(cmds, state, layout.phase_meter_rect, style);

    push_mode_button(
        cmds,
        layout.mode_two_rect,
        COPY_MODE_TWO_DECK,
        state.view_mode == DeckViewMode::TwoDeck,
        style,
    );
    push_mode_button(
        cmds,
        layout.mode_four_rect,
        COPY_MODE_FOUR_DECK,
        state.view_mode == DeckViewMode::FourDeck,
        style,
    );

    let mode_hint_rect = Rect::new(
        layout.mode_two_rect.origin.x,
        layout.mode_two_rect.origin.y + 34.0,
        layout.mode_four_rect.origin.x + layout.mode_four_rect.size.x
            - layout.mode_two_rect.origin.x,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_hint_rect,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(style.card_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let active_playing = state
        .decks
        .iter()
        .take(state.view_mode.visible_deck_count())
        .filter(|d| d.playing)
        .count();
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mode_hint_rect.origin.x + 8.0,
            mode_hint_rect.origin.y + 6.0,
            mode_hint_rect.size.x - 16.0,
            14.0,
        ),
        format!(
            "{} 路活跃 · {active_playing} 路播放中",
            state.view_mode.visible_deck_count()
        ),
        10.0,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));
}

fn push_phase_meter_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjTurntableDeckState,
    rect: Rect,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DjTurntableStyle::draw2d(style.card_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 5.0, 96.0, 14.0),
        COPY_PHASE_METER_TITLE,
        10.5,
        DjTurntableStyle::draw2d(style.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 112.0, rect.origin.y + 5.0, 56.0, 14.0),
        COPY_PHASE_EARLY_SCALE,
        9.0,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));
    let center_x = rect.origin.x + rect.size.x * 0.54;
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 24.0, rect.origin.y + 5.0, 56.0, 14.0),
        COPY_PHASE_LOCK_LABEL,
        9.0,
        DjTurntableStyle::draw2d(style.phase_lock),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 56.0,
            rect.origin.y + 5.0,
            50.0,
            14.0,
        ),
        COPY_PHASE_LATE_SCALE,
        9.0,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));

    let track_x = rect.origin.x + 108.0;
    let track_w = (rect.size.x - 196.0).max(120.0);
    let track_y = rect.origin.y + 22.0;
    let track_h = (rect.size.y - 28.0).max(32.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track_x, track_y, track_w, track_h),
        radii: [4.0; 4],
        fill: DjTurntableStyle::draw2d(style.meter_track),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let zero_x = track_x + track_w * 0.5;
    let lock_band_w = track_w * 0.12;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            zero_x - lock_band_w * 0.5,
            track_y + 1.0,
            lock_band_w,
            track_h - 2.0,
        ),
        radii: [2.0; 4],
        fill: DjTurntableStyle::draw2d(style.phase_lock_soft),
        stroke: DjTurntableStyle::draw2d(style.phase_lock_soft),
        stroke_width: 0.0,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, track_y),
        end: Vec2::new(zero_x, track_y + track_h),
        color: DjTurntableStyle::draw2d(style.phase_lock),
        width: 1.5,
        opacity: 0.95,
    });

    let visible_count = state.view_mode.visible_deck_count();
    let lane_h = track_h / visible_count as f32;
    for (idx, deck) in state.decks.iter().enumerate().take(visible_count) {
        let lane_cy = track_y + lane_h * (idx as f32 + 0.5);
        let clamped_err = deck.phase_error_beats.clamp(-0.5, 0.5);
        let cursor_x = zero_x + clamped_err * (track_w * 0.92);
        let phase_col = style.phase_color(clamped_err.abs());
        let swatch = style.deck_swatch(idx);

        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 12.0, lane_cy - 6.0, 90.0, 12.0),
            format!(
                "{} {}",
                format_deck_title_zh(deck.id.letter()),
                format_phase_offset_zh(clamped_err)
            ),
            9.0,
            DjTurntableStyle::draw2d(style.text_secondary),
        ));

        let bar_left = zero_x.min(cursor_x);
        let bar_w = (cursor_x - zero_x).abs().max(4.0);
        let bar_h = (lane_h - 4.0).clamp(4.0, 8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_left, lane_cy - bar_h * 0.5, bar_w, bar_h),
            radii: [2.0; 4],
            fill: DjTurntableStyle::draw2d(phase_col),
            stroke: DjTurntableStyle::draw2d(phase_col),
            stroke_width: 0.0,
            opacity: 0.92,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cursor_x, lane_cy),
            radius: (bar_h * 0.55).clamp(3.0, 4.5),
            fill: DjTurntableStyle::draw2d(swatch.accent_bar),
            stroke: DjTurntableStyle::draw2d(style.text_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }
}

fn push_mode_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(if active {
            style.accent_primary
        } else {
            style.card_bg
        }),
        stroke: DjTurntableStyle::draw2d(if active {
            style.selection_border
        } else {
            style.control_border
        }),
        stroke_width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 7.0,
            rect.size.x - 16.0,
            14.0,
        ),
        label,
        10.5,
        DjTurntableStyle::draw2d(if active {
            style.text_on_accent
        } else {
            style.text_primary
        }),
    ));
}

fn push_deck_card_chrome_and_platter(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    card: &DeckCardLayout,
    view_mode: DeckViewMode,
    style: &DjTurntableStyle,
) {
    let swatch = style.deck_swatch(deck.id.index());
    let is_compact = view_mode == DeckViewMode::FourDeck;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card.card_rect,
        radii: [8.0; 4],
        fill: DjTurntableStyle::draw2d(style.panel_bg),
        stroke: DjTurntableStyle::draw2d(if deck.is_master {
            swatch.border
        } else {
            style.border_subtle
        }),
        stroke_width: if deck.is_master { 1.6 } else { 1.0 },
        opacity: 1.0,
    });

    let hdr = card.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(style.card_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let deck_pill = Rect::new(
        hdr.origin.x + 4.0,
        hdr.origin.y + 3.0,
        56.0,
        hdr.size.y - 6.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: deck_pill,
        radii: [4.0; 4],
        fill: DjTurntableStyle::draw2d(swatch.fill),
        stroke: DjTurntableStyle::draw2d(swatch.border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            deck_pill.origin.x + 6.0,
            deck_pill.origin.y + 3.0,
            deck_pill.size.x - 10.0,
            14.0,
        ),
        format_deck_title_zh(deck.id.letter()),
        10.0,
        DjTurntableStyle::draw2d(swatch.label_on_fill),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: card.master_badge_rect,
        radii: [4.0; 4],
        fill: DjTurntableStyle::draw2d(if deck.is_master {
            style.accent_primary
        } else {
            style.overlay_bg
        }),
        stroke: DjTurntableStyle::draw2d(if deck.is_master {
            style.selection_border
        } else {
            style.border_subtle
        }),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.master_badge_rect.origin.x + 6.0,
            card.master_badge_rect.origin.y + 3.0,
            card.master_badge_rect.size.x - 10.0,
            14.0,
        ),
        if deck.is_master {
            format_master_deck_label_zh(deck.id.letter())
        } else if deck.playing {
            COPY_PLAYING_BADGE.to_string()
        } else {
            COPY_PAUSED_BADGE.to_string()
        },
        9.5,
        DjTurntableStyle::draw2d(if deck.is_master {
            style.text_on_accent
        } else {
            style.text_secondary
        }),
    ));

    let title_x = card.master_badge_rect.origin.x + card.master_badge_rect.size.x + 8.0;
    let right_metrics_w = if is_compact { 210.0 } else { 280.0 };
    let title_w = (hdr.origin.x + hdr.size.x - right_metrics_w - title_x).max(90.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, hdr.origin.y + 6.0, title_w, 16.0),
        deck.track_title.clone(),
        if is_compact { 10.5 } else { 11.5 },
        DjTurntableStyle::draw2d(style.text_primary),
    ));

    let key_badge = Rect::new(
        hdr.origin.x + hdr.size.x - right_metrics_w + 4.0,
        hdr.origin.y + 3.0,
        38.0,
        hdr.size.y - 6.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: key_badge,
        radii: [4.0; 4],
        fill: DjTurntableStyle::draw2d(style.accent_soft),
        stroke: DjTurntableStyle::draw2d(style.accent_primary),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            key_badge.origin.x + 8.0,
            key_badge.origin.y + 3.0,
            26.0,
            14.0,
        ),
        deck.camelot_key.clone(),
        10.0,
        DjTurntableStyle::draw2d(style.text_primary),
    ));

    let bpm_x = key_badge.origin.x + key_badge.size.x + 8.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(bpm_x, hdr.origin.y + 6.0, 92.0, 14.0),
        format_bpm_readout(deck.bpm_milli),
        10.5,
        DjTurntableStyle::draw2d(style.lcd_digits),
    ));

    let pitch_text_x = bpm_x + 90.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(pitch_text_x, hdr.origin.y + 6.0, 68.0, 14.0),
        format_pitch_percent(deck.pitch_percent),
        10.0,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));

    push_vinyl_platter(cmds, deck, card, style);
    push_pitch_fader(cmds, deck, card.pitch_bar_rect, view_mode, style);

    push_status_capsule(
        cmds,
        card.sync_rect,
        COPY_CAPSULE_SYNC,
        deck.sync_enabled,
        style.phase_lock,
        style.phase_lock_soft,
        style,
    );
    push_status_capsule(
        cmds,
        card.key_lock_rect,
        COPY_CAPSULE_KEY_LOCK,
        deck.key_lock_enabled,
        style.accent_primary,
        style.accent_soft,
        style,
    );
    push_status_capsule(
        cmds,
        card.quantize_rect,
        COPY_CAPSULE_QUANTIZE,
        deck.quantize_enabled,
        style.phase_warn,
        style.phase_warn_soft,
        style,
    );
    push_status_capsule(
        cmds,
        card.slip_rect,
        COPY_CAPSULE_SLIP,
        deck.slip_mode_enabled,
        style.slip_ghost,
        style.overlay_bg,
        style,
    );
}

fn push_vinyl_platter(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    card: &DeckCardLayout,
    style: &DjTurntableStyle,
) {
    let center = card.platter_center;
    let outer_r = card.platter_radius;
    let disc_r = outer_r * 0.90;
    let groove_outer_r = outer_r * 0.74;
    let groove_inner_r = outer_r * 0.56;
    let label_r = outer_r * 0.34;
    let spindle_r = (outer_r * 0.08).max(3.5);
    let swatch = style.deck_swatch(deck.id.index());

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: outer_r,
        fill: DjTurntableStyle::draw2d(style.platter_outer),
        stroke: DjTurntableStyle::draw2d(if deck.playing {
            swatch.accent_bar
        } else {
            style.border_strong
        }),
        stroke_width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: disc_r,
        fill: DjTurntableStyle::draw2d(style.platter_disc),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: groove_outer_r,
        fill: DjTurntableStyle::draw2d(style.platter_disc),
        stroke: DjTurntableStyle::draw2d(style.platter_groove),
        stroke_width: 0.8,
        opacity: 0.65,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: groove_inner_r,
        fill: DjTurntableStyle::draw2d(style.platter_disc),
        stroke: DjTurntableStyle::draw2d(style.platter_groove),
        stroke_width: 0.8,
        opacity: 0.65,
    });

    if deck.slip_mode_enabled {
        let slip_theta = deck.slip_angle_rad - FRAC_PI_2;
        let sc = slip_theta.cos();
        let ss = slip_theta.sin();
        let seg1_in = Vec2::new(
            center.x + sc * (label_r + 3.0),
            center.y + ss * (label_r + 3.0),
        );
        let seg1_out = Vec2::new(
            center.x + sc * (outer_r * 0.58),
            center.y + ss * (outer_r * 0.58),
        );
        let seg2_in = Vec2::new(
            center.x + sc * (outer_r * 0.66),
            center.y + ss * (outer_r * 0.66),
        );
        let seg2_out = Vec2::new(
            center.x + sc * (disc_r - 3.0),
            center.y + ss * (disc_r - 3.0),
        );
        cmds.push(Draw2dCommand::Line {
            start: seg1_in,
            end: seg1_out,
            color: DjTurntableStyle::draw2d(style.slip_ghost),
            width: 2.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Line {
            start: seg2_in,
            end: seg2_out,
            color: DjTurntableStyle::draw2d(style.slip_ghost),
            width: 2.0,
            opacity: 0.85,
        });
        cmds.push(Draw2dCommand::Circle {
            center: seg2_out,
            radius: 3.2,
            fill: DjTurntableStyle::draw2d(style.slip_ghost),
            stroke: DjTurntableStyle::draw2d(style.text_primary),
            stroke_width: 0.8,
            opacity: 0.9,
        });
    }

    let theta = deck.platter_angle_rad - FRAC_PI_2;
    let cos_t = theta.cos();
    let sin_t = theta.sin();
    let needle_in = Vec2::new(
        center.x + cos_t * (label_r + 2.0),
        center.y + sin_t * (label_r + 2.0),
    );
    let needle_out = Vec2::new(
        center.x + cos_t * (disc_r - 2.0),
        center.y + sin_t * (disc_r - 2.0),
    );
    cmds.push(Draw2dCommand::Line {
        start: needle_in,
        end: needle_out,
        color: DjTurntableStyle::draw2d(style.platter_needle),
        width: 3.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: needle_out,
        radius: 3.8,
        fill: DjTurntableStyle::draw2d(swatch.accent_bar),
        stroke: DjTurntableStyle::draw2d(style.text_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: label_r,
        fill: DjTurntableStyle::draw2d(swatch.fill),
        stroke: DjTurntableStyle::draw2d(swatch.border),
        stroke_width: 1.4,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: spindle_r,
        fill: DjTurntableStyle::draw2d(style.platter_outer),
        stroke: DjTurntableStyle::draw2d(style.text_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 10.0, center.y - label_r * 0.72, 20.0, 14.0),
        deck.id.letter().to_string(),
        10.5,
        DjTurntableStyle::draw2d(swatch.label_on_fill),
    ));
}

fn push_pitch_fader(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    rect: Rect,
    view_mode: DeckViewMode,
    style: &DjTurntableStyle,
) {
    let limit = f32::from(deck.pitch_range_percent).max(8.0);
    let norm = (deck.pitch_percent / limit).clamp(-1.0, 1.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: DjTurntableStyle::draw2d(style.card_bg),
        stroke: DjTurntableStyle::draw2d(style.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    match view_mode {
        DeckViewMode::TwoDeck => {
            let cx = rect.origin.x + rect.size.x * 0.5;
            let top = rect.origin.y + 18.0;
            let bottom = rect.origin.y + rect.size.y - 18.0;
            let mid_y = (top + bottom) * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx, top),
                end: Vec2::new(cx, bottom),
                color: DjTurntableStyle::draw2d(style.border_strong),
                width: 2.0,
                opacity: 0.9,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(rect.origin.x + 6.0, mid_y),
                end: Vec2::new(rect.origin.x + rect.size.x - 6.0, mid_y),
                color: DjTurntableStyle::draw2d(style.phase_lock),
                width: 1.2,
                opacity: 0.9,
            });
            let thumb_y = mid_y - norm * ((bottom - top) * 0.45);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x + 5.0, thumb_y - 6.0, rect.size.x - 10.0, 12.0),
                radii: [3.0; 4],
                fill: DjTurntableStyle::draw2d(style.accent_primary),
                stroke: DjTurntableStyle::draw2d(style.text_primary),
                stroke_width: 0.8,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 4.0,
                    rect.origin.y + 3.0,
                    rect.size.x - 8.0,
                    12.0,
                ),
                format!("±{}%", deck.pitch_range_percent),
                8.5,
                DjTurntableStyle::draw2d(style.text_secondary),
            ));
        }
        DeckViewMode::FourDeck => {
            let cy = rect.origin.y + rect.size.y * 0.5;
            let left = rect.origin.x + 42.0;
            let right = rect.origin.x + rect.size.x - 8.0;
            let mid_x = (left + right) * 0.5;
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 4.0, rect.origin.y + 5.0, 38.0, 12.0),
                format!("±{}%", deck.pitch_range_percent),
                8.5,
                DjTurntableStyle::draw2d(style.text_secondary),
            ));
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(left, cy),
                end: Vec2::new(right, cy),
                color: DjTurntableStyle::draw2d(style.border_strong),
                width: 2.0,
                opacity: 0.9,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(mid_x, rect.origin.y + 4.0),
                end: Vec2::new(mid_x, rect.origin.y + rect.size.y - 4.0),
                color: DjTurntableStyle::draw2d(style.phase_lock),
                width: 1.2,
                opacity: 0.9,
            });
            let thumb_x = mid_x + norm * ((right - left) * 0.44);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(thumb_x - 5.0, rect.origin.y + 4.0, 10.0, rect.size.y - 8.0),
                radii: [3.0; 4],
                fill: DjTurntableStyle::draw2d(style.accent_primary),
                stroke: DjTurntableStyle::draw2d(style.text_primary),
                stroke_width: 0.8,
                opacity: 1.0,
            });
        }
    }
}

fn push_status_capsule(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_border: crate::views::studio_theme::palette::Rgba8,
    active_fill: crate::views::studio_theme::palette::Rgba8,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(if active { active_fill } else { style.card_bg }),
        stroke: DjTurntableStyle::draw2d(if active {
            active_border
        } else {
            style.control_border
        }),
        stroke_width: if active { 1.3 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 12.0).max(2.0) * 0.5,
            rect.size.x - 12.0,
            13.0,
        ),
        label,
        9.5,
        DjTurntableStyle::draw2d(if active {
            style.text_primary
        } else {
            style.text_secondary
        }),
    ));
}

fn push_deck_overview_and_waveform(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    card: &DeckCardLayout,
    view_mode: DeckViewMode,
    style: &DjTurntableStyle,
) {
    push_overview_strip(cmds, deck, card.overview_rect, view_mode, style);
    push_scrolling_waveform_canvas(cmds, deck, card.waveform_rect, view_mode, style);
}

fn push_overview_strip(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    rect: Rect,
    view_mode: DeckViewMode,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DjTurntableStyle::draw2d(style.meter_track),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let left_label_w = 56.0;
    let right_time_w = if view_mode == DeckViewMode::TwoDeck {
        170.0
    } else {
        128.0
    };
    let strip_x = rect.origin.x + left_label_w;
    let strip_w = (rect.size.x - left_label_w - right_time_w - 8.0).max(80.0);
    let strip_y = rect.origin.y + 4.0;
    let strip_h = (rect.size.y - 8.0).max(16.0);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 12.0) * 0.5,
            48.0,
            12.0,
        ),
        COPY_OVERVIEW_LABEL,
        8.5,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));

    if deck.loop_region.enabled {
        let lx = strip_x + deck.loop_region.start_track_pos.clamp(0.0, 1.0) * strip_w;
        let lw = ((deck.loop_region.end_track_pos - deck.loop_region.start_track_pos)
            .clamp(0.02, 1.0))
            * strip_w;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, strip_y, lw, strip_h),
            radii: [2.0; 4],
            fill: DjTurntableStyle::draw2d(style.loop_fill),
            stroke: DjTurntableStyle::draw2d(style.accent_primary),
            stroke_width: 0.8,
            opacity: 0.9,
        });
    }

    let max_bars = match view_mode {
        DeckViewMode::TwoDeck => 32,
        DeckViewMode::FourDeck => 16,
    };
    let peak_len = deck.overview_peaks.len().max(1);
    let bar_count = max_bars.min(peak_len);
    let step_w = strip_w / bar_count as f32;
    let bar_w = (step_w - 1.2).max(1.5);
    let mid_y = strip_y + strip_h * 0.5;
    let swatch = style.deck_swatch(deck.id.index());

    for i in 0..bar_count {
        let src_idx = (i * peak_len) / bar_count;
        let peak = deck
            .overview_peaks
            .get(src_idx)
            .copied()
            .unwrap_or(0.3)
            .clamp(0.08, 1.0);
        let h = (peak * strip_h * 0.86).max(3.0);
        let x = strip_x + i as f32 * step_w;
        let bar_ratio = (i as f32 + 0.5) / bar_count as f32;
        let bar_color = if bar_ratio <= deck.playhead_track_ratio {
            swatch.accent_bar
        } else {
            style.waveform_rms
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, mid_y - h * 0.5, bar_w, h),
            radii: [1.0; 4],
            fill: DjTurntableStyle::draw2d(bar_color),
            stroke: DjTurntableStyle::draw2d(bar_color),
            stroke_width: 0.0,
            opacity: 0.88,
        });
    }

    let ph_x = strip_x + deck.playhead_track_ratio.clamp(0.0, 1.0) * strip_w;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ph_x, strip_y - 1.0),
        end: Vec2::new(ph_x, strip_y + strip_h + 1.0),
        color: DjTurntableStyle::draw2d(style.playhead),
        width: 2.0,
        opacity: 1.0,
    });

    let time_x = strip_x + strip_w + 8.0;
    let remaining_text = format!(
        "{} {}",
        COPY_REMAINING_PREFIX,
        format_time_mmss_tenths(deck.remaining_seconds, true)
    );
    if view_mode == DeckViewMode::TwoDeck {
        let elapsed_text = format!(
            "{} {}",
            COPY_ELAPSED_PREFIX,
            format_time_mmss_tenths(deck.elapsed_seconds, false)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(time_x, rect.origin.y + 5.0, right_time_w - 8.0, 13.0),
            elapsed_text,
            9.0,
            DjTurntableStyle::draw2d(style.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(time_x, rect.origin.y + 20.0, right_time_w - 8.0, 13.0),
            remaining_text,
            9.5,
            DjTurntableStyle::draw2d(style.lcd_digits),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                time_x,
                rect.origin.y + (rect.size.y - 12.0) * 0.5,
                right_time_w - 8.0,
                13.0,
            ),
            remaining_text,
            9.0,
            DjTurntableStyle::draw2d(style.lcd_digits),
        ));
    }
}

fn push_scrolling_waveform_canvas(
    cmds: &mut Vec<Draw2dCommand>,
    deck: &TurntableDeckSnapshot,
    rect: Rect,
    view_mode: DeckViewMode,
    style: &DjTurntableStyle,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: DjTurntableStyle::draw2d(style.canvas_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 6.0;
    let inner_w = (rect.size.x - 12.0).max(80.0);
    let cue_rail_h = 18.0;
    let wave_top = rect.origin.y + cue_rail_h;
    let wave_h = (rect.size.y - cue_rail_h - 6.0).max(40.0);
    let wave_mid_y = wave_top + wave_h * 0.5;

    if deck.loop_region.enabled {
        let lx = inner_x + deck.loop_region.start_window_pos.clamp(0.0, 1.0) * inner_w;
        let rx = inner_x + deck.loop_region.end_window_pos.clamp(0.0, 1.0) * inner_w;
        let lw = (rx - lx).max(16.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(lx, wave_top, lw, wave_h),
            radii: [3.0; 4],
            fill: DjTurntableStyle::draw2d(style.loop_fill),
            stroke: DjTurntableStyle::draw2d(style.accent_primary),
            stroke_width: 1.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 4.0, wave_top + wave_h - 14.0, lw.max(76.0), 12.0),
            format_loop_beats_zh(deck.loop_region.length_beats, true),
            8.5,
            DjTurntableStyle::draw2d(style.accent_primary),
        ));
    }

    let max_grid_lines = match view_mode {
        DeckViewMode::TwoDeck => 16,
        DeckViewMode::FourDeck => 10,
    };
    let grid_step = (deck.beatgrid_lines.len() / max_grid_lines).max(1);
    for (idx, line) in deck.beatgrid_lines.iter().enumerate() {
        if idx % grid_step != 0 && !line.is_downbeat {
            continue;
        }
        let gx = inner_x + line.normalized_window_pos.clamp(0.0, 1.0) * inner_w;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(gx, wave_top),
            end: Vec2::new(gx, wave_top + wave_h),
            color: DjTurntableStyle::draw2d(if line.is_downbeat {
                style.grid_bar
            } else {
                style.grid_beat
            }),
            width: if line.is_downbeat { 1.5 } else { 0.8 },
            opacity: if line.is_downbeat { 0.9 } else { 0.55 },
        });
        if line.is_downbeat && view_mode == DeckViewMode::TwoDeck {
            cmds.push(Draw2dCommand::text(
                Rect::new(gx + 3.0, wave_top + 2.0, 52.0, 12.0),
                format_bar_number_zh(line.bar_number),
                8.0,
                DjTurntableStyle::draw2d(style.text_secondary),
            ));
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(inner_x, wave_mid_y),
        end: Vec2::new(inner_x + inner_w, wave_mid_y),
        color: DjTurntableStyle::draw2d(style.grid_subdivision),
        width: 0.9,
        opacity: 0.8,
    });

    let target_buckets = match view_mode {
        DeckViewMode::TwoDeck => 56,
        DeckViewMode::FourDeck => 28,
    };
    let src_len = deck.waveform_buckets.len().max(1);
    let bucket_count = target_buckets.min(src_len);
    let step_w = inner_w / bucket_count as f32;
    let bar_w = (step_w - 1.4).max(2.0);
    let half_max = wave_h * 0.44;

    for i in 0..bucket_count {
        let src_idx = (i * src_len) / bucket_count;
        let b = deck.waveform_buckets.get(src_idx).copied().unwrap_or(
            crate::views::dj_turntable_deck_ui::state::WaveformTriBandBucket {
                low: 0.4,
                mid: 0.3,
                high: 0.2,
            },
        );
        let x = inner_x + i as f32 * step_w;

        let low_h = (b.low.clamp(0.05, 1.0) * half_max).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, wave_mid_y - low_h, bar_w, low_h * 2.0),
            radii: [1.0; 4],
            fill: DjTurntableStyle::draw2d(style.waveform_low),
            stroke: DjTurntableStyle::draw2d(style.waveform_low),
            stroke_width: 0.0,
            opacity: 0.72,
        });

        let mid_h = (b.mid.clamp(0.04, 1.0) * half_max * 0.78).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                x + bar_w * 0.14,
                wave_mid_y - mid_h,
                (bar_w * 0.72).max(1.2),
                mid_h * 2.0,
            ),
            radii: [1.0; 4],
            fill: DjTurntableStyle::draw2d(style.waveform_mid),
            stroke: DjTurntableStyle::draw2d(style.waveform_mid),
            stroke_width: 0.0,
            opacity: 0.88,
        });

        let high_h = (b.high.clamp(0.03, 1.0) * half_max * 0.48).max(1.5);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                x + bar_w * 0.28,
                wave_mid_y - high_h,
                (bar_w * 0.44).max(1.0),
                high_h * 2.0,
            ),
            radii: [0.5; 4],
            fill: DjTurntableStyle::draw2d(style.waveform_high),
            stroke: DjTurntableStyle::draw2d(style.waveform_high),
            stroke_width: 0.0,
            opacity: 0.96,
        });
    }

    for cue in &deck.hot_cues {
        let cx = inner_x + cue.normalized_window_pos.clamp(0.02, 0.98) * inner_w;
        let cue_swatch = style.hot_cue_swatch(cue.color_index);
        let tri_top = rect.origin.y + 3.0;
        let tri_bot = wave_top + 1.0;
        cmds.push(Draw2dCommand::FillPolygon {
            points: vec![
                Vec2::new(cx - 6.0, tri_top),
                Vec2::new(cx + 6.0, tri_top),
                Vec2::new(cx, tri_bot),
            ],
            color: cue_swatch.accent_bar.to_rgba_array(),
            opacity: if cue.active { 1.0 } else { 0.82 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 6.0, tri_top - 1.0, 34.0, 12.0),
            if view_mode == DeckViewMode::TwoDeck {
                format_hot_cue_badge(cue.index)
            } else {
                format!("{}", cue.index.saturating_add(1))
            },
            8.0,
            DjTurntableStyle::draw2d(if cue.active {
                style.text_primary
            } else {
                style.text_secondary
            }),
        ));
    }

    let playhead_x = inner_x + inner_w * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, rect.origin.y + 2.0),
        end: Vec2::new(playhead_x, rect.origin.y + rect.size.y - 2.0),
        color: DjTurntableStyle::draw2d(style.playhead),
        width: 2.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::FillPolygon {
        points: vec![
            Vec2::new(playhead_x - 5.0, rect.origin.y + 2.0),
            Vec2::new(playhead_x + 5.0, rect.origin.y + 2.0),
            Vec2::new(playhead_x, rect.origin.y + 10.0),
        ],
        color: style.playhead.to_rgba_array(),
        opacity: 1.0,
    });
}

fn push_footer_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &DjTurntableDeckState,
    layout: &DjTurntableDeckLayout,
    style: &DjTurntableStyle,
) {
    let f = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: f,
        radii: [6.0; 4],
        fill: DjTurntableStyle::draw2d(style.panel_bg),
        stroke: DjTurntableStyle::draw2d(style.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + 12.0, f.origin.y + 7.0, f.size.x - 24.0, 14.0),
        state.status_message.clone(),
        9.5,
        DjTurntableStyle::draw2d(style.text_secondary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
