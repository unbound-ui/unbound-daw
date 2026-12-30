use std::collections::BTreeMap;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_slicing::{AudioSlicePlan, clip_slice_plan};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::groove_pool::copy::{
    COPY_SLICING_ACC_CANVAS, COPY_SLICING_ACC_ROOT, COPY_SLICING_AUTO_SLICE, COPY_SLICING_CLEAR,
    COPY_SLICING_DIVISIONS, COPY_SLICING_NO_AUDIO_CLIP, COPY_SLICING_SENSITIVITY,
    COPY_SLICING_SUBTITLE, COPY_SLICING_TITLE, COPY_SLICING_TO_DRUM_PAD,
    COPY_SLICING_ZERO_CROSS_OFF, COPY_SLICING_ZERO_CROSS_ON, format_percent_ratio,
    slice_mode_label,
};
use crate::views::groove_pool::state::AudioSlicingViewState;
use crate::views::groove_pool::types::{
    AudioSlicingAction, KEY_AUDIO_SLICING_AUTO_BTN, KEY_AUDIO_SLICING_CANVAS,
    KEY_AUDIO_SLICING_CLEAR_BTN, KEY_AUDIO_SLICING_DIV_DEC_BTN, KEY_AUDIO_SLICING_DIV_INC_BTN,
    KEY_AUDIO_SLICING_MODE_BTN, KEY_AUDIO_SLICING_ROOT, KEY_AUDIO_SLICING_SENS_DEC_BTN,
    KEY_AUDIO_SLICING_SENS_INC_BTN, KEY_AUDIO_SLICING_TO_DRUM_PAD_BTN,
    KEY_AUDIO_SLICING_ZERO_CROSS_BTN, groove_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_slicing_waveform_commands(
    plan: Option<&AudioSlicePlan>,
    waveform: Option<&WaveformPeaks>,
    canvas_w: f32,
    canvas_h: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(240.0);
    let h = canvas_h.max(54.0);
    let bg = if dark {
        Draw2dColor::Rgba([20, 24, 34, 255])
    } else {
        Draw2dColor::Rgba([242, 246, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([54, 64, 84, 255])
    } else {
        Draw2dColor::Rgba([204, 214, 226, 255])
    };
    let wave_color = if dark {
        Draw2dColor::Rgba([148, 163, 184, 180])
    } else {
        Draw2dColor::Rgba([100, 116, 139, 185])
    };
    let marker_color = if dark {
        Draw2dColor::Rgba([251, 191, 36, 245])
    } else {
        Draw2dColor::Rgba([217, 119, 6, 245])
    };

    let mut cmds = Vec::with_capacity(96);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = h * 0.5;
    if let Some(peaks) = waveform
        && let Some(level) = peaks.levels.first()
        && !level.buckets.is_empty()
    {
        let count = level.buckets.len().min(96);
        let step_x = (w - 16.0) / (count as f32);
        for i in 0..count {
            let bucket_idx = i * level.buckets.len() / count;
            let b = level.buckets[bucket_idx];
            let amp = b
                .min_l
                .abs()
                .max(b.max_l.abs())
                .max(b.min_r.abs())
                .max(b.max_r.abs())
                .clamp(0.05, 1.0);
            let half_h = amp * (h * 0.4);
            let x = 8.0 + step_x * (i as f32 + 0.5);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, mid_y - half_h),
                end: Vec2::new(x, mid_y + half_h),
                color: wave_color,
                width: 1.4,
                opacity: 0.85,
            });
        }
    }

    if let Some(slice_plan) = plan {
        let total = slice_plan
            .markers
            .last()
            .map_or(1_u64, |m| m.end_frame)
            .max(1) as f64;
        for marker in &slice_plan.markers {
            let norm = (marker.start_frame as f64 / total).clamp(0.0, 1.0) as f32;
            let x = 8.0 + norm * (w - 16.0);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, 2.0),
                end: Vec2::new(x, h - 2.0),
                color: marker_color,
                width: 1.8,
                opacity: 0.95,
            });
        }
    }

    cmds
}

pub fn build_audio_slicing_panel(
    project: &Project,
    selected_track: Option<TrackId>,
    waveforms: &BTreeMap<AudioAssetId, WaveformPeaks>,
    state: &AudioSlicingViewState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let active_audio = selected_track
        .and_then(|tid| {
            project
                .tracks
                .get(&tid)
                .and_then(|t| t.audio_clips.values().next())
        })
        .or_else(|| {
            project
                .tracks
                .values()
                .find_map(|t| t.audio_clips.values().next())
        });
    let active_plan =
        active_audio.and_then(|clip| clip_slice_plan(project, clip.id).ok().flatten());
    let active_waveform = active_audio.and_then(|clip| waveforms.get(&clip.asset_id));
    let dark = is_dark_theme(state.theme);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width_px.max(360.0)))
        .height(Dim::px(height_px.max(140.0)))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(6.0);

    view.container(KEY_AUDIO_SLICING_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(groove_key("daw_slicing_header"), header_desc, |row| {
            row.text(
                groove_key("daw_slicing_title"),
                COPY_SLICING_TITLE,
                TextStyle::sized(14.0),
            );
            row.text(
                groove_key("daw_slicing_subtitle"),
                COPY_SLICING_SUBTITLE,
                TextStyle::sized(11.0),
            );
            let marker_count = active_plan.as_ref().map_or(0, |p| p.markers.len());
            row.badge(
                groove_key("daw_slicing_count_badge"),
                BadgeDesc::label(if let Some(clip) = active_audio {
                    format!("{} · {} 个切片标记", clip.name.as_str(), marker_count)
                } else {
                    COPY_SLICING_NO_AUDIO_CLIP.to_string()
                }),
            );
            row.badge(
                groove_key("daw_slicing_status_badge"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(groove_key("daw_slicing_toolbar"), bar_desc, |row| {
            row.button_action(
                KEY_AUDIO_SLICING_MODE_BTN,
                ButtonDesc::new(Rect::ZERO, slice_mode_label(state.mode))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::CycleMode,
            );
            row.button_action(
                KEY_AUDIO_SLICING_SENS_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_SLICING_SENSITIVITY} -"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::StepSensitivity(-0.10),
            );
            row.badge(
                groove_key("daw_slicing_sens_badge"),
                BadgeDesc::label(format_percent_ratio(state.sensitivity)),
            );
            row.button_action(
                KEY_AUDIO_SLICING_SENS_INC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_SLICING_SENSITIVITY} +"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::StepSensitivity(0.10),
            );
            row.button_action(
                KEY_AUDIO_SLICING_DIV_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_SLICING_DIVISIONS} -"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::StepEqualDivisions(-2),
            );
            row.badge(
                groove_key("daw_slicing_div_badge"),
                BadgeDesc::label(format!("{} 段", state.equal_divisions)),
            );
            row.button_action(
                KEY_AUDIO_SLICING_DIV_INC_BTN,
                ButtonDesc::new(Rect::ZERO, format!("{COPY_SLICING_DIVISIONS} +"))
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::StepEqualDivisions(2),
            );
            row.button_action(
                KEY_AUDIO_SLICING_ZERO_CROSS_BTN,
                ButtonDesc::toggle_button(
                    if state.zero_crossing_snap {
                        COPY_SLICING_ZERO_CROSS_ON
                    } else {
                        COPY_SLICING_ZERO_CROSS_OFF
                    },
                    state.zero_crossing_snap,
                )
                .compact(),
                AudioSlicingAction::ToggleZeroCrossingSnap,
            );
            row.button_action(
                KEY_AUDIO_SLICING_AUTO_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_SLICING_AUTO_SLICE)
                    .with_variant(ButtonVariant::Primary)
                    .compact(),
                AudioSlicingAction::AutoSliceSelectedClip,
            );
            row.button_action(
                KEY_AUDIO_SLICING_TO_DRUM_PAD_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_SLICING_TO_DRUM_PAD)
                    .with_variant(ButtonVariant::Primary)
                    .compact(),
                AudioSlicingAction::SliceToDrumPad,
            );
            row.button_action(
                KEY_AUDIO_SLICING_CLEAR_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_SLICING_CLEAR)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                AudioSlicingAction::ClearSelectedClipSlices,
            );
        });

        let canvas_w = (width_px - 24.0).max(240.0);
        let canvas_h = (height_px - 88.0).clamp(56.0, 140.0);
        let cmds = build_slicing_waveform_commands(
            active_plan.as_ref(),
            active_waveform,
            canvas_w,
            canvas_h,
            dark,
        );
        panel.canvas_draw_list(
            KEY_AUDIO_SLICING_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(
            KEY_AUDIO_SLICING_CANVAS,
            Role::Canvas,
            COPY_SLICING_ACC_CANVAS,
        );
    });
    view.declare_semantic(KEY_AUDIO_SLICING_ROOT, Role::Group, COPY_SLICING_ACC_ROOT);
}
