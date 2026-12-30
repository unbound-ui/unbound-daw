use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::markov_lsystem_studio_ui::copy::{
    COPY_BAKE_MIDI_CLIP, COPY_EVOLUTION_CYCLE, COPY_EVOLUTION_TITLE, COPY_FREEZE_PITCH,
    COPY_FREEZE_PROBABILITY, COPY_FREEZE_RHYTHM, COPY_FREEZE_VELOCITY, COPY_HARMONY_OFF,
    COPY_HARMONY_ON, COPY_HARMONY_SNAP, COPY_MUTATION_RATE, COPY_SEED_LABEL, COPY_SEED_REROLL,
    COPY_SNAPSHOT_LABEL, format_bake_status, format_evolution_bars, format_percent,
    format_seed_hex,
};
use crate::views::markov_lsystem_studio_ui::theme_adapter::MarkovLSystemColors;
use crate::views::markov_lsystem_studio_ui::{
    EVOLUTION_BAR_MAX_PRIMITIVES, MarkovLSystemProps, VariationSlotId,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvolutionBarLayout {
    pub panel_rect: Rect,
    pub seed_box_rect: Rect,
    pub reroll_btn_rect: Rect,
    pub freeze_rhythm_rect: Rect,
    pub freeze_pitch_rect: Rect,
    pub freeze_velocity_rect: Rect,
    pub freeze_prob_rect: Rect,
    pub snapshot_rects: [Rect; 4],
    pub mutation_track_rect: Rect,
    pub evo_dec_rect: Rect,
    pub evo_inc_rect: Rect,
    pub harmony_snap_rect: Rect,
    pub bake_cta_rect: Rect,
}

impl EvolutionBarLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(560.0);

        let row1_y = rect.origin.y + 30.0;
        let row1_h = 30.0;
        let seed_w = 186.0;
        let seed_box_rect = Rect::new(inner_x, row1_y, seed_w, row1_h);
        let reroll_btn_rect = Rect::new(inner_x + seed_w + 8.0, row1_y, 76.0, row1_h);

        let freeze_x = reroll_btn_rect.origin.x + reroll_btn_rect.size.x + 14.0;
        let freeze_w = ((inner_w - 496.0) / 4.0).clamp(74.0, 108.0);
        let freeze_gap = 6.0;
        let freeze_rhythm_rect = Rect::new(freeze_x, row1_y, freeze_w, row1_h);
        let freeze_pitch_rect =
            Rect::new(freeze_x + (freeze_w + freeze_gap), row1_y, freeze_w, row1_h);
        let freeze_velocity_rect = Rect::new(
            freeze_x + (freeze_w + freeze_gap) * 2.0,
            row1_y,
            freeze_w,
            row1_h,
        );
        let freeze_prob_rect = Rect::new(
            freeze_x + (freeze_w + freeze_gap) * 3.0,
            row1_y,
            freeze_w,
            row1_h,
        );

        let snap_btn_w = 30.0;
        let snap_gap = 5.0;
        let snap_total_w = snap_btn_w * 4.0 + snap_gap * 3.0;
        let snap_start_x =
            (inner_x + inner_w - snap_total_w).max(freeze_prob_rect.origin.x + freeze_w + 14.0);
        let mut snapshot_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for (idx, slot) in snapshot_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                snap_start_x + idx as f32 * (snap_btn_w + snap_gap),
                row1_y,
                snap_btn_w,
                row1_h,
            );
        }

        let row2_y = rect.origin.y + 72.0;
        let row2_h = 34.0;
        let mutation_track_rect = Rect::new(
            inner_x + 56.0,
            row2_y + 11.0,
            (inner_w * 0.22).clamp(120.0, 220.0),
            12.0,
        );

        let evo_x = mutation_track_rect.origin.x + mutation_track_rect.size.x + 56.0;
        let evo_dec_rect = Rect::new(evo_x + 76.0, row2_y + 4.0, 24.0, 26.0);
        let evo_inc_rect = Rect::new(evo_x + 154.0, row2_y + 4.0, 24.0, 26.0);

        let harmony_x = evo_inc_rect.origin.x + evo_inc_rect.size.x + 16.0;
        let bake_w = 180.0;
        let bake_cta_rect = Rect::new(inner_x + inner_w - bake_w, row2_y, bake_w, row2_h);
        let harmony_w = (bake_cta_rect.origin.x - 14.0 - harmony_x).clamp(130.0, 220.0);
        let harmony_snap_rect = Rect::new(harmony_x, row2_y + 2.0, harmony_w, 30.0);

        Self {
            panel_rect: rect,
            seed_box_rect,
            reroll_btn_rect,
            freeze_rhythm_rect,
            freeze_pitch_rect,
            freeze_velocity_rect,
            freeze_prob_rect,
            snapshot_rects,
            mutation_track_rect,
            evo_dec_rect,
            evo_inc_rect,
            harmony_snap_rect,
            bake_cta_rect,
        }
    }
}

pub fn push_evolution_bar_commands(
    state: &MarkovLSystemProps,
    rect: Rect,
    colors: &MarkovLSystemColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let layout = EvolutionBarLayout::compute(rect);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.panel_bg),
        stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 260.0, 16.0),
        COPY_EVOLUTION_TITLE,
        12.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.snapshot_rects[0].origin.x - 62.0,
            rect.origin.y + 38.0,
            58.0,
            15.0,
        ),
        COPY_SNAPSHOT_LABEL,
        9.5,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.seed_box_rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.lcd_bg),
        stroke: MarkovLSystemColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let seed_text = format!("{COPY_SEED_LABEL} {}", format_seed_hex(state.master_seed));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.seed_box_rect.origin.x + 8.0,
            layout.seed_box_rect.origin.y + 7.0,
            layout.seed_box_rect.size.x - 16.0,
            16.0,
        ),
        &seed_text,
        9.5,
        MarkovLSystemColors::draw2d(colors.lcd_digits),
    ));

    push_control_pill(
        cmds,
        layout.reroll_btn_rect,
        COPY_SEED_REROLL,
        false,
        colors,
    );

    push_freeze_pill(
        cmds,
        layout.freeze_rhythm_rect,
        COPY_FREEZE_RHYTHM,
        state.freeze_mask.freeze_rhythm,
        colors,
    );
    push_freeze_pill(
        cmds,
        layout.freeze_pitch_rect,
        COPY_FREEZE_PITCH,
        state.freeze_mask.freeze_pitch,
        colors,
    );
    push_freeze_pill(
        cmds,
        layout.freeze_velocity_rect,
        COPY_FREEZE_VELOCITY,
        state.freeze_mask.freeze_velocity,
        colors,
    );
    push_freeze_pill(
        cmds,
        layout.freeze_prob_rect,
        COPY_FREEZE_PROBABILITY,
        state.freeze_mask.freeze_probability,
        colors,
    );

    let slots = [
        (VariationSlotId::A, "A"),
        (VariationSlotId::B, "B"),
        (VariationSlotId::C, "C"),
        (VariationSlotId::D, "D"),
    ];
    for (idx, (slot_id, label)) in slots.iter().enumerate() {
        let active = state.variation_slot == *slot_id;
        push_control_pill(cmds, layout.snapshot_rects[idx], label, active, colors);
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            layout.mutation_track_rect.origin.y - 2.0,
            48.0,
            16.0,
        ),
        COPY_MUTATION_RATE,
        10.5,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.mutation_track_rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.meter_track),
        stroke: MarkovLSystemColors::draw2d(colors.control_border),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    let mut_norm = state.mutation_rate.clamp(0.0, 1.0);
    let fill_w = (layout.mutation_track_rect.size.x * mut_norm).max(4.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            layout.mutation_track_rect.origin.x,
            layout.mutation_track_rect.origin.y,
            fill_w,
            layout.mutation_track_rect.size.y,
        ),
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            layout.mutation_track_rect.origin.x + fill_w,
            layout.mutation_track_rect.origin.y + layout.mutation_track_rect.size.y * 0.5,
        ),
        radius: 6.0,
        fill: MarkovLSystemColors::draw2d(colors.card_bg),
        stroke: MarkovLSystemColors::draw2d(colors.accent_primary),
        stroke_width: 1.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.mutation_track_rect.origin.x + layout.mutation_track_rect.size.x + 10.0,
            layout.mutation_track_rect.origin.y - 2.0,
            40.0,
            16.0,
        ),
        format_percent(mut_norm),
        10.5,
        MarkovLSystemColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.evo_dec_rect.origin.x - 74.0,
            layout.evo_dec_rect.origin.y + 5.0,
            70.0,
            16.0,
        ),
        COPY_EVOLUTION_CYCLE,
        10.0,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));
    push_control_pill(cmds, layout.evo_dec_rect, "-", false, colors);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.evo_dec_rect.origin.x + layout.evo_dec_rect.size.x + 4.0,
            layout.evo_dec_rect.origin.y + 5.0,
            48.0,
            16.0,
        ),
        format_evolution_bars(state.evolution_cycle_bars),
        10.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));
    push_control_pill(cmds, layout.evo_inc_rect, "+", false, colors);

    let harmony_state_text = if state.harmony_snap_enabled {
        format!("{COPY_HARMONY_SNAP} · {}", state.active_scale_label)
    } else {
        format!("{COPY_HARMONY_SNAP} · {COPY_HARMONY_OFF}")
    };
    let harmony_fill = if state.harmony_snap_enabled {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let harmony_stroke = if state.harmony_snap_enabled {
        colors.status_success
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.harmony_snap_rect,
        radii: [6.0; 4],
        fill: MarkovLSystemColors::draw2d(harmony_fill),
        stroke: MarkovLSystemColors::draw2d(harmony_stroke),
        stroke_width: if state.harmony_snap_enabled { 1.4 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.harmony_snap_rect.origin.x + 10.0,
            layout.harmony_snap_rect.origin.y + 7.0,
            (layout.harmony_snap_rect.size.x - 20.0).max(60.0),
            16.0,
        ),
        &harmony_state_text,
        10.0,
        MarkovLSystemColors::draw2d(colors.readable_text_on(harmony_fill)),
    ));

    let bake_fill = colors.accent_primary;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bake_cta_rect,
        radii: [6.0; 4],
        fill: MarkovLSystemColors::draw2d(bake_fill),
        stroke: MarkovLSystemColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    let bake_label = format!(
        "{COPY_BAKE_MIDI_CLIP} ({})",
        format_bake_status(state.baked_clip_count)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bake_cta_rect.origin.x + 10.0,
            layout.bake_cta_rect.origin.y + 9.0,
            layout.bake_cta_rect.size.x - 20.0,
            16.0,
        ),
        &bake_label,
        10.5,
        MarkovLSystemColors::draw2d(colors.readable_text_on(bake_fill)),
    ));

    if state.harmony_snap_enabled {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + rect.size.x - 70.0,
                rect.origin.y + 8.0,
                58.0,
                15.0,
            ),
            COPY_HARMONY_ON,
            9.5,
            MarkovLSystemColors::draw2d(colors.status_success),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= EVOLUTION_BAR_MAX_PRIMITIVES);
    count
}

fn push_freeze_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    locked: bool,
    colors: &MarkovLSystemColors,
) {
    let fill = if locked {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let stroke = if locked {
        colors.status_warning
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(fill),
        stroke: MarkovLSystemColors::draw2d(stroke),
        stroke_width: if locked { 1.5 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 10.0, rect.origin.y + rect.size.y * 0.5),
        radius: 3.5,
        fill: MarkovLSystemColors::draw2d(if locked {
            colors.status_warning
        } else {
            colors.meter_off
        }),
        stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 18.0,
            rect.origin.y + 7.0,
            (rect.size.x - 22.0).max(32.0),
            15.0,
        ),
        label,
        9.5,
        MarkovLSystemColors::draw2d(colors.readable_text_on(fill)),
    ));
}

fn push_control_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    colors: &MarkovLSystemColors,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.border_strong
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(fill),
        stroke: MarkovLSystemColors::draw2d(stroke),
        stroke_width: if active { 1.3 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y * 0.5 - 6.0).max(2.0),
            (rect.size.x - 10.0).max(12.0),
            15.0,
        ),
        label,
        10.0,
        MarkovLSystemColors::draw2d(colors.readable_text_on(fill)),
    ));
}
