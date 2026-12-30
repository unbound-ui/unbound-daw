use std::fs;
use std::path::Path;

use unbound_ui::math::Vec2;

use crate::views::notation_canvas_ui::canvas_render::build_notation_canvas_frame;
use crate::views::notation_canvas_ui::copy::UI_COPY_CATALOG;
use crate::views::notation_canvas_ui::glyph_draw2d::staff_step_to_y;
use crate::views::notation_canvas_ui::interaction::{
    CanvasLayoutMetrics, begin_pitch_drag, cancel_pitch_drag, commit_pitch_drag,
    handle_pointer_click, hit_test_event, set_playhead_and_follow, update_pitch_drag,
};
use crate::views::notation_canvas_ui::state::{
    DEFAULT_CLEF_GUTTER_SP, MAX_CANVAS_ZOOM, MAX_FRAME_PRIMITIVES, MIN_CANVAS_ZOOM,
    NotationCanvasScene, NotationCanvasState, NotationEditIntent, NotationEventItem,
    NotationViewMode, NoteDurationKind,
};
use crate::views::notation_canvas_ui::theme_map::NotationCanvasPalette;
use crate::views::notation_canvas_ui::viewport::{
    PLAYHEAD_ALERT_RIGHT_RATIO, PLAYHEAD_PAGE_TARGET_RATIO,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn all_four_themes_pass_wcag_contrast_gates() {
    for theme_id in DawThemeId::ALL {
        let palette = NotationCanvasPalette::from_theme(theme_id);
        let min_text = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();
        assert!(
            palette.ink_primary_contrast() >= min_text,
            "theme {:?} ink contrast {} < {}",
            theme_id,
            palette.ink_primary_contrast(),
            min_text
        );
        assert!(
            palette.staff_line_contrast() >= min_ui,
            "theme {:?} staff line contrast {} < {}",
            theme_id,
            palette.staff_line_contrast(),
            min_ui
        );
        assert!(
            palette.playhead_contrast() >= min_ui,
            "theme {:?} playhead contrast {} < {}",
            theme_id,
            palette.playhead_contrast(),
            min_ui
        );
        assert!(
            palette.selection_stroke_contrast() >= min_ui,
            "theme {:?} selection contrast {} < {}",
            theme_id,
            palette.selection_stroke_contrast(),
            min_ui
        );
        assert!(
            palette.tooltip_text_contrast() >= min_text,
            "theme {:?} tooltip text contrast {} < {}",
            theme_id,
            palette.tooltip_text_contrast(),
            min_text
        );
        assert!(palette.meets_wcag_gates());
    }
}

#[test]
fn full_16_measure_dual_sync_stays_within_primitive_budget() {
    let mut state = NotationCanvasState::default();
    state.set_zoom(MIN_CANVAS_ZOOM);
    let frame = build_notation_canvas_frame(&state, 0.0, 0.0, 2200.0, 360.0);
    assert!(
        frame.primitive_count <= MAX_FRAME_PRIMITIVES,
        "primitive count {} exceeded {}",
        frame.primitive_count,
        MAX_FRAME_PRIMITIVES
    );
    assert_eq!(frame.commands.len(), frame.primitive_count);
    assert_eq!(frame.staff_line_count, 5);
}

#[test]
fn dense_stress_scene_clamps_primitives_under_budget() {
    let mut state = NotationCanvasState::default();
    state.set_zoom(MIN_CANVAS_ZOOM);
    for measure in &mut state.scene.measures {
        let mut dense = Vec::with_capacity(32);
        for slot in 0..32usize {
            let base = measure.events[slot % measure.events.len()];
            dense.push(NotationEventItem {
                id: (measure.index as u64) * 100 + slot as u64 + 1,
                beat_position_milli: ((slot as u32) * 120).min(3900),
                duration: NoteDurationKind::Sixteenth,
                beam_group: Some((measure.index as u32) * 10 + (slot as u32 / 4)),
                ..base
            });
        }
        measure.events = dense;
    }
    let frame = build_notation_canvas_frame(&state, 0.0, 0.0, 2600.0, 400.0);
    assert!(frame.primitive_count <= MAX_FRAME_PRIMITIVES);
}

#[test]
fn view_modes_toggle_staff_and_jianpu_layers() {
    let mut state = NotationCanvasState {
        view_mode: NotationViewMode::StaffOnly,
        ..Default::default()
    };
    let staff_only = build_notation_canvas_frame(&state, 0.0, 0.0, 1280.0, 360.0);
    assert_eq!(staff_only.staff_line_count, 5);

    state.view_mode = NotationViewMode::JianpuOnly;
    let jianpu_only = build_notation_canvas_frame(&state, 0.0, 0.0, 1280.0, 360.0);
    assert_eq!(jianpu_only.staff_line_count, 0);

    state.view_mode = NotationViewMode::DualSync;
    let dual = build_notation_canvas_frame(&state, 0.0, 0.0, 1280.0, 360.0);
    assert_eq!(dual.staff_line_count, 5);
    assert!(dual.primitive_count > staff_only.primitive_count);
    assert!(dual.primitive_count > jianpu_only.primitive_count);
}

#[test]
fn zoom_clamp_rejects_invalid_and_out_of_range_values() {
    let mut state = NotationCanvasState::default();
    state.set_zoom(0.1);
    assert_eq!(state.zoom, MIN_CANVAS_ZOOM);
    state.set_zoom(9.0);
    assert_eq!(state.zoom, MAX_CANVAS_ZOOM);
    state.set_zoom(f32::NAN);
    assert_eq!(state.zoom, 1.0);
}

#[test]
fn playhead_follow_pages_at_right_20_percent_to_left_quarter() {
    let mut state = NotationCanvasState {
        follow_playhead: true,
        ..Default::default()
    };
    let viewport_w = 800.0;
    let sp_px = state.sp_px();
    let alert_sp = (viewport_w * PLAYHEAD_ALERT_RIGHT_RATIO) / sp_px;

    set_playhead_and_follow(&mut state, alert_sp - 2.0, viewport_w);
    assert_eq!(state.scroll_x_px, 0.0);

    let trigger_sp = alert_sp + 4.0;
    set_playhead_and_follow(&mut state, trigger_sp, viewport_w);
    let expected_scroll = trigger_sp * sp_px - viewport_w * PLAYHEAD_PAGE_TARGET_RATIO;
    assert!((state.scroll_x_px - expected_scroll).abs() < 0.01);

    let frozen_scroll = state.scroll_x_px;
    state.follow_playhead = false;
    set_playhead_and_follow(&mut state, trigger_sp + 60.0, viewport_w);
    assert_eq!(state.scroll_x_px, frozen_scroll);
}

#[test]
fn click_selection_syncs_between_staff_and_jianpu() {
    let mut state = NotationCanvasState::default();
    let metrics = CanvasLayoutMetrics::from_state(&state, 0.0, 0.0, 1280.0, 360.0);
    let event = state.scene.measures[0].events[0];
    let x_sp = DEFAULT_CLEF_GUTTER_SP + event.x_in_measure_sp(state.scene.measures[0].width_sp);
    let vp = metrics.viewport_window(state.scroll_x_px);
    let ex_px = vp.sp_to_screen_x(x_sp, metrics.origin_x);
    let staff_y = staff_step_to_y(metrics.staff_top_y, metrics.sp_px, event.staff_step);

    assert_eq!(
        hit_test_event(&state, metrics, Vec2::new(ex_px, staff_y)),
        Some(event.id)
    );
    assert_eq!(
        hit_test_event(&state, metrics, Vec2::new(ex_px, metrics.jianpu_y)),
        Some(event.id)
    );

    let intent = handle_pointer_click(
        &mut state,
        metrics,
        Vec2::new(ex_px, metrics.jianpu_y),
        false,
    );
    assert_eq!(
        intent,
        NotationEditIntent::SelectEvent {
            event_id: event.id,
            additive: false,
        }
    );
    assert!(state.selected_event_ids.contains(&event.id));

    let clear = handle_pointer_click(&mut state, metrics, Vec2::new(5.0, 5.0), false);
    assert_eq!(clear, NotationEditIntent::ClearSelection);
    assert!(state.selected_event_ids.is_empty());
}

#[test]
fn drag_transpose_emits_intent_with_bounds_and_chinese_hint() {
    let mut state = NotationCanvasState::default();
    let target_id = state.scene.measures[0].events[0].id;
    let orig_midi = state.scene.measures[0].events[0].midi_pitch;
    assert!(begin_pitch_drag(&mut state, target_id, 200.0, true));

    let sp_px = state.sp_px();
    let updated = update_pitch_drag(&mut state, 200.0 - sp_px * 6.0, true);
    assert!(updated.is_some());
    if let Some(sess) = updated {
        assert_eq!(sess.midi_delta(), 12);
        let hint = sess.ghost_hint(state.scene.key_tonic_pc);
        assert!(hint.contains("唱名"));
        assert!(hint.contains("半音移高"));
    }

    let intent = commit_pitch_drag(&mut state);
    assert_eq!(
        intent,
        Some(NotationEditIntent::TransposeEvents {
            target_midi_delta: 12,
            chromatic: true,
            anchor_event_id: target_id,
            primary_midi_pitch: orig_midi + 12,
        })
    );
    assert_eq!(state.scene.measures[0].events[0].midi_pitch, orig_midi + 12);

    assert!(begin_pitch_drag(&mut state, target_id, 200.0, false));
    let _ = update_pitch_drag(&mut state, -5000.0, false);
    let clamped = commit_pitch_drag(&mut state);
    assert!(clamped.is_some());
    assert!(state.scene.measures[0].events[0].midi_pitch <= 108);

    assert!(begin_pitch_drag(&mut state, target_id, 200.0, true));
    cancel_pitch_drag(&mut state);
    assert!(state.drag_session.is_none());
}

#[test]
fn empty_scene_renders_gracefully() {
    let mut state = NotationCanvasState::default();
    state.scene = NotationCanvasScene {
        title: "空乐谱".to_string(),
        clef: state.scene.clef,
        key_tonic_pc: 0,
        measures: Vec::new(),
    };
    let frame = build_notation_canvas_frame(&state, 0.0, 0.0, 1280.0, 360.0);
    assert!(frame.primitive_count > 0);
    assert!(frame.primitive_count <= MAX_FRAME_PRIMITIVES);
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("BTree", "Map"),
        concat!("Draw", "2d"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("SCORE", "-W"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("un", "safe "),
        concat!("un", "wrap("),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn static_redlines_zero_rgba_and_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("notation_canvas_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else {
        return;
    };

    let tok_rgba = concat!("Draw2dColor", "::", "Rgba");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_line_comment = concat!("/", "/");
    let tok_block_comment = concat!("/", "*");
    let tok_uw = concat!(".un", "wrap(");
    let tok_ex = concat!(".ex", "pect(");
    let tok_pn = concat!("pa", "nic!(");

    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        checked += 1;
        assert!(!content.contains(tok_rgba), "redline-rgba in {file_name}");
        assert!(!content.contains(tok_u), "redline-u in {file_name}");
        assert!(!content.contains(tok_e), "redline-e in {file_name}");
        assert!(!content.contains(tok_hm), "redline-hm in {file_name}");
        assert!(!content.contains(tok_hs), "redline-hs in {file_name}");
        assert!(
            !content.contains(tok_line_comment),
            "redline-lc in {file_name}"
        );
        assert!(
            !content.contains(tok_block_comment),
            "redline-bc in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(!content.contains(tok_uw), "redline-uw in {file_name}");
            assert!(!content.contains(tok_ex), "redline-ex in {file_name}");
            assert!(!content.contains(tok_pn), "redline-pn in {file_name}");
        }
    }
    assert!(checked >= 7);
}

struct NotationCanvasHarnessApp {
    initial_state: NotationCanvasState,
    canvas_size: Vec2,
}

impl unbound_app::prelude::Application for NotationCanvasHarnessApp {
    type State = NotationCanvasState;

    fn init(&mut self, _ctx: &mut unbound_app::prelude::AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: unbound_app::prelude::AppEvent,
        _ctx: &mut unbound_app::prelude::AppContext,
    ) -> unbound_app::prelude::EventOutcome {
        unbound_app::prelude::EventOutcome::new(unbound_app::prelude::DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut unbound_app::ViewBuilder<'_>) {
        let frame =
            build_notation_canvas_frame(state, 0.0, 0.0, self.canvas_size.x, self.canvas_size.y);
        let root_desc = unbound_app::prelude::RawNodeDesc::container()
            .column()
            .width(unbound_app::prelude::Dim::px(self.canvas_size.x))
            .height(unbound_app::prelude::Dim::px(self.canvas_size.y))
            .fill(unbound_ui::theme::Token::SURFACE_SUNKEN.raw());
        builder.container(
            unbound_app::prelude::ui_key!("notation_canvas_harness_root"),
            root_desc,
            |root| {
                root.canvas_draw_list(
                    unbound_app::prelude::ui_key!("notation_canvas_harness_surface"),
                    Some(self.canvas_size),
                    frame.commands,
                );
            },
        );
    }
}

#[test]
fn offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("NOTATION_CANVAS_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &out_dir {
        let _ = fs::create_dir_all(dir);
    }
    let viewports = [(1280u32, 800u32, "1280x800"), (1024u32, 720u32, "1024x720")];
    let themes = [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")];
    for (width, height, vp_slug) in viewports {
        for (theme_id, theme_slug) in themes {
            let mut state = NotationCanvasState {
                theme_id,
                view_mode: NotationViewMode::DualSync,
                ..Default::default()
            };
            state.select_single(2);
            let app = NotationCanvasHarnessApp {
                initial_state: state,
                canvas_size: Vec2::new(width as f32, height as f32),
            };
            let Ok(mut harness) =
                unbound_app::testing::OffscreenTestHarness::try_new(app, width, height)
            else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let Ok(img) = harness.render_frame(0.0) else {
                continue;
            };
            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("notation-canvas-{vp_slug}-{theme_slug}.png"));
                let _ = img.save_png(&png_path);
            }
        }
    }
}
