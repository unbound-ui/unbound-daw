pub mod context_menu;
pub mod copy;
pub mod handles;
pub mod marquee;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::TimelineViewState;

pub use context_menu::{
    CONTEXT_MENU_EDGE_MARGIN_PX, CONTEXT_MENU_ITEM_HEIGHT_PX, CONTEXT_MENU_PADDING_PX,
    CONTEXT_MENU_SEPARATOR_HEIGHT_PX, CONTEXT_MENU_WIDTH_PX, ContextMenuAction, ContextMenuError,
    ContextMenuItem, ContextMenuKey, ContextMenuOutcome, ContextMenuState, KEY_CONTEXT_MENU_ROOT,
    KEY_MENU_DELETE, KEY_MENU_DUPLICATE, KEY_MENU_FADE_EQUAL_POWER, KEY_MENU_FADE_EXPONENTIAL,
    KEY_MENU_FADE_LINEAR, KEY_MENU_MUTE, KEY_MENU_RENAME, KEY_MENU_RESET_GAIN, KEY_MENU_SET_COLOR,
    KEY_MENU_SPLIT, build_context_menu_items, build_context_menu_view, clamp_context_menu_rect,
    close_context_menu, estimate_context_menu_size, execute_context_menu_action,
    handle_context_menu_key, open_context_menu,
};
pub use copy::{
    UI_COPY_CATALOG, fade_curve_label, format_fade_capsule, format_gain_capsule,
    format_loop_capsule, format_selection_badge, ticks_to_ms,
};
pub use handles::{
    ClipHandleGeometry, FADE_CURVE_SEGMENTS, FADE_HANDLE_RADIUS_PX, GAIN_DOUBLE_CLICK_WINDOW_MS,
    GAIN_LINE_HIT_HALF_HEIGHT_PX, GAIN_STEP_DB, HANDLE_HIT_RADIUS_PX, HandleCommitError,
    LOOP_HANDLE_SIZE_PX, MAX_CLIP_GAIN_DB, MIN_CLIP_GAIN_DB, begin_handle_drag, cancel_handle_drag,
    clamp_fade_in_ticks, clamp_fade_out_ticks, commit_handle_drag, commit_reset_clip_gain,
    compute_clip_handle_geometry, compute_loop_extend_preview, fade_accent_color,
    gain_db_from_vertical_drag, gain_db_to_y, gain_line_color, handle_gain_line_click,
    hit_test_clip_handles, loop_notch_color, push_clip_handles_overlay_commands, quantize_gain_db,
    update_handle_drag,
};
pub use marquee::{
    BatchClipOpError, MARQUEE_DRAG_THRESHOLD_PX, begin_marquee, cancel_marquee,
    commit_batch_delete, commit_batch_move, finish_marquee, hit_test_marquee_clips,
    marquee_fill_color, marquee_stroke_color, normalized_marquee_rect,
    push_marquee_and_selection_commands, rects_intersect, selection_border_color, shift_tick,
    toggle_clip_selection, update_marquee,
};
pub use state::{
    ActiveHandleDrag, CLIP_VERTICAL_INSET_PX, ClipBoundsEntry, ClipColorRequest, ClipHandleKind,
    ClipRenameRequest, ClipSelectionKey, ClipSelectionSet, EXTRA_FIELD_LOOP_ENABLED,
    EXTRA_FIELD_LOOP_SOURCE_TICKS, MarqueeDragState, MarqueeSelectionMode, TimelineClipOpsState,
    collect_clip_bounds,
};

const fn clip_ops_key(name: &str) -> u64 {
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

pub const KEY_CLIP_OPS_ROOT: u64 = clip_ops_key("daw_timeline_clip_ops_root");
pub const KEY_CLIP_OPS_CANVAS: u64 = clip_ops_key("daw_timeline_clip_ops_canvas");
pub const KEY_CLIP_OPS_READOUT_ROW: u64 = clip_ops_key("daw_timeline_clip_ops_readout_row");

pub struct TimelineClipOpsViewProps<'a> {
    pub project: &'a Project,
    pub view_state: &'a TimelineViewState,
    pub bpm_milli: u32,
    pub canvas_size: Vec2,
}

pub fn build_timeline_clip_ops_canvas_commands(
    state: &TimelineClipOpsState,
    project: &Project,
    view_state: &TimelineViewState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let is_dark = is_dark_theme(state.theme);
    let clips = collect_clip_bounds(project, view_state);
    let mut cmds = Vec::with_capacity(clips.len() * 12 + 8);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_size.x.max(1.0), canvas_size.y.max(1.0)),
        fill: if is_dark {
            Draw2dColor::Rgba([15, 23, 42, 0])
        } else {
            Draw2dColor::Rgba([248, 250, 252, 0])
        },
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.0,
    });

    push_clip_handles_overlay_commands(&mut cmds, state, &clips, view_state, is_dark);
    push_marquee_and_selection_commands(&mut cmds, state, &clips, is_dark);
    cmds
}

pub fn build_timeline_clip_ops_overlay(
    state: &TimelineClipOpsState,
    props: &TimelineClipOpsViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let is_dark = is_dark_theme(state.theme);
    let surface = if is_dark {
        Token::SURFACE_RAISED
    } else {
        Token::SURFACE
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(surface.raw())
        .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
        .gap(4.0);

    view.container(KEY_CLIP_OPS_ROOT, root_desc, |root| {
        let readout_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_CLIP_OPS_READOUT_ROW, readout_row, |row| {
            row.text(
                ui_key!("daw_clip_ops_title"),
                copy::COPY_OVERLAY_TITLE,
                TextStyle::sized(12.0),
            );
            if state.selection_count() > 0 {
                row.badge(
                    ui_key!("daw_clip_ops_sel_badge"),
                    BadgeDesc::label(format_selection_badge(state.selection_count())),
                );
            }
            let capsule_text = state
                .live_readout_capsule(props.bpm_milli)
                .unwrap_or_else(|| copy::COPY_STATUS_READY.to_string());
            row.badge(
                ui_key!("daw_clip_ops_live_capsule"),
                BadgeDesc::label(capsule_text),
            );
        });

        let canvas_w = props.canvas_size.x.max(240.0);
        let canvas_h = props.canvas_size.y.max(120.0);
        let cmds = build_timeline_clip_ops_canvas_commands(
            state,
            props.project,
            props.view_state,
            Vec2::new(canvas_w, canvas_h),
        );
        root.canvas_draw_list(
            KEY_CLIP_OPS_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        root.declare_semantic(
            KEY_CLIP_OPS_CANVAS,
            Role::Canvas,
            copy::COPY_ACC_OVERLAY_CANVAS,
        );

        if let Some(menu) = &state.context_menu
            && menu.open
        {
            build_context_menu_view(menu, is_dark, root);
        }
    });
}
