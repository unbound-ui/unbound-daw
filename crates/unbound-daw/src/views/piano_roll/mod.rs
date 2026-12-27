pub mod canvas;
pub mod ghost;
pub mod hit_test;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::MidiClip;
use unbound_ui::math::{Rect, Vec2};

use crate::views::viewmodel::{
    DEFAULT_PIANO_SCROLL_TOP_PITCH, PianoRollViewState, QuantizeGrid, WorkspaceAction,
};

pub use canvas::{build_piano_roll_draw_commands, build_piano_roll_draw_commands_with_diff};
pub use hit_test::{hit_test_piano_key, hit_test_piano_note};

pub const NOTE_RESIZE_HANDLE_PX: f32 = 7.0;

pub const KEY_PIANO_ROLL_ROOT: u64 = 0xD2D0_0001;
pub const KEY_PIANO_ROLL_CANVAS: u64 = 0xD2D0_0002;
pub const KEY_PIANO_ROLL_QUANTIZE: u64 = 0xD2D0_0003;
pub const KEY_PIANO_ROLL_APPLY_Q_BTN: u64 = 0xD2D0_0004;
pub const KEY_PIANO_ROLL_DEL_BTN: u64 = 0xD2D0_0005;

pub const fn is_black_key(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

pub fn format_pitch_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i32::from(pitch / 12) - 1;
    let name = NAMES[usize::from(pitch % 12)];
    format!("{name}{octave}")
}

pub fn build_piano_roll_view(
    track_id: Option<TrackId>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_size: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    build_piano_roll_view_with_diff(
        track_id,
        clip,
        view_state,
        playhead_tick,
        time_sig_numerator,
        canvas_size,
        None,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_piano_roll_view_with_diff(
    track_id: Option<TrackId>,
    clip: Option<&MidiClip>,
    view_state: &PianoRollViewState,
    playhead_tick: u64,
    time_sig_numerator: u8,
    canvas_size: Vec2,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let mut effective_state = view_state.clone();
    if let Some(active_clip) = clip
        && !active_clip.notes.is_empty()
        && effective_state.scroll_top_pitch == DEFAULT_PIANO_SCROLL_TOP_PITCH
    {
        let vel_h = effective_state
            .velocity_lane_height_px
            .clamp(36.0, canvas_size.y.max(120.0) * 0.35);
        let grid_h = (canvas_size.y.max(120.0) - vel_h - 2.0).max(48.0);
        let (low, high) = effective_state.visible_pitch_range(grid_h);
        let any_visible = active_clip
            .notes
            .values()
            .any(|n| n.pitch.get() >= low && n.pitch.get() <= high);
        if !any_visible {
            effective_state.center_on_clip_notes(active_clip, canvas_size.y);
        }
    }

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_PIANO_ROLL_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(28.0))
            .gap(8.0);
        root.container(ui_key!("daw_pr_toolbar"), toolbar_desc, |bar| {
            let clip_label = clip
                .map(|c| format!("钢琴卷帘 · {}", c.name.as_str()))
                .unwrap_or_else(|| "钢琴卷帘 · 未选择片段".to_string());
            bar.text(ui_key!("daw_pr_title"), clip_label, TextStyle::sized(13.0));

            let q_seg =
                SegmentedDesc::new(Rect::ZERO, &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"])
                    .with_selected(effective_state.quantize_grid.index());
            bar.segmented_action(KEY_PIANO_ROLL_QUANTIZE, q_seg, |idx| {
                WorkspaceAction::SetPianoRollQuantize(QuantizeGrid::from_index(idx))
            });
            bar.declare_semantic(
                KEY_PIANO_ROLL_QUANTIZE,
                Role::RadioGroup,
                "钢琴卷帘量化网格",
            );

            if let (Some(tid), Some(active_clip)) = (track_id, clip) {
                if let Some(q_action) = effective_state.build_quantize_action(tid, active_clip) {
                    let q_btn = ButtonDesc::new(Rect::ZERO, "一键量化")
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name("按当前网格量化音符");
                    bar.button_action(KEY_PIANO_ROLL_APPLY_Q_BTN, q_btn, q_action);
                }

                if let Some(del_action) =
                    effective_state.build_delete_selected_action(tid, active_clip.id)
                {
                    let del_btn = ButtonDesc::new(Rect::ZERO, "删除音符")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("删除选中音符");
                    bar.button_action(KEY_PIANO_ROLL_DEL_BTN, del_btn, del_action);
                }

                let count_label = format!(
                    "音符 {} · 已选 {}",
                    active_clip.notes.len(),
                    effective_state.selected_notes.len()
                );
                bar.badge(ui_key!("daw_pr_count_badge"), BadgeDesc::label(count_label));
            }
        });

        let commands = build_piano_roll_draw_commands_with_diff(
            clip,
            &effective_state,
            playhead_tick,
            time_sig_numerator,
            canvas_size.x,
            canvas_size.y,
            diff_overlay,
        );
        root.canvas_draw_list(KEY_PIANO_ROLL_CANVAS, Some(canvas_size), commands);
        root.declare_semantic(
            KEY_PIANO_ROLL_CANVAS,
            Role::Canvas,
            "钢琴卷帘与力度轨编辑器",
        );
    });
}
