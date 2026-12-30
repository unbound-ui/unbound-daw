use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_drawbar_rotary_canvas_ui::copy::{
    COPY_DRAWBAR_FOOTAGES, COPY_DRAWBAR_HARMONICS, UI_COPY_CATALOG, format_crossover_hz_zh,
    format_drum_rpm_zh, format_horn_rpm_zh, format_mic_angle_zh, format_saturation_pct_zh,
    format_tube_drive_zh, theme_name_zh,
};
use crate::views::organ_drawbar_rotary_canvas_ui::drawbar_bank_canvas::DRAWBAR_PANEL_MAX_PRIMITIVES;
use crate::views::organ_drawbar_rotary_canvas_ui::render::{
    OrganCanvasHarnessApp, OrganCanvasLayout, build_organ_canvas_commands,
    build_organ_canvas_commands_with_stats, hit_test_organ_canvas,
};
use crate::views::organ_drawbar_rotary_canvas_ui::rotary_cabinet_canvas::ROTARY_PANEL_MAX_PRIMITIVES;
use crate::views::organ_drawbar_rotary_canvas_ui::state::{
    KEY_ORGAN_CANVAS_DRAW, KEY_ORGAN_CANVAS_ROOT, ORGAN_CANVAS_DRAWBAR_COUNT,
    ORGAN_MAX_MIC_ANGLE_DEG, ORGAN_MIN_MIC_ANGLE_DEG, OrganCanvasAction, OrganCanvasRotarySpeed,
    OrganCanvasViewState, W4_MAX_PRIMITIVES, apply_organ_canvas_action,
};
use crate::views::organ_drawbar_rotary_canvas_ui::theme_bridge::OrganCanvasColors;
use crate::views::organ_drawbar_rotary_canvas_ui::tube_crossover_canvas::TUBE_PANEL_MAX_PRIMITIVES;
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

fn source_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("organ_drawbar_rotary_canvas_ui")
}

fn source_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(source_dir())
        .expect("read organ_drawbar_rotary_canvas_ui dir")
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("rs"))
        .collect();
    files.sort();
    files
}

fn assert_command_within_viewport(cmd: &Draw2dCommand, width: f32, height: f32) {
    let eps = 12.0_f32;
    match cmd {
        Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
            assert!(rect.origin.x >= -eps && rect.origin.y >= -eps);
            assert!(rect.origin.x + rect.size.x <= width + eps);
            assert!(rect.origin.y + rect.size.y <= height + eps);
        }
        Draw2dCommand::Circle { center, radius, .. } => {
            assert!(center.x - radius >= -eps && center.y - radius >= -eps);
            assert!(center.x + radius <= width + eps && center.y + radius <= height + eps);
        }
        Draw2dCommand::Line { start, end, .. } => {
            assert!(start.x >= -eps && start.y >= -eps);
            assert!(end.x <= width + eps && end.y <= height + eps);
        }
        Draw2dCommand::Text { bounds, .. } => {
            assert!(bounds.origin.x >= -eps && bounds.origin.y >= -eps);
            assert!(bounds.origin.x + bounds.size.x <= width + eps);
            assert!(bounds.origin.y + bounds.size.y <= height + eps);
        }
        _ => {}
    }
}

#[test]
fn primitive_budget_le_1300_across_all_4_themes_and_viewports() {
    let state = OrganCanvasViewState::full_load_showcase();
    let viewports = [(1280.0_f32, 720.0_f32), (1024.0_f32, 640.0_f32)];

    for theme_id in DawThemeId::ALL {
        for vp in viewports {
            let (cmds, stats) = build_organ_canvas_commands_with_stats(&state, theme_id, vp);
            println!(
                "theme={theme_id:?} vp={}x{} total={} chrome={} drawbar={} rotary={} tube={}",
                vp.0 as u32,
                vp.1 as u32,
                stats.total_primitives,
                stats.chrome_primitives,
                stats.drawbar_stats.total_primitives,
                stats.rotary_stats.total_primitives,
                stats.tube_stats.total_primitives
            );
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= W4_MAX_PRIMITIVES,
                "total {} > {}",
                stats.total_primitives,
                W4_MAX_PRIMITIVES
            );
            assert!(
                stats.drawbar_stats.total_primitives <= DRAWBAR_PANEL_MAX_PRIMITIVES,
                "drawbar {} > {}",
                stats.drawbar_stats.total_primitives,
                DRAWBAR_PANEL_MAX_PRIMITIVES
            );
            assert!(
                stats.rotary_stats.total_primitives <= ROTARY_PANEL_MAX_PRIMITIVES,
                "rotary {} > {}",
                stats.rotary_stats.total_primitives,
                ROTARY_PANEL_MAX_PRIMITIVES
            );
            assert!(
                stats.tube_stats.total_primitives <= TUBE_PANEL_MAX_PRIMITIVES,
                "tube {} > {}",
                stats.tube_stats.total_primitives,
                TUBE_PANEL_MAX_PRIMITIVES
            );
            for cmd in &cmds {
                assert_command_within_viewport(cmd, vp.0, vp.1);
            }
            let flat = build_organ_canvas_commands(&state, theme_id, vp);
            assert_eq!(flat.len(), cmds.len());
        }
    }
}

#[test]
fn hit_test_drawbar_drag_and_rotary_cabinet_actions_accurate() {
    let viewport = (1280.0_f32, 720.0_f32);
    let layout = OrganCanvasLayout::compute(viewport.0, viewport.1);
    let mut state = OrganCanvasViewState::full_load_showcase();

    for idx in 0..ORGAN_CANVAS_DRAWBAR_COUNT {
        let slot = layout.drawbar_layout.drawbar_slot_rect(idx);
        let track = layout.drawbar_layout.track_rect_for_slot(slot);

        let top_action = hit_test_organ_canvas(
            &state,
            viewport,
            track.origin.x + track.size.x * 0.5,
            track.origin.y + 2.0,
        )
        .expect("drawbar track top hit");
        assert_eq!(
            top_action,
            OrganCanvasAction::SetDrawbarStep {
                index: idx,
                step: 0
            }
        );
        apply_organ_canvas_action(&mut state, top_action);
        assert_eq!(state.drawbar_steps[idx], 0);
        assert_eq!(state.selected_drawbar, idx);

        let bot_action = hit_test_organ_canvas(
            &state,
            viewport,
            track.origin.x + track.size.x * 0.5,
            track.origin.y + track.size.y - 2.0,
        )
        .expect("drawbar track bottom hit");
        assert_eq!(
            bot_action,
            OrganCanvasAction::SetDrawbarStep {
                index: idx,
                step: 8
            }
        );
        apply_organ_canvas_action(&mut state, bot_action);
        assert_eq!(state.drawbar_steps[idx], 8);
    }

    let initial_speed = state.rotary_speed;
    let rotary_hit = hit_test_organ_canvas(
        &state,
        viewport,
        layout.rotary_layout.cabinet_center.x,
        layout.rotary_layout.cabinet_center.y,
    )
    .expect("rotary cabinet center hit");
    assert_eq!(rotary_hit, OrganCanvasAction::ToggleRotarySpeed);
    apply_organ_canvas_action(&mut state, rotary_hit);
    assert_ne!(state.rotary_speed, initial_speed);
    assert_eq!(state.rotary_speed, OrganCanvasRotarySpeed::BrakeStop);

    let badge = layout.rotary_layout.speed_badge_rect;
    let badge_hit = hit_test_organ_canvas(
        &state,
        viewport,
        badge.origin.x + badge.size.x * 0.5,
        badge.origin.y + badge.size.y * 0.5,
    )
    .expect("speed badge hit");
    assert_eq!(badge_hit, OrganCanvasAction::ToggleRotarySpeed);
    apply_organ_canvas_action(&mut state, badge_hit);
    assert_eq!(state.rotary_speed, OrganCanvasRotarySpeed::ChoraleSlow);

    let mic = layout.rotary_layout.mic_control_rect;
    let mic_hit = hit_test_organ_canvas(
        &state,
        viewport,
        mic.origin.x + mic.size.x * 0.5,
        mic.origin.y + mic.size.y * 0.5,
    )
    .expect("mic angle control hit");
    match mic_hit {
        OrganCanvasAction::AdjustMicAngleDeg(deg) => {
            assert!((ORGAN_MIN_MIC_ANGLE_DEG..=ORGAN_MAX_MIC_ANGLE_DEG).contains(&deg));
            apply_organ_canvas_action(&mut state, OrganCanvasAction::AdjustMicAngleDeg(deg));
            assert!((state.mic_angle_deg - deg).abs() < 1e-3);
        }
        other => panic!("unexpected mic action: {:?}", other),
    }
}

#[test]
fn theme_contrast_wcag_audit_across_all_4_themes() {
    for theme_id in DawThemeId::ALL {
        let tokens = tokens_for(theme_id);
        let colors = OrganCanvasColors::from_tokens(tokens);
        let min_body = theme_id.min_body_contrast_ratio();

        let panel_text = contrast_ratio(colors.text_primary, colors.panel_bg);
        assert!(
            panel_text >= min_body,
            "{theme_id:?} primary text on panel {panel_text:.2} < {min_body:.2}"
        );
        let card_text = contrast_ratio(colors.text_primary, colors.card_bg);
        assert!(
            card_text >= min_body,
            "{theme_id:?} primary text on card {card_text:.2} < {min_body:.2}"
        );
        let plot_text = contrast_ratio(colors.text_primary, colors.plot_bg);
        assert!(
            plot_text >= 3.0,
            "{theme_id:?} primary text on plot {plot_text:.2} < 3.0"
        );
        let pill_fg = colors.best_readable_text_on(colors.accent_primary);
        let pill_ratio = contrast_ratio(pill_fg, colors.accent_primary);
        assert!(
            pill_ratio >= 3.0,
            "{theme_id:?} pill text on accent {pill_ratio:.2} < 3.0"
        );
        let _ = theme_name_zh(theme_id);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ORGAN", "RFC", "M12", "W4", "W5", "ADAA", "LR4", "RPM", "V1", "C3", "Draw2d", "Rgba",
        "NaN", "TODO",
    ];

    let mut all_strings: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    for s in COPY_DRAWBAR_FOOTAGES {
        all_strings.push(s.to_owned());
    }
    for s in COPY_DRAWBAR_HARMONICS {
        all_strings.push(s.to_owned());
    }
    all_strings.push(format_horn_rpm_zh(408.0));
    all_strings.push(format_drum_rpm_zh(342.0));
    all_strings.push(format_mic_angle_zh(112.0));
    all_strings.push(format_crossover_hz_zh(800.0));
    all_strings.push(format_tube_drive_zh(11.5));
    all_strings.push(format_saturation_pct_zh(0.68));

    for text in all_strings {
        for token in forbidden {
            assert!(
                !text.contains(token),
                "forbidden jargon '{token}' found in copy '{text}'"
            );
        }
    }
}

#[test]
fn offscreen_render_4_themes_produces_non_empty_distinct_frames() {
    let capture_dir = std::env::var_os("ORGAN_CANVAS_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create organ canvas capture dir");
    }

    let cases = [
        ("organ_canvas_dark_1280x720", DawThemeId::Dark),
        ("organ_canvas_light_1280x720", DawThemeId::Light),
        ("organ_canvas_warm_analog_1280x720", DawThemeId::WarmAnalog),
        (
            "organ_canvas_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = OrganCanvasViewState::full_load_showcase();
        let app = OrganCanvasHarnessApp::new(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render organ canvas frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORGAN_CANVAS_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ORGAN_CANVAS_DRAW)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save organ canvas png");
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
    assert_eq!(files.len(), 9);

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
    let color_ctor_from = concat!("from_", "rgba");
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
            "forbidden color {hardcoded_rgba} in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba_fn),
            "forbidden color {hardcoded_rgba_fn} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_from),
            "forbidden ctor {color_ctor_from} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_new),
            "forbidden ctor {color_ctor_new} in {file_name}"
        );
        assert!(
            !content.contains(color_ctor_rgb),
            "forbidden ctor {color_ctor_rgb} in {file_name}"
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
