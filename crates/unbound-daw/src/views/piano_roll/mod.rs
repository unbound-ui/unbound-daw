pub mod canvas;
pub mod ghost;
pub mod hit_test;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::MidiClip;
use unbound_ui::math::{Rect, Vec2};

use crate::views::design_system::{
    DOUBLE_CLICK_RESET_WINDOW_MS, HoverTooltipDesc, NARROW_BREAKPOINT_COMPACT_PX,
    NARROW_BREAKPOINT_STACK_PX, TOOLBAR_HEIGHT_PX, TypographyRole, apply_shift_fine_delta,
    build_tooltip_overlay, text_style, truncate_with_ellipsis,
};
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::timeline::disabled_button_tokens;
use crate::views::viewmodel::{
    DEFAULT_PIANO_SCROLL_TOP_PITCH, PianoRollViewState, QuantizeGrid, WorkspaceAction,
};

pub use canvas::{
    KEY_PIANO_ROLL_LAYER_CACHE_ID, build_piano_roll_draw_commands,
    build_piano_roll_draw_commands_for_theme, build_piano_roll_draw_commands_layered,
    build_piano_roll_draw_commands_layered_for_theme, build_piano_roll_draw_commands_scaled,
    build_piano_roll_draw_commands_with_diff, build_piano_roll_draw_commands_with_tokens,
};
pub use hit_test::{hit_test_piano_key, hit_test_piano_note};

pub const NOTE_RESIZE_HANDLE_PX: f32 = 7.0;

pub const KEY_PIANO_ROLL_ROOT: u64 = 0xD2D0_0001;
pub const KEY_PIANO_ROLL_CANVAS: u64 = 0xD2D0_0002;
pub const KEY_PIANO_ROLL_QUANTIZE: u64 = 0xD2D0_0003;
pub const KEY_PIANO_ROLL_APPLY_Q_BTN: u64 = 0xD2D0_0004;
pub const KEY_PIANO_ROLL_DEL_BTN: u64 = 0xD2D0_0005;
pub const KEY_PIANO_ROLL_OVERFLOW_BTN: u64 = 0xD2D0_0006;
pub const KEY_PIANO_ROLL_HOVER_TOOLTIP: u64 = 0xD2D0_0007;

pub const DEFAULT_NOTE_VELOCITY: u8 = 100;

pub fn piano_roll_toolbar_is_compact(available_width_px: f32) -> bool {
    available_width_px < NARROW_BREAKPOINT_COMPACT_PX
}

pub fn format_piano_roll_title(clip_name: Option<&str>, available_width_px: f32) -> String {
    let max_chars = if available_width_px < NARROW_BREAKPOINT_STACK_PX {
        6
    } else if available_width_px < NARROW_BREAKPOINT_COMPACT_PX {
        10
    } else {
        14
    };
    match clip_name {
        Some(name) if !name.trim().is_empty() => {
            format!("钢琴卷帘 · {}", truncate_with_ellipsis(name, max_chars))
        }
        _ => "钢琴卷帘 · 未选择片段".to_string(),
    }
}

pub fn adjust_velocity_with_shift(anchor_velocity: u8, raw_delta: f32, shift_held: bool) -> u8 {
    let delta = apply_shift_fine_delta(raw_delta, shift_held);
    (f32::from(anchor_velocity) + delta)
        .round()
        .clamp(1.0, 127.0) as u8
}

pub const fn is_piano_roll_double_click_reset(elapsed_ms: u64) -> bool {
    elapsed_ms <= DOUBLE_CLICK_RESET_WINDOW_MS
}

pub const fn reset_velocity_on_double_click(elapsed_ms: u64, current_velocity: u8) -> u8 {
    if is_piano_roll_double_click_reset(elapsed_ms) {
        DEFAULT_NOTE_VELOCITY
    } else {
        current_velocity
    }
}

pub fn piano_roll_note_tooltip_desc(pitch: u8, velocity: u8) -> HoverTooltipDesc {
    HoverTooltipDesc::new(
        format!("音符 {}", format_pitch_name(pitch)),
        format!("力度 {velocity}"),
    )
}

pub fn build_piano_roll_note_tooltip(
    pitch: u8,
    velocity: u8,
    theme_id: StudioThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let desc = piano_roll_note_tooltip_desc(pitch, velocity);
    build_tooltip_overlay(KEY_PIANO_ROLL_HOVER_TOOLTIP, &desc, theme_id, view);
}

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

    let compact = piano_roll_toolbar_is_compact(canvas_size.x);
    let ultra_narrow = canvas_size.x < NARROW_BREAKPOINT_STACK_PX;

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(KEY_PIANO_ROLL_ROOT, root_desc, |root| {
        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(TOOLBAR_HEIGHT_PX))
            .gap(6.0);
        root.container(ui_key!("daw_pr_toolbar"), toolbar_desc, |bar| {
            let clip_label = format_piano_roll_title(clip.map(|c| c.name.as_str()), canvas_size.x);
            let title_slot_w = if ultra_narrow {
                168.0
            } else if compact {
                220.0
            } else {
                280.0
            };
            let title_slot = RawNodeDesc::container()
                .row()
                .width(Dim::px(title_slot_w))
                .height(Dim::px(TOOLBAR_HEIGHT_PX));
            bar.container(ui_key!("daw_pr_title_slot"), title_slot, |slot| {
                slot.text(
                    ui_key!("daw_pr_title"),
                    clip_label,
                    text_style(TypographyRole::SectionTitle),
                );
            });

            let q_labels: &[&str] = if compact {
                &["1/4", "1/8", "1/16", "1/32"]
            } else {
                &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"]
            };
            let q_selected = effective_state
                .quantize_grid
                .index()
                .min(q_labels.len() - 1);
            let q_seg = SegmentedDesc::new(Rect::ZERO, q_labels).with_selected(q_selected);
            bar.segmented_action(KEY_PIANO_ROLL_QUANTIZE, q_seg, |idx| {
                WorkspaceAction::SetPianoRollQuantize(QuantizeGrid::from_index(idx))
            });
            bar.declare_semantic(
                KEY_PIANO_ROLL_QUANTIZE,
                Role::RadioGroup,
                "钢琴卷帘量化网格",
            );

            let q_action = match (track_id, clip) {
                (Some(tid), Some(active_clip)) => {
                    effective_state.build_quantize_action(tid, active_clip)
                }
                _ => None,
            };
            if let Some(action) = q_action {
                let q_btn = ButtonDesc::new(Rect::ZERO, "一键量化")
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name("按当前网格量化音符");
                bar.button_action(KEY_PIANO_ROLL_APPLY_Q_BTN, q_btn, action);
            } else {
                let q_btn = ButtonDesc::new(Rect::ZERO, "一键量化")
                    .with_variant(ButtonVariant::Secondary)
                    .with_tokens(disabled_button_tokens())
                    .compact()
                    .with_accessible_name("按当前网格量化音符（需先选择片段与音符）");
                bar.button(KEY_PIANO_ROLL_APPLY_Q_BTN, q_btn);
            }

            if !ultra_narrow {
                let del_action = match (track_id, clip) {
                    (Some(tid), Some(active_clip)) => {
                        effective_state.build_delete_selected_action(tid, active_clip.id)
                    }
                    _ => None,
                };
                if let Some(action) = del_action {
                    let del_btn = ButtonDesc::new(Rect::ZERO, "删除音符")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("删除选中音符");
                    bar.button_action(KEY_PIANO_ROLL_DEL_BTN, del_btn, action);
                } else {
                    let del_btn = ButtonDesc::new(Rect::ZERO, "删除音符")
                        .with_variant(ButtonVariant::Subtle)
                        .with_tokens(disabled_button_tokens())
                        .compact()
                        .with_accessible_name("删除选中音符（需先选择音符）");
                    bar.button(KEY_PIANO_ROLL_DEL_BTN, del_btn);
                }
            }

            if compact {
                let more_btn = ButtonDesc::new(Rect::ZERO, "更多 ···")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("展开更多钢琴卷帘操作");
                bar.button(KEY_PIANO_ROLL_OVERFLOW_BTN, more_btn);
            } else {
                let note_count = clip.map_or(0, |c| c.notes.len());
                let selected_count = if clip.is_some() {
                    effective_state.selected_notes.len()
                } else {
                    0
                };
                let count_label = format!("音符 {note_count} · 已选 {selected_count}");
                bar.badge(ui_key!("daw_pr_count_badge"), BadgeDesc::label(count_label));
            }
            bar.declare_semantic(ui_key!("daw_pr_toolbar"), Role::Toolbar, "钢琴卷帘工具栏");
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
