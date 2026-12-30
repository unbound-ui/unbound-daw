use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::control_room_ui::copy::{
    COPY_ACC_MATRIX, COPY_BTN_DIM, COPY_BTN_MONO, COPY_BTN_MUTE, COPY_BTN_POLARITY_L,
    COPY_BTN_SIDE, COPY_BTN_SWAP_LR, COPY_BTN_TALKBACK, COPY_BTN_TALKBACK_IDLE,
    COPY_CROSSOVER_LABEL, COPY_CUE_TARGET_1, COPY_CUE_TARGET_2, COPY_CUE_TARGET_3,
    COPY_CUE_TARGET_4, COPY_SECTION_BAND_SOLO, COPY_SECTION_MONITOR_MATRIX, COPY_SECTION_TALKBACK,
    format_talkback_dim_readout, format_trim_readout,
};
use crate::views::control_room_ui::theme_bridge::ControlRoomColors;
use crate::views::control_room_ui::view_model::{
    BAND_SOLO_COUNT, BandSoloMode, CUE_TARGET_COUNT, ChannelCheckMode, ControlRoomAction,
    ControlRoomViewState, MONITOR_SLOT_COUNT, MonitorSlotId, TalkbackMode,
};

pub const MAX_MONITOR_MATRIX_PRIMITIVES: usize = 420;
const FUNCTION_BTN_COUNT: usize = 6;

const fn matrix_key(name: &str) -> u64 {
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

pub const KEY_CR_MATRIX_PANEL: u64 = matrix_key("daw_cr_matrix_panel");
pub const KEY_CR_MATRIX_CANVAS: u64 = matrix_key("daw_cr_matrix_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixHitTarget {
    Slot(MonitorSlotId),
    Dim,
    Mute,
    Mono,
    Side,
    PolarityLeft,
    SwapLr,
    BandSolo(BandSoloMode),
    TalkbackTrigger,
    TalkbackMode(TalkbackMode),
    CueTarget(usize),
}

impl MatrixHitTarget {
    pub const fn to_action(self) -> ControlRoomAction {
        match self {
            Self::Slot(slot) => ControlRoomAction::SelectSlot(slot),
            Self::Dim => ControlRoomAction::ToggleDim,
            Self::Mute => ControlRoomAction::ToggleMute,
            Self::Mono => ControlRoomAction::ToggleChannelCheck(ChannelCheckMode::MonoSum),
            Self::Side => ControlRoomAction::ToggleChannelCheck(ChannelCheckMode::SideDiff),
            Self::PolarityLeft => {
                ControlRoomAction::ToggleChannelCheck(ChannelCheckMode::PolarityInvertLeft)
            }
            Self::SwapLr => ControlRoomAction::ToggleChannelCheck(ChannelCheckMode::SwapLR),
            Self::BandSolo(band) => ControlRoomAction::SelectBandSolo(band),
            Self::TalkbackTrigger => ControlRoomAction::ToggleTalkback,
            Self::TalkbackMode(mode) => ControlRoomAction::SetTalkbackMode(mode),
            Self::CueTarget(idx) => ControlRoomAction::ToggleTalkbackCueTarget(idx),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorMatrixMetrics {
    pub width: f32,
    pub height: f32,
    pub slot_rects: [Rect; MONITOR_SLOT_COUNT],
    pub function_rects: [Rect; FUNCTION_BTN_COUNT],
    pub band_rects: [Rect; BAND_SOLO_COUNT],
    pub talkback_card_rect: Rect,
    pub talkback_btn_rect: Rect,
    pub talkback_mode_rects: [Rect; 3],
    pub cue_target_rects: [Rect; CUE_TARGET_COUNT],
}

impl MonitorMatrixMetrics {
    pub fn new(width: f32, height: f32) -> Self {
        let w = width.max(300.0);
        let h = height.max(300.0);
        let pad = 12.0;
        let inner_w = (w - pad * 2.0).max(276.0);
        let gap = 8.0;

        let slot_top = 26.0;
        let slot_h = (h * 0.19).clamp(54.0, 74.0);
        let slot_w = (inner_w - gap * 3.0) / 4.0;
        let mut slot_rects = [Rect::ZERO; MONITOR_SLOT_COUNT];
        for (idx, rect) in slot_rects.iter_mut().enumerate() {
            *rect = Rect::new(pad + idx as f32 * (slot_w + gap), slot_top, slot_w, slot_h);
        }

        let fn_top = slot_top + slot_h + 12.0;
        let fn_h = (h * 0.12).clamp(36.0, 48.0);
        let fn_w = (inner_w - gap * 5.0) / 6.0;
        let mut function_rects = [Rect::ZERO; FUNCTION_BTN_COUNT];
        for (idx, rect) in function_rects.iter_mut().enumerate() {
            *rect = Rect::new(pad + idx as f32 * (fn_w + gap), fn_top, fn_w, fn_h);
        }

        let band_section_top = fn_top + fn_h + 24.0;
        let band_h = (h * 0.17).clamp(48.0, 66.0);
        let band_w = (inner_w - gap * 4.0) / 5.0;
        let mut band_rects = [Rect::ZERO; BAND_SOLO_COUNT];
        for (idx, rect) in band_rects.iter_mut().enumerate() {
            *rect = Rect::new(
                pad + idx as f32 * (band_w + gap),
                band_section_top,
                band_w,
                band_h,
            );
        }

        let tb_top = band_section_top + band_h + 26.0;
        let tb_h = (h - tb_top - pad).max(86.0);
        let talkback_card_rect = Rect::new(pad, tb_top, inner_w, tb_h);

        let tb_pad = 10.0;
        let tb_btn_w = (inner_w * 0.28).clamp(84.0, 126.0);
        let tb_btn_h = (tb_h - tb_pad * 2.0 - 18.0).clamp(36.0, 56.0);
        let talkback_btn_rect = Rect::new(pad + tb_pad, tb_top + 22.0, tb_btn_w, tb_btn_h);

        let right_x = talkback_btn_rect.origin.x + talkback_btn_rect.size.x + 10.0;
        let right_w = (inner_w - tb_pad * 2.0 - tb_btn_w - 10.0).max(150.0);
        let mode_gap = 6.0;
        let mode_w = (right_w - mode_gap * 2.0) / 3.0;
        let mode_h = 24.0;
        let mut talkback_mode_rects = [Rect::ZERO; 3];
        for (idx, rect) in talkback_mode_rects.iter_mut().enumerate() {
            *rect = Rect::new(
                right_x + idx as f32 * (mode_w + mode_gap),
                tb_top + 22.0,
                mode_w,
                mode_h,
            );
        }

        let cue_w = (right_w - mode_gap * 3.0) / 4.0;
        let cue_y = tb_top + 52.0;
        let cue_h = 24.0;
        let mut cue_target_rects = [Rect::ZERO; CUE_TARGET_COUNT];
        for (idx, rect) in cue_target_rects.iter_mut().enumerate() {
            *rect = Rect::new(
                right_x + idx as f32 * (cue_w + mode_gap),
                cue_y,
                cue_w,
                cue_h,
            );
        }

        Self {
            width: w,
            height: h,
            slot_rects,
            function_rects,
            band_rects,
            talkback_card_rect,
            talkback_btn_rect,
            talkback_mode_rects,
            cue_target_rects,
        }
    }
}

fn rect_has_point(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn hit_test_monitor_matrix(point: Vec2, width: f32, height: f32) -> Option<MatrixHitTarget> {
    let metrics = MonitorMatrixMetrics::new(width, height);
    for (idx, slot) in MonitorSlotId::ALL.iter().enumerate() {
        if rect_has_point(metrics.slot_rects[idx], point) {
            return Some(MatrixHitTarget::Slot(*slot));
        }
    }

    let fn_targets = [
        MatrixHitTarget::Dim,
        MatrixHitTarget::Mute,
        MatrixHitTarget::Mono,
        MatrixHitTarget::Side,
        MatrixHitTarget::PolarityLeft,
        MatrixHitTarget::SwapLr,
    ];
    for (idx, target) in fn_targets.iter().enumerate() {
        if rect_has_point(metrics.function_rects[idx], point) {
            return Some(*target);
        }
    }

    for (idx, band) in BandSoloMode::ALL.iter().enumerate() {
        if rect_has_point(metrics.band_rects[idx], point) {
            return Some(MatrixHitTarget::BandSolo(*band));
        }
    }

    if rect_has_point(metrics.talkback_btn_rect, point) {
        return Some(MatrixHitTarget::TalkbackTrigger);
    }
    for (idx, mode) in TalkbackMode::ALL.iter().enumerate() {
        if rect_has_point(metrics.talkback_mode_rects[idx], point) {
            return Some(MatrixHitTarget::TalkbackMode(*mode));
        }
    }
    for (idx, rect) in metrics.cue_target_rects.iter().enumerate() {
        if rect_has_point(*rect, point) {
            return Some(MatrixHitTarget::CueTarget(idx));
        }
    }

    None
}

pub fn build_monitor_matrix_draw_commands(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = MonitorMatrixMetrics::new(width, height);
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(144);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: ControlRoomColors::draw2d(colors.canvas_bg),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 7.0, (metrics.width - 24.0).max(160.0), 15.0),
        COPY_SECTION_MONITOR_MATRIX,
        11.0,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));

    for (idx, slot_item) in state.slots.iter().enumerate() {
        let rect = metrics.slot_rects[idx];
        let active = state.active_slot == slot_item.id;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let border = if active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [7.0; 4],
            fill: ControlRoomColors::draw2d(fill),
            stroke: ControlRoomColors::draw2d(border),
            stroke_width: if active { 1.8 } else { 1.0 },
            opacity: 1.0,
        });

        let led_color = if active {
            colors.status_success
        } else {
            colors.meter_off
        };
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + rect.size.x - 10.0, rect.origin.y + 10.0),
            radius: 3.5,
            fill: ControlRoomColors::draw2d(led_color),
            stroke: ControlRoomColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 7.0,
                (rect.size.x - 24.0).max(40.0),
                16.0,
            ),
            slot_item.id.label_zh(),
            12.0,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 25.0,
                (rect.size.x - 14.0).max(40.0),
                14.0,
            ),
            format_trim_readout(slot_item.trim_db),
            9.5,
            ControlRoomColors::draw2d(if active {
                colors.lcd_digits
            } else {
                colors.text_secondary
            }),
        ));
        if rect.size.y >= 58.0 {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 8.0,
                    rect.origin.y + 41.0,
                    (rect.size.x - 14.0).max(40.0),
                    12.0,
                ),
                slot_item.id.output_pair_label(),
                8.5,
                ControlRoomColors::draw2d(colors.text_secondary),
            ));
        }
    }

    let fn_specs = [
        (
            COPY_BTN_DIM,
            state.dim_active,
            colors.status_warning,
            colors.status_warning_soft,
        ),
        (
            COPY_BTN_MUTE,
            state.mute_active,
            colors.status_error,
            colors.status_error_soft,
        ),
        (
            COPY_BTN_MONO,
            state.channel_check == ChannelCheckMode::MonoSum,
            colors.accent_primary,
            colors.accent_soft,
        ),
        (
            COPY_BTN_SIDE,
            state.channel_check == ChannelCheckMode::SideDiff,
            colors.status_info,
            colors.status_info_soft,
        ),
        (
            COPY_BTN_POLARITY_L,
            state.channel_check == ChannelCheckMode::PolarityInvertLeft,
            colors.status_warning,
            colors.status_warning_soft,
        ),
        (
            COPY_BTN_SWAP_LR,
            state.channel_check == ChannelCheckMode::SwapLR,
            colors.status_info,
            colors.status_info_soft,
        ),
    ];

    for (idx, (label, active, active_border, active_fill)) in fn_specs.iter().enumerate() {
        let rect = metrics.function_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: ControlRoomColors::draw2d(if *active {
                *active_fill
            } else {
                colors.card_bg
            }),
            stroke: ControlRoomColors::draw2d(if *active {
                *active_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if *active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 9.0, rect.origin.y + rect.size.y * 0.5),
            radius: 3.0,
            fill: ControlRoomColors::draw2d(if *active {
                *active_border
            } else {
                colors.meter_off
            }),
            stroke: ControlRoomColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 16.0,
                rect.origin.y + (rect.size.y - 14.0) * 0.5,
                (rect.size.x - 18.0).max(24.0),
                14.0,
            ),
            *label,
            10.5,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
    }

    let band_label_y = metrics.band_rects[0].origin.y - 17.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, band_label_y, (metrics.width * 0.42).max(120.0), 14.0),
        COPY_SECTION_BAND_SOLO,
        10.5,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.width * 0.44,
            band_label_y,
            (metrics.width * 0.54 - 12.0).max(120.0),
            14.0,
        ),
        COPY_CROSSOVER_LABEL,
        9.5,
        ControlRoomColors::draw2d(colors.lcd_label),
    ));

    let band_accents = [
        colors.accent_primary,
        colors.band_sub,
        colors.band_low_mid,
        colors.band_high_mid,
        colors.band_air,
    ];
    for (idx, band) in BandSoloMode::ALL.iter().enumerate() {
        let rect = metrics.band_rects[idx];
        let active = state.band_solo == *band;
        let accent = band_accents[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: ControlRoomColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: ControlRoomColors::draw2d(if active { accent } else { colors.border_subtle }),
            stroke_width: if active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                (rect.size.x - 12.0).max(16.0),
                4.0,
            ),
            radii: [2.0; 4],
            fill: ControlRoomColors::draw2d(accent),
            stroke: ControlRoomColors::draw2d(accent),
            stroke_width: 0.0,
            opacity: if active { 1.0 } else { 0.45 },
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 13.0,
                (rect.size.x - 12.0).max(24.0),
                15.0,
            ),
            band.label_zh(),
            11.0,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 30.0,
                (rect.size.x - 12.0).max(24.0),
                13.0,
            ),
            band.freq_range_zh(),
            9.0,
            ControlRoomColors::draw2d(colors.text_secondary),
        ));
    }

    let tb_card = metrics.talkback_card_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tb_card,
        radii: [8.0; 4],
        fill: ControlRoomColors::draw2d(colors.panel_bg),
        stroke: ControlRoomColors::draw2d(if state.talkback.is_effectively_active() {
            colors.status_info
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(tb_card.origin.x + 10.0, tb_card.origin.y + 5.0, 150.0, 14.0),
        COPY_SECTION_TALKBACK,
        10.5,
        ControlRoomColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tb_card.origin.x + 150.0,
            tb_card.origin.y + 5.0,
            (tb_card.size.x - 160.0).max(100.0),
            14.0,
        ),
        format_talkback_dim_readout(
            state.talkback.talkback_dim_db,
            state.talkback.targeted_cue_count(),
        ),
        9.5,
        ControlRoomColors::draw2d(colors.lcd_label),
    ));

    let tb_active = state.talkback.is_effectively_active();
    let tb_btn = metrics.talkback_btn_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tb_btn,
        radii: [7.0; 4],
        fill: ControlRoomColors::draw2d(if tb_active {
            colors.status_info_soft
        } else {
            colors.card_bg
        }),
        stroke: ControlRoomColors::draw2d(if tb_active {
            colors.status_info
        } else {
            colors.border_strong
        }),
        stroke_width: if tb_active { 1.8 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            tb_btn.origin.x + 12.0,
            tb_btn.origin.y + tb_btn.size.y * 0.5,
        ),
        radius: 4.0,
        fill: ControlRoomColors::draw2d(if tb_active {
            colors.status_info
        } else {
            colors.meter_off
        }),
        stroke: ControlRoomColors::draw2d(colors.border_subtle),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            tb_btn.origin.x + 22.0,
            tb_btn.origin.y + (tb_btn.size.y - 15.0) * 0.5,
            (tb_btn.size.x - 26.0).max(40.0),
            15.0,
        ),
        if tb_active {
            COPY_BTN_TALKBACK
        } else {
            COPY_BTN_TALKBACK_IDLE
        },
        11.0,
        ControlRoomColors::draw2d(colors.text_primary),
    ));

    for (idx, mode) in TalkbackMode::ALL.iter().enumerate() {
        let rect = metrics.talkback_mode_rects[idx];
        let selected = state.talkback.mode == *mode;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: ControlRoomColors::draw2d(if selected {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: ControlRoomColors::draw2d(if selected {
                colors.accent_primary
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.4 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                (rect.size.x - 10.0).max(24.0),
                14.0,
            ),
            mode.label_zh(),
            9.5,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
    }

    let cue_labels = [
        COPY_CUE_TARGET_1,
        COPY_CUE_TARGET_2,
        COPY_CUE_TARGET_3,
        COPY_CUE_TARGET_4,
    ];
    for (idx, label) in cue_labels.iter().enumerate() {
        let rect = metrics.cue_target_rects[idx];
        let targeted = state.talkback.is_cue_targeted(idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: ControlRoomColors::draw2d(if targeted {
                colors.status_success_soft
            } else {
                colors.card_bg
            }),
            stroke: ControlRoomColors::draw2d(if targeted {
                colors.status_success
            } else {
                colors.border_subtle
            }),
            stroke_width: if targeted { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(rect.origin.x + 8.0, rect.origin.y + rect.size.y * 0.5),
            radius: 2.5,
            fill: ControlRoomColors::draw2d(if targeted {
                colors.status_success
            } else {
                colors.meter_off
            }),
            stroke: ControlRoomColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(20.0),
                14.0,
            ),
            *label,
            9.5,
            ControlRoomColors::draw2d(colors.text_primary),
        ));
    }

    cmds
}

pub fn build_monitor_matrix_panel(
    state: &ControlRoomViewState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = ControlRoomColors::for_theme(state.theme_id);
    let panel_w = width.max(300.0);
    let panel_h = height.max(300.0);
    let canvas_h = (panel_h - 28.0).max(270.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_CR_MATRIX_PANEL, panel_desc, |panel| {
        panel.text(
            matrix_key("daw_cr_matrix_heading"),
            COPY_SECTION_MONITOR_MATRIX,
            TextStyle::sized(13.5),
        );
        let cmds = build_monitor_matrix_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_CR_MATRIX_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_CR_MATRIX_CANVAS, Role::Group, COPY_ACC_MATRIX);
    });
}
