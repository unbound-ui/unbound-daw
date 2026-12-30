use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::epno_pickup_action_canvas_ui::copy::{
    UI_COPY_CATALOG, format_bark_percent_zh, format_harmonic_order_zh, format_offset_zh,
    format_peak_db_zh, format_tremolo_rate_depth_zh, format_velocity_curve_zh,
    format_vertical_distance_zh, format_voices_zh, model_name_zh, model_structure_caption_zh,
    theme_name_zh,
};
use crate::views::epno_pickup_action_canvas_ui::harmonic_velocity_canvas::{
    EPNO_HARMONIC_PANEL_BUDGET, EPNO_VELOCITY_PANEL_BUDGET,
};
use crate::views::epno_pickup_action_canvas_ui::pickup_geometry_canvas::EPNO_PICKUP_PANEL_BUDGET;
use crate::views::epno_pickup_action_canvas_ui::state::{
    EPNO_HARMONIC_COUNT, EPNO_MAX_HORIZONTAL_OFFSET, EPNO_MAX_VERTICAL_DISTANCE,
    EPNO_MIN_HORIZONTAL_OFFSET, EPNO_MIN_VERTICAL_DISTANCE, EPNO_PICKUP_CURVE_POINTS,
    EPNO_VELOCITY_CURVE_POINTS, EPNO_W4_PRIMITIVE_BUDGET, EpnoCanvasIntent, EpnoCanvasModelKind,
    EpnoPickupCanvasState, KEY_EPNO_CANVAS_DRAW, KEY_EPNO_CANVAS_ROOT, apply_epno_canvas_intent,
};
use crate::views::epno_pickup_action_canvas_ui::theme_bridge::EpnoCanvasColors;
use crate::views::epno_pickup_action_canvas_ui::{
    EpnoCanvasHarnessApp, EpnoCanvasLayout, build_epno_canvas_commands,
    build_epno_canvas_commands_with_stats, hit_test_epno_canvas,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/epno_pickup_action_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read epno_pickup_action_canvas_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, width: f32, height: f32) {
    let eps = 2.0_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(
                rect.origin.x >= -eps && rect.origin.y >= -eps,
                "rect origin out of bounds: {rect:?}"
            );
            assert!(
                rect.origin.x + rect.size.x <= width + eps
                    && rect.origin.y + rect.size.y <= height + eps,
                "rect extent out of bounds: {rect:?} in {width}x{height}"
            );
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(
                start.x >= -eps && start.x <= width + eps,
                "line start x out of bounds: {start:?}"
            );
            assert!(
                start.y >= -eps && start.y <= height + eps,
                "line start y out of bounds: {start:?}"
            );
            assert!(
                end.x >= -eps && end.x <= width + eps,
                "line end x out of bounds: {end:?}"
            );
            assert!(
                end.y >= -eps && end.y <= height + eps,
                "line end y out of bounds: {end:?}"
            );
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(
                center.x - *radius >= -eps,
                "circle left out: {center:?} r={radius}"
            );
            assert!(
                center.y - *radius >= -eps,
                "circle top out: {center:?} r={radius}"
            );
            assert!(
                center.x + *radius <= width + eps,
                "circle right out: {center:?} r={radius}"
            );
            assert!(
                center.y + *radius <= height + eps,
                "circle bottom out: {center:?} r={radius}"
            );
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(
                bounds.origin.x >= -eps && bounds.origin.y >= -eps,
                "text origin out: {bounds:?}"
            );
            assert!(
                bounds.origin.x + bounds.size.x <= width + 12.0
                    && bounds.origin.y + bounds.size.y <= height + 4.0,
                "text extent out: {bounds:?} in {width}x{height}"
            );
        }
        _ => {}
    }
}

#[test]
fn default_canvas_state_stays_within_1300_primitive_budget() {
    let viewports = [Vec2::new(1280.0, 720.0), Vec2::new(1024.0, 640.0)];
    for theme_id in DawThemeId::ALL {
        let state = EpnoPickupCanvasState {
            theme_id,
            ..EpnoPickupCanvasState::default()
        };
        for size in viewports {
            let (cmds, stats) = build_epno_canvas_commands_with_stats(&state, size);
            println!(
                "epno_canvas_stats theme={theme_id:?} {}x{} total={} chrome={} pickup={} harmonic={} velocity={}",
                size.x as u32,
                size.y as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.pickup_stats.total_primitives,
                stats.harmonic_stats.total_primitives,
                stats.velocity_stats.total_primitives,
            );
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert_eq!(
                stats.harmonic_stats.transfer_segments,
                EPNO_PICKUP_CURVE_POINTS - 1
            );
            assert_eq!(stats.harmonic_stats.harmonic_bars, EPNO_HARMONIC_COUNT);
            assert_eq!(
                stats.velocity_stats.velocity_segments,
                EPNO_VELOCITY_CURVE_POINTS - 1
            );
            assert!(stats.pickup_stats.total_primitives <= EPNO_PICKUP_PANEL_BUDGET);
            assert!(stats.harmonic_stats.total_primitives <= EPNO_HARMONIC_PANEL_BUDGET);
            assert!(stats.velocity_stats.total_primitives <= EPNO_VELOCITY_PANEL_BUDGET);
            assert!(
                stats.total_primitives <= EPNO_W4_PRIMITIVE_BUDGET,
                "theme {theme_id:?} primitives {} > {EPNO_W4_PRIMITIVE_BUDGET}",
                stats.total_primitives
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, size.x, size.y);
            }
        }
    }
}

#[test]
fn all_four_models_render_distinct_geometry_and_curves() {
    let size = Vec2::new(1280.0, 720.0);
    let mut curves = Vec::new();
    let mut vel_curves = Vec::new();
    let mut cmd_counts = Vec::new();

    for model in EpnoCanvasModelKind::ALL {
        let state = EpnoPickupCanvasState::for_model(model);
        let curve = state.evaluate_pickup_curve_64();
        let vel = state.evaluate_velocity_curve_32();
        let (cmds, stats) = build_epno_canvas_commands_with_stats(&state, size);
        assert!(stats.total_primitives <= EPNO_W4_PRIMITIVE_BUDGET);
        assert!(
            curve
                .iter()
                .all(|v| v.is_finite() && (-1.0..=1.0).contains(v))
        );
        assert!(vel.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        curves.push((model, curve));
        vel_curves.push((model, vel));
        cmd_counts.push((model, cmds.len(), stats.pickup_stats.mechanism_primitives));
    }

    for i in 0..curves.len() {
        for j in (i + 1)..curves.len() {
            let max_diff = curves[i]
                .1
                .iter()
                .zip(curves[j].1.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                max_diff > 0.02,
                "pickup curves too similar between {:?} and {:?}: {max_diff}",
                curves[i].0,
                curves[j].0
            );

            let vel_diff = vel_curves[i]
                .1
                .iter()
                .zip(vel_curves[j].1.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                vel_diff > 0.02,
                "velocity curves too similar between {:?} and {:?}: {vel_diff}",
                vel_curves[i].0,
                vel_curves[j].0
            );
        }
    }

    assert_ne!(cmd_counts[0].2, cmd_counts[2].2);
    assert_ne!(cmd_counts[2].2, cmd_counts[3].2);
}

#[test]
fn drag_pickup_crosshair_clamps_offset_and_distance() {
    let mut state = EpnoPickupCanvasState::default();

    apply_epno_canvas_intent(
        &mut state,
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset: 9.5,
            vertical_distance: -3.0,
        },
    );
    assert_eq!(state.horizontal_offset, EPNO_MAX_HORIZONTAL_OFFSET);
    assert_eq!(state.vertical_distance, EPNO_MIN_VERTICAL_DISTANCE);

    apply_epno_canvas_intent(
        &mut state,
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset: -4.2,
            vertical_distance: 8.8,
        },
    );
    assert_eq!(state.horizontal_offset, EPNO_MIN_HORIZONTAL_OFFSET);
    assert_eq!(state.vertical_distance, EPNO_MAX_VERTICAL_DISTANCE);

    apply_epno_canvas_intent(
        &mut state,
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset: f32::NAN,
            vertical_distance: f32::INFINITY,
        },
    );
    assert!(state.horizontal_offset.is_finite());
    assert!(state.vertical_distance.is_finite());
    assert!(
        (EPNO_MIN_HORIZONTAL_OFFSET..=EPNO_MAX_HORIZONTAL_OFFSET)
            .contains(&state.horizontal_offset)
    );
    assert!(
        (EPNO_MIN_VERTICAL_DISTANCE..=EPNO_MAX_VERTICAL_DISTANCE)
            .contains(&state.vertical_distance)
    );

    let size = Vec2::new(1280.0, 720.0);
    let layout = EpnoCanvasLayout::compute(size.x, size.y);
    let zone = layout.pickup_layout.drag_zone_rect;
    let intent = hit_test_epno_canvas(
        &state,
        size,
        zone.origin.x + zone.size.x * 0.5,
        zone.origin.y + zone.size.y * 0.5,
    )
    .expect("crosshair drag zone hit");
    match intent {
        EpnoCanvasIntent::DragPickupCrosshair {
            horizontal_offset,
            vertical_distance,
        } => {
            assert!(
                (EPNO_MIN_HORIZONTAL_OFFSET..=EPNO_MAX_HORIZONTAL_OFFSET)
                    .contains(&horizontal_offset)
            );
            assert!(
                (EPNO_MIN_VERTICAL_DISTANCE..=EPNO_MAX_VERTICAL_DISTANCE)
                    .contains(&vertical_distance)
            );
        }
        other => panic!("unexpected intent: {other:?}"),
    }
}

#[test]
fn four_themes_derive_colors_without_hardcoded_rgba() {
    let dark = EpnoCanvasColors::for_theme(DawThemeId::Dark);
    let light = EpnoCanvasColors::for_theme(DawThemeId::Light);
    let warm = EpnoCanvasColors::for_theme(DawThemeId::WarmAnalog);
    let hc = EpnoCanvasColors::for_theme(DawThemeId::HighContrast);
    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, hc.canvas_bg);

    for theme_id in DawThemeId::ALL {
        let colors = EpnoCanvasColors::for_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_body,
            "primary on canvas failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body,
            "primary on panel failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= min_body,
            "primary on card failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.plot_bg) >= min_body,
            "primary on plot failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_secondary, colors.panel_bg) >= min_ui,
            "secondary on panel failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_secondary, colors.card_bg) >= min_ui,
            "secondary on card failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_secondary, colors.plot_bg) >= min_ui,
            "secondary on plot failed for {theme_id:?}"
        );
        let on_accent = colors.best_readable_text_on(colors.accent_primary);
        assert!(
            contrast_ratio(on_accent, colors.accent_primary) >= min_body,
            "text on accent failed for {theme_id:?}"
        );
    }
}

#[test]
fn all_user_facing_copy_is_simplified_chinese_without_jargon() {
    let forbidden_terms = [
        "EPNO", "RFC", "M12", "W4", "ADAA", "Bark", "Draw2d", "Rgba", "NaN", "TODO", "FIXME",
        "MIDI", "RMS", "FFT",
    ];

    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    for model in EpnoCanvasModelKind::ALL {
        texts.push(model_name_zh(model).to_owned());
        texts.push(model_structure_caption_zh(model).to_owned());
    }
    for order in 1..=EPNO_HARMONIC_COUNT {
        texts.push(format_harmonic_order_zh(order));
    }
    texts.push(format_offset_zh(0.32));
    texts.push(format_offset_zh(-0.45));
    texts.push(format_vertical_distance_zh(0.35));
    texts.push(format_bark_percent_zh(0.68));
    texts.push(format_voices_zh(6));
    texts.push(format_tremolo_rate_depth_zh(4.8, 0.72));
    texts.push(format_velocity_curve_zh(0.25));
    texts.push(format_velocity_curve_zh(-0.30));
    texts.push(format_velocity_curve_zh(0.0));
    texts.push(format_peak_db_zh(0.75));
    texts.push(format_peak_db_zh(0.0));

    let size = Vec2::new(1280.0, 720.0);
    for theme_id in DawThemeId::ALL {
        for model in EpnoCanvasModelKind::ALL {
            let mut state = EpnoPickupCanvasState::for_model(model);
            state.theme_id = theme_id;
            for cmd in build_epno_canvas_commands(&state, size) {
                if let Draw2dCommand::Text { text, .. } = cmd {
                    texts.push(text);
                }
            }
        }
    }

    for text in &texts {
        assert!(!text.trim().is_empty(), "empty UI copy string");
        let lower = text.to_ascii_lowercase();
        for term in &forbidden_terms {
            assert!(
                !lower.contains(&term.to_ascii_lowercase()),
                "forbidden jargon '{term}' found in UI text '{text}'"
            );
        }
    }
}

#[test]
fn offscreen_render_four_themes_webp_non_empty() {
    let capture_dir = std::env::var_os("EPNO_PICKUP_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create epno pickup canvas capture dir");
    }

    let cases = [
        ("epno_pickup_canvas_dark_1280x720", DawThemeId::Dark),
        ("epno_pickup_canvas_light_1280x720", DawThemeId::Light),
        (
            "epno_pickup_canvas_warm_analog_1280x720",
            DawThemeId::WarmAnalog,
        ),
        (
            "epno_pickup_canvas_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = EpnoPickupCanvasState::full_load_showcase();
        let app = EpnoCanvasHarnessApp::with_theme(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render epno pickup canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EPNO_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_EPNO_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save epno pickup canvas png");
        }
        rendered.push(img);
    }

    if rendered.len() >= 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.05);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.05);
    }
}

#[test]
fn source_hygiene_guard() {
    let files = source_files();
    assert_eq!(files.len(), 7);

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let hardcoded_rgba_fn = concat!("Draw2d", "Color::", "rgba");
    let color_ctor_from = concat!("from_", "rgb");
    let color_ctor_new = concat!("Rgba8", "::new(");
    let color_ctor_rgb = concat!("Rgba8", "::rgb(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source file");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden keyword {unsafe_kw} in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden keyword {extern_kw} in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden collection {hash_map} in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden collection {hash_set} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded color {hardcoded_rgba} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba_fn),
            "hardcoded color {hardcoded_rgba_fn} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "hardcoded color ctor {color_ctor_from} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "hardcoded color ctor {color_ctor_new} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "hardcoded color ctor {color_ctor_rgb} in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(!content.contains(unwrap_call), "unwrap in {file_name}");
            assert!(!content.contains(expect_call), "expect in {file_name}");
            assert!(!content.contains(panic_macro), "panic in {file_name}");
            assert!(!content.contains(todo_macro), "todo in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented in {file_name}"
            );
        }
    }
}

#[test]
fn reset_and_model_switch_intents_update_state_deterministically() {
    let mut state = EpnoPickupCanvasState::full_load_showcase();
    apply_epno_canvas_intent(
        &mut state,
        EpnoCanvasIntent::SelectModel(EpnoCanvasModelKind::ClavinetD6Funk),
    );
    assert_eq!(state.model, EpnoCanvasModelKind::ClavinetD6Funk);
    apply_epno_canvas_intent(&mut state, EpnoCanvasIntent::SetVelocityCurve(-0.4));
    assert!((state.velocity_curve - (-0.4)).abs() < 1e-6);
    apply_epno_canvas_intent(&mut state, EpnoCanvasIntent::ResetPickupGeometry);
    assert!((state.horizontal_offset - 0.0).abs() < 1e-6);
    assert!((state.vertical_distance - 0.35).abs() < 1e-6);
}
