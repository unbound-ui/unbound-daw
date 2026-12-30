pub mod canvas;
pub mod copy;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::midi_compose_pro::{ChordInversionDirection, ScaleLockMode, TimeScaleMode};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

pub use canvas::{MidiComposeProCanvasProps, build_midi_compose_pro_canvas_commands};
pub use copy::*;
pub use state::{
    DEFAULT_GHOST_OPACITY, DEFAULT_PIXELS_PER_BEAT, DEFAULT_ROW_HEIGHT_PX, MAX_GHOST_OPACITY,
    MIN_GHOST_OPACITY, MidiComposeProAction, MidiComposeProViewState,
    MidiComposeProViewportMetrics, PreviewNoteGhost, TransformPreviewMode,
};

pub const fn midi_compose_pro_key(name: &str) -> u64 {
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

pub const KEY_MIDI_COMPOSE_PRO_ROOT: u64 = midi_compose_pro_key("daw_wf_e1_midi_compose_pro_root");
pub const KEY_MIDI_COMPOSE_PRO_TOOLBAR: u64 =
    midi_compose_pro_key("daw_wf_e1_midi_compose_pro_toolbar");
pub const KEY_MIDI_COMPOSE_PRO_CANVAS: u64 =
    midi_compose_pro_key("daw_wf_e1_midi_compose_pro_canvas");
pub const KEY_MIDI_COMPOSE_PRO_PREVIEW_CARD: u64 =
    midi_compose_pro_key("daw_wf_e1_midi_compose_pro_preview_card");
pub const KEY_MIDI_COMPOSE_PRO_MULTI_CLIP_PANEL: u64 =
    midi_compose_pro_key("daw_wf_e1_midi_compose_pro_multi_clip_panel");

pub fn apply_midi_compose_pro_action<A: Application>(
    state: &mut MidiComposeProViewState,
    runtime: &mut AppRuntime<A>,
    action: MidiComposeProAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}

pub fn build_midi_compose_pro_view(
    state: &MidiComposeProViewState,
    project: &Project,
    metrics: MidiComposeProViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_MIDI_COMPOSE_PRO_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_wf_e1_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_wf_e1_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.0),
            );
            row.badge(
                ui_key!("daw_wf_e1_status"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });

        root.text(
            ui_key!("daw_wf_e1_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(11.5),
        );

        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
            .gap(6.0);
        root.container(KEY_MIDI_COMPOSE_PRO_TOOLBAR, toolbar_desc, |bar| {
            let root_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_LABEL_ROOT}：{}",
                    root_pitch_label(state.scale_lock.root_pc)
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_LABEL_ROOT);
            bar.button_action(
                ui_key!("daw_wf_e1_root_btn"),
                root_btn,
                MidiComposeProAction::CycleRoot,
            );

            let scale_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_LABEL_SCALE}：{}",
                    scale_kind_label(state.scale_lock.scale)
                ),
            )
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_LABEL_SCALE);
            bar.button_action(
                ui_key!("daw_wf_e1_scale_btn"),
                scale_btn,
                MidiComposeProAction::NextScale,
            );

            for (idx, mode) in ScaleLockMode::ALL.iter().copied().enumerate() {
                let active = state.scale_lock.mode == mode;
                let label = scale_lock_mode_label(mode);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                bar.button_action(
                    ui_key!("daw_wf_e1_mode_btn") ^ (idx as u64 + 1),
                    btn,
                    MidiComposeProAction::SetScaleLockMode(mode),
                );
            }

            let force_btn = ButtonDesc::new(
                Rect::ZERO,
                format!(
                    "{COPY_BTN_FORCE_SCALE}（{}）",
                    force_direction_label(state.force_direction)
                ),
            )
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_BTN_FORCE_SCALE);
            bar.button_action(
                ui_key!("daw_wf_e1_force_btn"),
                force_btn,
                MidiComposeProAction::TriggerForceToScale,
            );
        });
        root.declare_semantic(KEY_MIDI_COMPOSE_PRO_TOOLBAR, Role::Toolbar, COPY_ACC_TOOLBAR);

        let main_desc = if metrics.compact_stacked {
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(8.0)
        } else {
            RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0)
        };
        root.container(ui_key!("daw_wf_e1_main"), main_desc, |main| {
            let canvas_wrap_desc = RawNodeDesc::container()
                .column()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(6.0, 6.0, 6.0, 6.0))
                .gap(6.0);
            main.container(ui_key!("daw_wf_e1_canvas_wrap"), canvas_wrap_desc, |pane| {
                let cmds = build_midi_compose_pro_canvas_commands(
                    state,
                    project,
                    MidiComposeProCanvasProps {
                        theme: state.theme,
                        canvas_size: metrics.canvas_size,
                        scale_factor: metrics.scale_factor,
                    },
                );
                pane.canvas_draw_list(
                    KEY_MIDI_COMPOSE_PRO_CANVAS,
                    Some(Vec2::new(
                        metrics.canvas_size.x.max(320.0),
                        metrics.canvas_size.y.max(200.0),
                    )),
                    cmds,
                );
                pane.declare_semantic(KEY_MIDI_COMPOSE_PRO_CANVAS, Role::Canvas, COPY_ACC_CANVAS);

                let legend_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                pane.container(ui_key!("daw_wf_e1_legend"), legend_desc, |row| {
                    row.badge(
                        ui_key!("daw_wf_e1_leg_primary"),
                        BadgeDesc::label(COPY_LEGEND_PRIMARY),
                    );
                    row.badge(
                        ui_key!("daw_wf_e1_leg_collab"),
                        BadgeDesc::label(COPY_LEGEND_COLLAB),
                    );
                    row.badge(
                        ui_key!("daw_wf_e1_leg_ghost"),
                        BadgeDesc::label(format!(
                            "{COPY_LEGEND_GHOST} {}%",
                            (state.effective_ghost_opacity() * 100.0).round() as u32
                        )),
                    );
                    row.badge(
                        ui_key!("daw_wf_e1_leg_preview"),
                        BadgeDesc::label(COPY_LEGEND_PREVIEW),
                    );
                });
            });

            let side_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(metrics.inspector_width))
                .gap(8.0);
            main.container(ui_key!("daw_wf_e1_side"), side_desc, |side| {
                let preview_card_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                    .gap(6.0);
                side.container(
                    KEY_MIDI_COMPOSE_PRO_PREVIEW_CARD,
                    preview_card_desc,
                    |card| {
                        card.text(
                            ui_key!("daw_wf_e1_preview_title"),
                            COPY_SECTION_PREVIEW,
                            TextStyle::sized(13.0),
                        );

                        let mode_row = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(4.0);
                        card.container(ui_key!("daw_wf_e1_preview_modes"), mode_row, |row| {
                            let pairs = [
                                (TransformPreviewMode::Strum, COPY_BTN_PREVIEW_STRUM),
                                (TransformPreviewMode::Humanize, COPY_BTN_PREVIEW_HUMANIZE),
                                (TransformPreviewMode::Legato, COPY_BTN_PREVIEW_LEGATO),
                                (TransformPreviewMode::None, COPY_BTN_PREVIEW_NONE),
                            ];
                            for (idx, (mode, label)) in pairs.into_iter().enumerate() {
                                let btn = ButtonDesc::new(Rect::ZERO, label)
                                    .with_variant(if state.preview_mode == mode {
                                        ButtonVariant::Primary
                                    } else {
                                        ButtonVariant::Subtle
                                    })
                                    .compact()
                                    .with_accessible_name(label);
                                row.button_action(
                                    ui_key!("daw_wf_e1_pmode") ^ (idx as u64 + 1),
                                    btn,
                                    MidiComposeProAction::SetPreviewMode(mode),
                                );
                            }
                        });

                        card.text(
                            ui_key!("daw_wf_e1_strum_params"),
                            format!(
                                "{COPY_LABEL_STRUM_DIR}：{} · {COPY_LABEL_STRUM_CURVE}：{} · {COPY_LABEL_STRUM_STEP}：{} 刻度 · {COPY_LABEL_VEL_SLOPE}：{}%",
                                strum_direction_label(state.strum.direction),
                                strum_curve_label(state.strum.curve),
                                state.strum.step_ticks,
                                state.strum.velocity_slope_pct,
                            ),
                            TextStyle::sized(11.0),
                        );

                        card.text(
                            ui_key!("daw_wf_e1_humanize_params"),
                            format!(
                                "{COPY_LABEL_SEED}：{} · {COPY_LABEL_TIMING_JITTER}：±{} 刻度 · {COPY_LABEL_VELOCITY_JITTER}：±{}",
                                state.humanize.seed,
                                state.humanize.timing_jitter_ticks,
                                state.humanize.velocity_jitter,
                            ),
                            TextStyle::sized(11.0),
                        );

                        let actions_row1 = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(4.0);
                        card.container(ui_key!("daw_wf_e1_act_row1"), actions_row1, |row| {
                            let strum_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STRUM)
                                .with_variant(ButtonVariant::Primary)
                                .compact()
                                .with_accessible_name(COPY_BTN_STRUM);
                            row.button_action(
                                ui_key!("daw_wf_e1_apply_strum"),
                                strum_btn,
                                MidiComposeProAction::TriggerStrum,
                            );

                            let hum_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_HUMANIZE)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_HUMANIZE);
                            row.button_action(
                                ui_key!("daw_wf_e1_apply_hum"),
                                hum_btn,
                                MidiComposeProAction::TriggerHumanize,
                            );

                            let leg_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_LEGATO)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_LEGATO);
                            row.button_action(
                                ui_key!("daw_wf_e1_apply_leg"),
                                leg_btn,
                                MidiComposeProAction::TriggerLegato,
                            );
                        });

                        let actions_row2 = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(4.0);
                        card.container(ui_key!("daw_wf_e1_act_row2"), actions_row2, |row| {
                            let clean_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEANUP)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_CLEANUP);
                            row.button_action(
                                ui_key!("daw_wf_e1_apply_clean"),
                                clean_btn,
                                MidiComposeProAction::TriggerCleanup,
                            );

                            let dbl_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TIME_DOUBLE)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_TIME_DOUBLE);
                            row.button_action(
                                ui_key!("daw_wf_e1_time_dbl"),
                                dbl_btn,
                                MidiComposeProAction::TriggerTimeScale(TimeScaleMode::Double),
                            );

                            let rev_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REVERSE)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_REVERSE);
                            row.button_action(
                                ui_key!("daw_wf_e1_reverse"),
                                rev_btn,
                                MidiComposeProAction::TriggerReverse,
                            );

                            let inv_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_INVERT_UP)
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(COPY_BTN_INVERT_UP);
                            row.button_action(
                                ui_key!("daw_wf_e1_inv_up"),
                                inv_btn,
                                MidiComposeProAction::TriggerChordInversion(
                                    ChordInversionDirection::Up,
                                ),
                            );
                        });
                    },
                );
                side.declare_semantic(
                    KEY_MIDI_COMPOSE_PRO_PREVIEW_CARD,
                    Role::Group,
                    COPY_ACC_PREVIEW_CARD,
                );

                let multi_card_desc = RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
                    .gap(6.0);
                side.container(
                    KEY_MIDI_COMPOSE_PRO_MULTI_CLIP_PANEL,
                    multi_card_desc,
                    |panel| {
                        panel.text(
                            ui_key!("daw_wf_e1_multi_title"),
                            COPY_SECTION_MULTI_CLIP,
                            TextStyle::sized(13.0),
                        );

                        if let Some(session) = &state.session {
                            for (idx, (key, slot)) in session.slots.iter().enumerate() {
                                let track_name = project
                                    .tracks
                                    .get(&key.track_id)
                                    .map(|t| t.name.as_str())
                                    .unwrap_or("未命名轨道");
                                let role_text = clip_role_label(slot.role);
                                let row_desc = RawNodeDesc::container()
                                    .row()
                                    .width(Dim::percent(100.0))
                                    .gap(6.0);
                                panel.container(
                                    ui_key!("daw_wf_e1_slot_row") ^ (idx as u64 + 1),
                                    row_desc,
                                    |row| {
                                        row.text(
                                            ui_key!("daw_wf_e1_slot_name") ^ (idx as u64 + 1),
                                            track_name,
                                            TextStyle::sized(11.5),
                                        );
                                        let role_btn = ButtonDesc::new(Rect::ZERO, role_text)
                                            .with_variant(if slot.role.is_editable() {
                                                ButtonVariant::Primary
                                            } else {
                                                ButtonVariant::Subtle
                                            })
                                            .compact()
                                            .with_accessible_name(format!(
                                                "{track_name}：{role_text}"
                                            ));
                                        row.button_action(
                                            ui_key!("daw_wf_e1_slot_btn") ^ (idx as u64 + 1),
                                            role_btn,
                                            MidiComposeProAction::CycleClipRole(*key),
                                        );
                                    },
                                );
                            }
                        }

                        let joint_row = RawNodeDesc::container()
                            .row()
                            .width(Dim::percent(100.0))
                            .gap(6.0);
                        panel.container(ui_key!("daw_wf_e1_joint_row"), joint_row, |row| {
                            let up_btn =
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_JOINT_TRANSPOSE_UP)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_BTN_JOINT_TRANSPOSE_UP);
                            row.button_action(
                                ui_key!("daw_wf_e1_joint_up"),
                                up_btn,
                                MidiComposeProAction::TriggerJointTranspose(1),
                            );

                            let down_btn =
                                ButtonDesc::new(Rect::ZERO, COPY_BTN_JOINT_TRANSPOSE_DOWN)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(COPY_BTN_JOINT_TRANSPOSE_DOWN);
                            row.button_action(
                                ui_key!("daw_wf_e1_joint_down"),
                                down_btn,
                                MidiComposeProAction::TriggerJointTranspose(-1),
                            );
                        });
                    },
                );
                side.declare_semantic(
                    KEY_MIDI_COMPOSE_PRO_MULTI_CLIP_PANEL,
                    Role::Group,
                    COPY_ACC_TRACK_LIST,
                );
            });
        });

        root.declare_semantic(KEY_MIDI_COMPOSE_PRO_ROOT, Role::Group, COPY_PANEL_TITLE);
    });
}
