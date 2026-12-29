use std::collections::BTreeMap;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::comping::{TakeLaneGroup, TakeLaneId, TakeMediaRef};
use unbound_daw_core::id::AudioAssetId;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::timeline::waveform::select_waveform_peak_level;
use crate::views::tracks::is_dark_theme;

use super::copy::{
    COPY_ACC_CANVAS, COPY_ACC_CLEANUP, COPY_ACC_CROSSFADE, COPY_ACC_EXPAND, COPY_ACC_FLATTEN,
    COPY_ACC_REDO, COPY_ACC_ROOT, COPY_ACC_UNDO, COPY_BTN_AUDITION_ACTIVE, COPY_BTN_AUDITION_IDLE,
    COPY_BTN_CLEANUP_UNUSED, COPY_BTN_COLLAPSE, COPY_BTN_EXPAND, COPY_BTN_FAVORITE_OFF,
    COPY_BTN_FAVORITE_ON, COPY_BTN_FLATTEN, COPY_BTN_REDO, COPY_BTN_UNDO, COPY_EMPTY_GROUP_HINT,
    COPY_MASTER_LANE_LABEL, COPY_PANEL_TITLE, COPY_SWIPE_GUIDE_HINT,
    format_audition_accessible_name, format_comp_summary_badge, format_crossfade_badge,
    format_favorite_accessible_name, format_flattened_badge, format_take_lane_title,
};
use super::state::{
    CompingViewAction, CompingViewState, LANE_GAP_PX, MASTER_LANE_HEIGHT_PX, TAKE_LANE_HEIGHT_PX,
};

const fn comping_key(name: &str) -> u64 {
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

pub const KEY_COMPING_ROOT: u64 = comping_key("daw_comping_root");
pub const KEY_COMPING_TOOLBAR: u64 = comping_key("daw_comping_toolbar");
pub const KEY_COMPING_CANVAS: u64 = comping_key("daw_comping_canvas");
pub const KEY_COMPING_EXPAND_BTN: u64 = comping_key("daw_comping_expand_btn");
pub const KEY_COMPING_FLATTEN_BTN: u64 = comping_key("daw_comping_flatten_btn");
pub const KEY_COMPING_CLEANUP_BTN: u64 = comping_key("daw_comping_cleanup_btn");
pub const KEY_COMPING_CROSSFADE_BTN: u64 = comping_key("daw_comping_crossfade_btn");
pub const KEY_COMPING_UNDO_BTN: u64 = comping_key("daw_comping_undo_btn");
pub const KEY_COMPING_REDO_BTN: u64 = comping_key("daw_comping_redo_btn");

const TAKE_AUDITION_KEY_MASK: u64 = 0x434D_5041_0000_0000;
const TAKE_FAVORITE_KEY_MASK: u64 = 0x434D_5046_0000_0000;

pub const fn take_audition_btn_key(take_id: TakeLaneId) -> u64 {
    TAKE_AUDITION_KEY_MASK | (take_id.get() & 0x0000_0000_FFFF_FFFF)
}

pub const fn take_favorite_btn_key(take_id: TakeLaneId) -> u64 {
    TAKE_FAVORITE_KEY_MASK | (take_id.get() & 0x0000_0000_FFFF_FFFF)
}

pub const fn take_lane_color(color_index: u8, dark: bool) -> Draw2dColor {
    let idx = (color_index % 6) as usize;
    if dark {
        const DARK_PALETTE: [[u8; 4]; 6] = [
            [56, 189, 248, 255],
            [52, 211, 153, 255],
            [251, 191, 36, 255],
            [167, 139, 250, 255],
            [248, 113, 113, 255],
            [45, 212, 191, 255],
        ];
        Draw2dColor::Rgba(DARK_PALETTE[idx])
    } else {
        const LIGHT_PALETTE: [[u8; 4]; 6] = [
            [2, 132, 199, 255],
            [5, 150, 105, 255],
            [217, 119, 6, 255],
            [124, 58, 237, 255],
            [220, 38, 38, 255],
            [13, 148, 136, 255],
        ];
        Draw2dColor::Rgba(LIGHT_PALETTE[idx])
    }
}

pub struct CompingViewProps<'a> {
    pub group: Option<&'a TakeLaneGroup>,
    pub waveforms: &'a BTreeMap<AudioAssetId, WaveformPeaks>,
    pub bpm_milli: u32,
    pub canvas_size: Vec2,
}

pub fn build_comping_canvas_commands(
    state: &CompingViewState,
    group: &TakeLaneGroup,
    waveforms: &BTreeMap<AudioAssetId, WaveformPeaks>,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let mut cmds = Vec::with_capacity(128);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: if dark {
            Draw2dColor::Rgba([15, 23, 42, 255])
        } else {
            Draw2dColor::Rgba([241, 245, 249, 255])
        },
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let (master_rect, lane_layouts) = CompingViewState::compute_lane_layouts(group, canvas_w);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: master_rect,
        radii: [5.0; 4],
        fill: if dark {
            Draw2dColor::Rgba([30, 41, 59, 240])
        } else {
            Draw2dColor::Rgba([226, 232, 240, 245])
        },
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for region in &group.comp_regions {
        let color_index = group
            .lane(region.take_id)
            .map_or(0, |lane| lane.color_index);
        let x0 = CompingViewState::tick_to_x(group, master_rect, region.start_tick);
        let x1 = CompingViewState::tick_to_x(group, master_rect, region.end_tick);
        let seg_rect = Rect::new(
            x0,
            master_rect.origin.y + 3.0,
            (x1 - x0).max(2.0),
            (master_rect.size.y - 6.0).max(8.0),
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: seg_rect,
            radii: [4.0; 4],
            fill: take_lane_color(color_index, dark),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 0.92,
        });
    }

    for seam in &group.seams {
        let sx0 = CompingViewState::tick_to_x(group, master_rect, seam.start_tick);
        let sx1 = CompingViewState::tick_to_x(group, master_rect, seam.end_tick);
        let center_x = CompingViewState::tick_to_x(group, master_rect, seam.seam_tick);
        let icon_half = ((sx1 - sx0) * 0.5).max(5.0);
        let y_top = master_rect.origin.y + 6.0;
        let y_bot = master_rect.origin.y + master_rect.size.y - 6.0;
        let seam_color = if dark {
            Draw2dColor::Rgba([255, 255, 255, 235])
        } else {
            Draw2dColor::Rgba([15, 23, 42, 235])
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x - icon_half, y_top),
            end: Vec2::new(center_x + icon_half, y_bot),
            color: seam_color,
            width: 1.5,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x - icon_half, y_bot),
            end: Vec2::new(center_x + icon_half, y_top),
            color: seam_color,
            width: 1.5,
            opacity: 0.95,
        });
    }

    for layout in &lane_layouts {
        let Some(lane) = group.lane(layout.take_id) else {
            continue;
        };
        let is_audition = group.audition_take_id == Some(lane.id);
        let color = take_lane_color(lane.color_index, dark);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.body_rect,
            radii: [4.0; 4],
            fill: color,
            stroke: if is_audition {
                Draw2dColor::Token(Token::ACCENT)
            } else {
                Draw2dColor::Token(Token::OUTLINE)
            },
            stroke_width: if is_audition { 2.0 } else { 1.0 },
            opacity: if is_audition { 0.85 } else { 0.28 },
        });

        for region in group.comp_regions.iter().filter(|r| r.take_id == lane.id) {
            let x0 = CompingViewState::tick_to_x(group, layout.body_rect, region.start_tick);
            let x1 = CompingViewState::tick_to_x(group, layout.body_rect, region.end_tick);
            let active_rect = Rect::new(
                x0,
                layout.body_rect.origin.y + 1.0,
                (x1 - x0).max(2.0),
                (layout.body_rect.size.y - 2.0).max(6.0),
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: active_rect,
                radii: [3.0; 4],
                fill: color,
                stroke: Draw2dColor::Token(Token::ACCENT),
                stroke_width: 1.2,
                opacity: 0.95,
            });
        }

        if let TakeMediaRef::Audio { asset_id, .. } = lane.media
            && let Some(peaks) = waveforms.get(&asset_id)
        {
            push_lane_waveform(&mut cmds, layout.body_rect, peaks, dark);
        }

        if let Some(drag) = state.active_swipe
            && drag.take_id == lane.id
        {
            let (s_tick, e_tick) = drag.normalized_range();
            let x0 = CompingViewState::tick_to_x(group, layout.body_rect, s_tick);
            let x1 = CompingViewState::tick_to_x(group, layout.body_rect, e_tick);
            let preview_rect = Rect::new(
                x0,
                layout.body_rect.origin.y,
                (x1 - x0).max(3.0),
                layout.body_rect.size.y,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: preview_rect,
                radii: [3.0; 4],
                fill: Draw2dColor::Rgba([255, 255, 255, 96]),
                stroke: Draw2dColor::Token(Token::ACCENT),
                stroke_width: 2.0,
                opacity: 1.0,
            });
        }
    }

    cmds
}

fn push_lane_waveform(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    peaks: &WaveformPeaks,
    dark: bool,
) {
    let frames_per_pixel = (peaks.source_frame_count as f64) / f64::from(rect.size.x.max(1.0));
    let Some(level) = select_waveform_peak_level(peaks, frames_per_pixel) else {
        return;
    };
    if level.buckets.is_empty() {
        return;
    }
    let cols = (rect.size.x as usize / 4).clamp(8, 96);
    let mid_y = rect.origin.y + rect.size.y * 0.5;
    let half_h = (rect.size.y * 0.38).max(3.0);
    let wave_color = if dark {
        Draw2dColor::Rgba([248, 250, 252, 200])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 185])
    };
    for col in 0..cols {
        let bucket_idx = (col * level.buckets.len()) / cols;
        let Some(bucket) = level.buckets.get(bucket_idx) else {
            continue;
        };
        let (min_v, max_v) = bucket.mono_min_max();
        let x = rect.origin.x + ((col as f32 + 0.5) / cols as f32) * rect.size.x;
        let y0 = mid_y - max_v.clamp(-1.0, 1.0) * half_h;
        let y1 = mid_y - min_v.clamp(-1.0, 1.0) * half_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y0),
            end: Vec2::new(x, y1.max(y0 + 1.0)),
            color: wave_color,
            width: 1.2,
            opacity: 0.9,
        });
    }
}

pub fn build_comping_panel(
    state: &CompingViewState,
    props: &CompingViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let compact = state.is_compact_viewport();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(if compact { 4.0 } else { 6.0 });

    view.container(KEY_COMPING_ROOT, root_desc, |root| {
        root.declare_semantic(KEY_COMPING_ROOT, Role::Group, COPY_ACC_ROOT);

        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if compact { 4.0 } else { 6.0 });
        root.container(KEY_COMPING_TOOLBAR, toolbar_desc, |bar| {
            bar.text(
                ui_key!("daw_comping_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );

            if let Some(group) = props.group {
                bar.badge(
                    ui_key!("daw_comping_summary_badge"),
                    BadgeDesc::label(format_comp_summary_badge(
                        group.lanes.len(),
                        group.comp_regions.len(),
                        group.seams.len(),
                    )),
                );
                bar.badge(
                    ui_key!("daw_comping_flatten_state_badge"),
                    BadgeDesc::label(format_flattened_badge(group.flattened)),
                );

                bar.button_action(
                    KEY_COMPING_EXPAND_BTN,
                    ButtonDesc::new(
                        Rect::ZERO,
                        if group.expanded {
                            COPY_BTN_COLLAPSE
                        } else {
                            COPY_BTN_EXPAND
                        },
                    )
                    .with_variant(ButtonVariant::Secondary)
                    .compact(),
                    CompingViewAction::ToggleExpanded,
                );
                bar.declare_semantic(KEY_COMPING_EXPAND_BTN, Role::Button, COPY_ACC_EXPAND);

                bar.button_action(
                    KEY_COMPING_CROSSFADE_BTN,
                    ButtonDesc::new(Rect::ZERO, format_crossfade_badge(group.micro_crossfade_ms))
                        .with_variant(ButtonVariant::Subtle)
                        .compact(),
                    CompingViewAction::CycleMicroCrossfadeMs {
                        bpm_milli: props.bpm_milli,
                    },
                );
                bar.declare_semantic(KEY_COMPING_CROSSFADE_BTN, Role::Button, COPY_ACC_CROSSFADE);

                bar.button_action(
                    KEY_COMPING_FLATTEN_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_FLATTEN)
                        .with_variant(ButtonVariant::Primary)
                        .compact(),
                    CompingViewAction::FlattenComp {
                        cleanup_unused_takes: false,
                        bpm_milli: props.bpm_milli,
                    },
                );
                bar.declare_semantic(KEY_COMPING_FLATTEN_BTN, Role::Button, COPY_ACC_FLATTEN);

                bar.button_action(
                    KEY_COMPING_CLEANUP_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEANUP_UNUSED)
                        .with_variant(ButtonVariant::Secondary)
                        .compact(),
                    CompingViewAction::CleanupUnusedTakes,
                );
                bar.declare_semantic(KEY_COMPING_CLEANUP_BTN, Role::Button, COPY_ACC_CLEANUP);
            }

            bar.button_action(
                KEY_COMPING_UNDO_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                    .with_variant(if state.history.can_undo() {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                CompingViewAction::Undo,
            );
            bar.declare_semantic(KEY_COMPING_UNDO_BTN, Role::Button, COPY_ACC_UNDO);

            bar.button_action(
                KEY_COMPING_REDO_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                    .with_variant(if state.history.can_redo() {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                CompingViewAction::Redo,
            );
            bar.declare_semantic(KEY_COMPING_REDO_BTN, Role::Button, COPY_ACC_REDO);
        });

        let Some(group) = props.group else {
            root.text(
                ui_key!("daw_comping_empty_hint"),
                COPY_EMPTY_GROUP_HINT,
                TextStyle::sized(12.0),
            );
            return;
        };

        let status_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_comping_status_row"), status_row, |row| {
            row.badge(
                ui_key!("daw_comping_master_label"),
                BadgeDesc::label(COPY_MASTER_LANE_LABEL),
            );
            row.text(
                ui_key!("daw_comping_status_text"),
                state.status_message.clone(),
                TextStyle::sized(12.0),
            );
            if !compact {
                row.text(
                    ui_key!("daw_comping_guide_hint"),
                    COPY_SWIPE_GUIDE_HINT,
                    TextStyle::sized(11.0),
                );
            }
        });

        let lane_rows = if group.expanded { group.lanes.len() } else { 0 };
        let needed_h =
            MASTER_LANE_HEIGHT_PX + 12.0 + (lane_rows as f32) * (TAKE_LANE_HEIGHT_PX + LANE_GAP_PX);
        let canvas_w = props.canvas_size.x.max(320.0);
        let canvas_h = props.canvas_size.y.max(needed_h);
        let commands =
            build_comping_canvas_commands(state, group, props.waveforms, canvas_w, canvas_h);

        root.canvas_draw_list(
            KEY_COMPING_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            commands,
        );
        root.declare_semantic(KEY_COMPING_CANVAS, Role::Canvas, COPY_ACC_CANVAS);

        if group.expanded {
            let list_desc = RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(4.0);
            root.container(ui_key!("daw_comping_lane_controls"), list_desc, |list| {
                for lane in &group.lanes {
                    let is_audition = group.audition_take_id == Some(lane.id);
                    let row_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .fill(if is_audition {
                            Token::ACCENT_SOFT.raw()
                        } else {
                            Token::SURFACE_RAISED.raw()
                        })
                        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                        .gap(6.0);
                    list.container(
                        ui_key!("daw_comping_lane_row") ^ lane.id.get(),
                        row_desc,
                        |row| {
                            row.text(
                                ui_key!("daw_comping_lane_name") ^ lane.id.get(),
                                format_take_lane_title(lane.take_number),
                                TextStyle::sized(12.0),
                            );

                            let aud_key = take_audition_btn_key(lane.id);
                            row.button_action(
                                aud_key,
                                ButtonDesc::new(
                                    Rect::ZERO,
                                    if is_audition {
                                        COPY_BTN_AUDITION_ACTIVE
                                    } else {
                                        COPY_BTN_AUDITION_IDLE
                                    },
                                )
                                .with_variant(if is_audition {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                })
                                .compact(),
                                CompingViewAction::ToggleAuditionTake(lane.id),
                            );
                            row.declare_semantic(
                                aud_key,
                                Role::Button,
                                format_audition_accessible_name(lane.take_number),
                            );

                            let fav_key = take_favorite_btn_key(lane.id);
                            row.button_action(
                                fav_key,
                                ButtonDesc::new(
                                    Rect::ZERO,
                                    if lane.favorite {
                                        COPY_BTN_FAVORITE_ON
                                    } else {
                                        COPY_BTN_FAVORITE_OFF
                                    },
                                )
                                .with_variant(if lane.favorite {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Subtle
                                })
                                .compact(),
                                CompingViewAction::ToggleTakeFavorite(lane.id),
                            );
                            row.declare_semantic(
                                fav_key,
                                Role::Button,
                                format_favorite_accessible_name(lane.take_number),
                            );
                        },
                    );
                }
            });
        }
    });
}
