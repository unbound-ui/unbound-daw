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

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::timeline::waveform::select_waveform_peak_level;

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

pub const MAX_COMPING_CANVAS_PRIMITIVES: usize = 512;
pub const MAX_COMPING_LANE_WAVEFORM_BARS: usize = 64;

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

pub const fn take_lane_color_for_theme(color_index: u8, theme_id: DawThemeId) -> Draw2dColor {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    tokens
        .track_swatch(color_index as usize)
        .accent_bar_draw2d()
}

pub const fn take_lane_color(color_index: u8, dark: bool) -> Draw2dColor {
    let theme_id = if dark {
        DawThemeId::Dark
    } else {
        DawThemeId::Light
    };
    take_lane_color_for_theme(color_index, theme_id)
}

fn push_cmd_within_budget(cmds: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand) -> bool {
    if cmds.len() >= MAX_COMPING_CANVAS_PRIMITIVES {
        return false;
    }
    cmds.push(cmd);
    true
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
    build_comping_canvas_commands_for_theme(
        state,
        group,
        waveforms,
        canvas_w,
        canvas_h,
        state.theme_id,
    )
}

pub fn build_comping_canvas_commands_for_theme(
    state: &CompingViewState,
    group: &TakeLaneGroup,
    waveforms: &BTreeMap<AudioAssetId, WaveformPeaks>,
    canvas_w: f32,
    canvas_h: f32,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(MAX_COMPING_CANVAS_PRIMITIVES.min(256));

    push_cmd_within_budget(
        &mut cmds,
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );

    let (master_rect, lane_layouts) = CompingViewState::compute_lane_layouts(group, canvas_w);

    push_cmd_within_budget(
        &mut cmds,
        Draw2dCommand::RoundedRect {
            rect: master_rect,
            radii: [5.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );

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
        if !push_cmd_within_budget(
            &mut cmds,
            Draw2dCommand::RoundedRect {
                rect: seg_rect,
                radii: [4.0; 4],
                fill: take_lane_color_for_theme(color_index, theme_id),
                stroke: tokens.border.subtle.to_draw2d(),
                stroke_width: 1.0,
                opacity: 0.92,
            },
        ) {
            return cmds;
        }
    }

    let seam_color = tokens.text.primary.with_alpha(235).to_draw2d();
    for seam in &group.seams {
        let sx0 = CompingViewState::tick_to_x(group, master_rect, seam.start_tick);
        let sx1 = CompingViewState::tick_to_x(group, master_rect, seam.end_tick);
        let center_x = CompingViewState::tick_to_x(group, master_rect, seam.seam_tick);
        let icon_half = ((sx1 - sx0) * 0.5).max(5.0);
        let y_top = master_rect.origin.y + 6.0;
        let y_bot = master_rect.origin.y + master_rect.size.y - 6.0;
        if !push_cmd_within_budget(
            &mut cmds,
            Draw2dCommand::Line {
                start: Vec2::new(center_x - icon_half, y_top),
                end: Vec2::new(center_x + icon_half, y_bot),
                color: seam_color,
                width: 1.5,
                opacity: 0.95,
            },
        ) || !push_cmd_within_budget(
            &mut cmds,
            Draw2dCommand::Line {
                start: Vec2::new(center_x - icon_half, y_bot),
                end: Vec2::new(center_x + icon_half, y_top),
                color: seam_color,
                width: 1.5,
                opacity: 0.95,
            },
        ) {
            return cmds;
        }
    }

    let mut waveform_targets = Vec::new();
    for layout in &lane_layouts {
        let Some(lane) = group.lane(layout.take_id) else {
            continue;
        };
        let is_audition = group.audition_take_id == Some(lane.id);
        let color = take_lane_color_for_theme(lane.color_index, theme_id);

        if !push_cmd_within_budget(
            &mut cmds,
            Draw2dCommand::RoundedRect {
                rect: layout.body_rect,
                radii: [4.0; 4],
                fill: color,
                stroke: if is_audition {
                    tokens.accent.primary.to_draw2d()
                } else {
                    tokens.border.subtle.to_draw2d()
                },
                stroke_width: if is_audition { 2.0 } else { 1.0 },
                opacity: if is_audition { 0.85 } else { 0.28 },
            },
        ) {
            return cmds;
        }

        for region in group.comp_regions.iter().filter(|r| r.take_id == lane.id) {
            let x0 = CompingViewState::tick_to_x(group, layout.body_rect, region.start_tick);
            let x1 = CompingViewState::tick_to_x(group, layout.body_rect, region.end_tick);
            let active_rect = Rect::new(
                x0,
                layout.body_rect.origin.y + 1.0,
                (x1 - x0).max(2.0),
                (layout.body_rect.size.y - 2.0).max(6.0),
            );
            if !push_cmd_within_budget(
                &mut cmds,
                Draw2dCommand::RoundedRect {
                    rect: active_rect,
                    radii: [3.0; 4],
                    fill: color,
                    stroke: tokens.accent.primary.to_draw2d(),
                    stroke_width: 1.2,
                    opacity: 0.95,
                },
            ) {
                return cmds;
            }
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
            if !push_cmd_within_budget(
                &mut cmds,
                Draw2dCommand::RoundedRect {
                    rect: preview_rect,
                    radii: [3.0; 4],
                    fill: tokens.accent.selection_fill.with_alpha(128).to_draw2d(),
                    stroke: tokens.accent.selection_border.to_draw2d(),
                    stroke_width: 2.0,
                    opacity: 1.0,
                },
            ) {
                return cmds;
            }
        }

        if let TakeMediaRef::Audio { asset_id, .. } = lane.media
            && let Some(peaks) = waveforms.get(&asset_id)
        {
            waveform_targets.push((layout.body_rect, peaks));
        }
    }

    let remaining = MAX_COMPING_CANVAS_PRIMITIVES.saturating_sub(cmds.len());
    if remaining == 0 || waveform_targets.is_empty() {
        return cmds;
    }

    let per_lane_budget = (remaining / waveform_targets.len()).min(MAX_COMPING_LANE_WAVEFORM_BARS);
    if per_lane_budget == 0 {
        return cmds;
    }

    for (body_rect, peaks) in waveform_targets {
        let lane_remaining = MAX_COMPING_CANVAS_PRIMITIVES.saturating_sub(cmds.len());
        let bar_budget = per_lane_budget.min(lane_remaining);
        if bar_budget == 0 {
            break;
        }
        push_lane_waveform(&mut cmds, body_rect, peaks, tokens, bar_budget);
    }

    cmds
}

fn push_lane_waveform(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    peaks: &WaveformPeaks,
    tokens: &StudioThemeTokens,
    bar_budget: usize,
) {
    if bar_budget == 0 {
        return;
    }
    let frames_per_pixel = (peaks.source_frame_count as f64) / f64::from(rect.size.x.max(1.0));
    let Some(level) = select_waveform_peak_level(peaks, frames_per_pixel) else {
        return;
    };
    if level.buckets.is_empty() {
        return;
    }
    let cols = (rect.size.x as usize / 4)
        .clamp(8, MAX_COMPING_LANE_WAVEFORM_BARS)
        .min(bar_budget);
    if cols == 0 {
        return;
    }
    let mid_y = rect.origin.y + rect.size.y * 0.5;
    let half_h = (rect.size.y * 0.38).max(3.0);
    let wave_color = tokens.waveform.peak_stroke.with_alpha(200).to_draw2d();
    for col in 0..cols {
        let bucket_idx = (col * level.buckets.len()) / cols;
        let Some(bucket) = level.buckets.get(bucket_idx) else {
            continue;
        };
        let (min_v, max_v) = bucket.mono_min_max();
        let x = rect.origin.x + ((col as f32 + 0.5) / cols as f32) * rect.size.x;
        let y0 = mid_y - max_v.clamp(-1.0, 1.0) * half_h;
        let y1 = mid_y - min_v.clamp(-1.0, 1.0) * half_h;
        if !push_cmd_within_budget(
            cmds,
            Draw2dCommand::Line {
                start: Vec2::new(x, y0),
                end: Vec2::new(x, y1.max(y0 + 1.0)),
                color: wave_color,
                width: 1.2,
                opacity: 0.9,
            },
        ) {
            break;
        }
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use unbound_daw_core::audio_clip::{WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks};
    use unbound_daw_core::comping::{
        CompRegion, MicroCrossfadeSeam, TakeLane, TakeLaneGroup, TakeLaneGroupId, TakeLaneId,
        TakeMediaRef,
    };
    use unbound_daw_core::id::{AudioAssetId, TrackId};
    use unbound_daw_core::model::AudioFadeCurve;
    use unbound_daw_core::validated::NonEmptyString;
    use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

    use crate::views::comping::state::CompingViewState;
    use crate::views::studio_theme::ssot::DawThemeId;

    use super::{
        MAX_COMPING_CANVAS_PRIMITIVES, MAX_COMPING_LANE_WAVEFORM_BARS,
        build_comping_canvas_commands_for_theme, take_lane_color, take_lane_color_for_theme,
    };

    fn make_test_group(lane_count: usize, asset_id: AudioAssetId) -> Option<TakeLaneGroup> {
        let mut lanes = Vec::with_capacity(lane_count);
        for idx in 0..lane_count {
            let name = NonEmptyString::new(format!("录音轨 {}", idx + 1)).ok()?;
            lanes.push(TakeLane {
                id: TakeLaneId::new((idx + 1) as u64),
                take_number: (idx + 1) as u32,
                name,
                media: TakeMediaRef::Audio {
                    asset_id,
                    source_offset_frames: 0,
                },
                recorded_start_tick: 0,
                recorded_end_tick: 3840,
                complete: true,
                rating: 0,
                favorite: idx == 0,
                color_index: idx as u8,
                muted: false,
                extra_fields: BTreeMap::new(),
            });
        }
        let mut comp_regions = Vec::new();
        let mut seams = Vec::new();
        let step = 3840 / lane_count.max(1) as u64;
        for idx in 0..lane_count {
            let s = (idx as u64) * step;
            let e = if idx + 1 == lane_count {
                3840
            } else {
                s + step
            };
            let tid = TakeLaneId::new((idx + 1) as u64);
            comp_regions.push(CompRegion {
                take_id: tid,
                start_tick: s,
                end_tick: e,
                fade_in_ms: 5.0,
                fade_out_ms: 5.0,
                fade_curve: AudioFadeCurve::EqualPower,
            });
            if idx > 0 {
                seams.push(MicroCrossfadeSeam {
                    seam_tick: s,
                    from_take_id: TakeLaneId::new(idx as u64),
                    to_take_id: tid,
                    start_tick: s.saturating_sub(24),
                    end_tick: s.saturating_add(24),
                    duration_ms: 5.0,
                    curve: AudioFadeCurve::EqualPower,
                });
            }
        }
        let group_name = NonEmptyString::new("测试选轨组").ok()?;
        Some(TakeLaneGroup {
            id: TakeLaneGroupId::new(1),
            track_id: TrackId::new(1),
            name: group_name,
            start_tick: 0,
            end_tick: 3840,
            expanded: true,
            lanes,
            comp_regions,
            seams,
            micro_crossfade_ms: 5.0,
            crossfade_curve: AudioFadeCurve::EqualPower,
            audition_take_id: None,
            flattened: false,
            extra_fields: BTreeMap::new(),
        })
    }

    fn make_waveforms(asset_id: AudioAssetId) -> BTreeMap<AudioAssetId, WaveformPeaks> {
        let mut buckets = Vec::with_capacity(256);
        for i in 0..256 {
            let amp = ((i % 32) as f32) / 32.0;
            buckets.push(WaveformPeakBucket {
                min_l: -amp,
                max_l: amp,
                min_r: -amp,
                max_r: amp,
            });
        }
        let mut map = BTreeMap::new();
        map.insert(
            asset_id,
            WaveformPeaks {
                source_sample_rate_hz: 48_000,
                source_frame_count: 192_000,
                channels: 2,
                levels: vec![WaveformPeakLevel {
                    frames_per_bucket: 750,
                    buckets,
                }],
            },
        );
        map
    }

    fn canvas_bg_fill(cmds: &[Draw2dCommand]) -> Option<Draw2dColor> {
        cmds.first().and_then(|cmd| match cmd {
            Draw2dCommand::Rect { fill, .. } => Some(*fill),
            _ => None,
        })
    }

    #[test]
    fn take_lane_colors_are_distinct_across_four_themes() {
        assert_ne!(take_lane_color(0, true), take_lane_color(0, false));
        let colors = [
            take_lane_color_for_theme(0, DawThemeId::Dark),
            take_lane_color_for_theme(0, DawThemeId::Light),
            take_lane_color_for_theme(0, DawThemeId::WarmAnalog),
            take_lane_color_for_theme(0, DawThemeId::HighContrast),
        ];
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(colors[i], colors[j]);
            }
        }
    }

    #[test]
    fn canvas_background_respects_all_four_themes() {
        let asset_id = AudioAssetId::new(10);
        let Some(group) = make_test_group(2, asset_id) else {
            assert!(false);
            return;
        };
        let waveforms = make_waveforms(asset_id);
        let state = CompingViewState::default();
        let bgs: Vec<Option<Draw2dColor>> = DawThemeId::ALL
            .into_iter()
            .map(|theme| {
                let cmds = build_comping_canvas_commands_for_theme(
                    &state, &group, &waveforms, 960.0, 240.0, theme,
                );
                canvas_bg_fill(&cmds)
            })
            .collect();
        for i in 0..bgs.len() {
            assert!(bgs[i].is_some());
            for j in (i + 1)..bgs.len() {
                assert_ne!(bgs[i], bgs[j]);
            }
        }
    }

    #[test]
    fn eight_take_lanes_stay_within_512_primitive_budget() {
        let asset_id = AudioAssetId::new(11);
        let Some(group) = make_test_group(8, asset_id) else {
            assert!(false);
            return;
        };
        let waveforms = make_waveforms(asset_id);
        let state = CompingViewState::default();
        let cmds = build_comping_canvas_commands_for_theme(
            &state,
            &group,
            &waveforms,
            1280.0,
            420.0,
            DawThemeId::WarmAnalog,
        );
        assert!(cmds.len() <= MAX_COMPING_CANVAS_PRIMITIVES);
        assert!(!cmds.is_empty());
        let line_count = cmds
            .iter()
            .filter(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
            .count();
        let seam_lines = group.seams.len() * 2;
        assert!(line_count <= seam_lines + 8 * MAX_COMPING_LANE_WAVEFORM_BARS);
    }
}
