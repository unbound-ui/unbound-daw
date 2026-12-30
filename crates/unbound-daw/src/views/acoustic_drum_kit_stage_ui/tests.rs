use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_drum_kit_stage_ui::copy::{
    UI_COPY_CATALOG, format_db_zh, format_delay_ms_zh, format_freq_zh, format_percent_zh,
    theme_name_zh,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    ACDRUM_BLEED_HEATMAP_BUDGET, ACDRUM_MODAL_SPECTRUM_BUDGET, ACDRUM_STAGE_CANVAS_BUDGET,
    ACDRUM_STAGE_TOTAL_BUDGET, AcousticDrumStageAction, AcousticDrumStageHit,
    AcousticDrumStageViewState, DRUM_PIECE_COUNT, DrumPieceKind, KEY_ACDRUM_STAGE_CANVAS,
    KEY_ACDRUM_STAGE_ROOT, MIC_HANDLE_COUNT, MODAL_SPECTRUM_POINTS, MicHandleKind,
    apply_stage_action,
};
use crate::views::acoustic_drum_kit_stage_ui::theme_bridge::AcousticDrumStageColors;
use crate::views::acoustic_drum_kit_stage_ui::{
    AcousticDrumStageHarnessApp, AcousticDrumStageLayout, Draw2d, hit_test_acoustic_drum_stage,
    render_acoustic_drum_stage,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

fn source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/acoustic_drum_kit_stage_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read acoustic_drum_kit_stage_ui dir");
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
                "line start x out: {start:?}"
            );
            assert!(
                start.y >= -eps && start.y <= height + eps,
                "line start y out: {start:?}"
            );
            assert!(
                end.x >= -eps && end.x <= width + eps,
                "line end x out: {end:?}"
            );
            assert!(
                end.y >= -eps && end.y <= height + eps,
                "line end y out: {end:?}"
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
                    && bounds.origin.y + bounds.size.y <= height + 6.0,
                "text extent out: {bounds:?} in {width}x{height}"
            );
        }
        _ => {}
    }
}

#[test]
fn primitive_budget_stays_within_1300_across_all_4_themes() {
    let state = AcousticDrumStageViewState::full_load_showcase();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    for theme_id in DawThemeId::ALL {
        let mut draw = Draw2d::new();
        let report = render_acoustic_drum_stage(&mut draw, bounds, &state, theme_id);
        println!(
            "acdrum_stage_stats theme={theme_id:?} total={} chrome={} stage={} modal={} bleed={}",
            report.total_primitives,
            report.chrome_primitives,
            report.stage_primitives,
            report.modal_primitives,
            report.bleed_primitives
        );
        assert!(!draw.is_empty());
        assert_eq!(draw.len(), report.total_primitives);
        assert!(report.stage_primitives <= ACDRUM_STAGE_CANVAS_BUDGET);
        assert!(report.modal_primitives <= ACDRUM_MODAL_SPECTRUM_BUDGET);
        assert!(report.bleed_primitives <= ACDRUM_BLEED_HEATMAP_BUDGET);
        assert!(report.total_primitives <= ACDRUM_STAGE_TOTAL_BUDGET);
        for cmd in &draw {
            assert_command_within_viewport(cmd, bounds.size.x, bounds.size.y);
        }
    }
}

#[test]
fn zero_hardcoded_rgba_in_production_sources() {
    let patterns = [
        concat!("Draw2d", "Color::", "Rgba"),
        concat!("Draw2d", "Color::", "rgba"),
        concat!("Rgba8", "::new("),
        concat!("Rgba8", "::rgb("),
        concat!("from_", "rgb"),
        concat!("Rgba", "::new("),
    ];
    for path in source_files() {
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if file_name == "tests.rs" {
            continue;
        }
        let content = fs::read_to_string(&path).expect("read source file");
        for pat in patterns {
            assert!(
                !content.contains(pat),
                "hardcoded color pattern {pat} found in {file_name}"
            );
        }
    }
}

#[test]
fn wcag_contrast_audit_passes_all_4_themes() {
    for theme_id in DawThemeId::ALL {
        let colors = AcousticDrumStageColors::for_theme(theme_id);
        let body_min = match theme_id {
            DawThemeId::HighContrast => 7.0,
            _ => 4.5,
        };
        assert!(
            colors.audit_wcag_contrast(),
            "wcag audit helper failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= body_min,
            "primary on canvas failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= body_min,
            "primary on panel failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= body_min,
            "primary on card failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.plot_bg) >= body_min,
            "primary on plot failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(
                colors.border_contrast_color(colors.panel_bg),
                colors.panel_bg
            ) >= 3.0,
            "panel border contrast failed for {theme_id:?}"
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "acdrum", "schema", "dsp", "dto", "vec3", "fnv1a", "rfc", "m12", "w4", "draw2d", "rgba",
        "nan", "todo", "fixme", "midi", "rms", "fft",
    ];
    let mut texts: Vec<String> = UI_COPY_CATALOG.iter().map(|s| (*s).to_owned()).collect();
    for theme_id in DawThemeId::ALL {
        texts.push(theme_name_zh(theme_id).to_owned());
    }
    texts.push(format_delay_ms_zh(4.2));
    texts.push(format_freq_zh(62.0));
    texts.push(format_freq_zh(2400.0));
    texts.push(format_percent_zh(0.78));
    texts.push(format_db_zh(0.84));
    texts.push(format_db_zh(0.0));

    let state = AcousticDrumStageViewState::full_load_showcase();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    for theme_id in DawThemeId::ALL {
        let mut draw = Draw2d::new();
        let _ = render_acoustic_drum_stage(&mut draw, bounds, &state, theme_id);
        for cmd in draw {
            if let Draw2dCommand::Text { text, .. } = cmd {
                texts.push(text);
            }
        }
    }

    for text in &texts {
        assert!(!text.trim().is_empty(), "empty UI copy string");
        let lower = text.to_ascii_lowercase();
        for term in forbidden {
            assert!(
                !lower.contains(term),
                "forbidden jargon '{term}' found in UI text '{text}'"
            );
        }
    }
}

#[test]
fn hit_test_detects_all_8_drum_pieces_and_mic_handles() {
    let mut state = AcousticDrumStageViewState::full_load_showcase();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = AcousticDrumStageLayout::compute(bounds, &state);

    for (&piece, &pt) in DrumPieceKind::ALL
        .iter()
        .zip(layout.stage_layout.piece_centers.iter())
        .take(DRUM_PIECE_COUNT)
    {
        let hit = hit_test_acoustic_drum_stage(bounds, pt, &state);
        assert_eq!(hit, Some(AcousticDrumStageHit::DrumPiece(piece)));
    }

    for (&mic, &pt) in MicHandleKind::ALL
        .iter()
        .zip(layout.stage_layout.mic_centers.iter())
        .take(MIC_HANDLE_COUNT)
    {
        let hit = hit_test_acoustic_drum_stage(bounds, pt, &state);
        assert_eq!(hit, Some(AcousticDrumStageHit::MicHandle(mic)));
    }

    apply_stage_action(
        &mut state,
        AcousticDrumStageAction::MoveMic {
            mic: MicHandleKind::RoomLeft,
            pos_norm: [0.12, 0.85],
        },
    );
    assert_eq!(state.active_mic, Some(MicHandleKind::RoomLeft));
}

#[test]
fn hit_test_strike_target_maps_center_to_edge_radius() {
    let state = AcousticDrumStageViewState::full_load_showcase();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = AcousticDrumStageLayout::compute(bounds, &state);
    let tc = layout.modal_layout.target_center;
    let tr = layout.modal_layout.target_radius;

    let center_hit = hit_test_acoustic_drum_stage(bounds, tc, &state).expect("center hit");
    match center_hit {
        AcousticDrumStageHit::StrikeTarget { strike_radius, .. } => {
            assert!(
                strike_radius < 0.05,
                "center radius too large: {strike_radius}"
            );
        }
        other => panic!("unexpected hit at center: {other:?}"),
    }

    let edge_pt = Vec2::new(tc.x + tr * 0.96, tc.y);
    let edge_hit = hit_test_acoustic_drum_stage(bounds, edge_pt, &state).expect("edge hit");
    match edge_hit {
        AcousticDrumStageHit::StrikeTarget { strike_radius, .. } => {
            assert!(
                strike_radius > 0.90,
                "edge radius too small: {strike_radius}"
            );
        }
        other => panic!("unexpected hit at edge: {other:?}"),
    }
}

#[test]
fn narrow_and_wide_bounds_render_without_overflow_or_panic() {
    let state = AcousticDrumStageViewState::full_load_showcase();
    let sizes = [
        (720.0_f32, 420.0_f32),
        (1280.0_f32, 720.0_f32),
        (1920.0_f32, 1080.0_f32),
        (160.0_f32, 120.0_f32),
    ];
    for (w, h) in sizes {
        let bounds = Rect::new(0.0, 0.0, w, h);
        let mut draw = Draw2d::new();
        let report = render_acoustic_drum_stage(&mut draw, bounds, &state, DawThemeId::Dark);
        assert!(report.total_primitives <= ACDRUM_STAGE_TOTAL_BUDGET);
        for cmd in &draw {
            assert_command_within_viewport(cmd, w, h);
        }
    }
}

#[test]
fn nan_meter_and_spectrum_values_render_safely() {
    let mut state = AcousticDrumStageViewState::full_load_showcase();
    state.modal_spectrum_db[0] = f32::NAN;
    state.modal_spectrum_db[MODAL_SPECTRUM_POINTS / 2] = f32::INFINITY;
    state.modal_spectrum_db[MODAL_SPECTRUM_POINTS - 1] = f32::NEG_INFINITY;
    state.bleed_matrix[0][1] = f32::NAN;
    state.bleed_matrix[2][3] = f32::INFINITY;
    state.bleed_matrix[4][5] = f32::NEG_INFINITY;
    state.snare_sympathy = f32::NAN;
    state.master_peak_l = f32::INFINITY;
    state.master_peak_r = f32::NEG_INFINITY;
    state.strike_radius = f32::NAN;
    state.strike_angle_rad = f32::INFINITY;

    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let mut draw = Draw2d::new();
    let report = render_acoustic_drum_stage(&mut draw, bounds, &state, DawThemeId::WarmAnalog);
    assert!(report.total_primitives > 0);
    assert!(report.total_primitives <= ACDRUM_STAGE_TOTAL_BUDGET);
}

#[test]
fn offscreen_harness_renders_4_distinct_theme_webps() {
    let capture_dir = std::env::var_os("ACDRUM_STAGE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create acdrum stage capture dir");
    }

    let cases = [
        ("acdrum_stage_dark_1280x720", DawThemeId::Dark),
        ("acdrum_stage_light_1280x720", DawThemeId::Light),
        ("acdrum_stage_warm_analog_1280x720", DawThemeId::WarmAnalog),
        (
            "acdrum_stage_high_contrast_1280x720",
            DawThemeId::HighContrast,
        ),
    ];

    let width = 1280_u32;
    let height = 720_u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id) in cases {
        let state = AcousticDrumStageViewState::full_load_showcase();
        let app =
            AcousticDrumStageHarnessApp::with_theme(state, theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render acoustic drum stage frame");
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACDRUM_STAGE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_ACDRUM_STAGE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save acoustic drum stage png");
        }
        rendered.push((name, img));
    }

    for i in 0..rendered.len() {
        for j in (i + 1)..rendered.len() {
            let ratio = rendered[i]
                .1
                .diff_region_ratio(&rendered[j].1, full_rect, 4);
            assert!(
                ratio > 0.03,
                "themes {} and {} too similar: diff_ratio={ratio}",
                rendered[i].0,
                rendered[j].0
            );
        }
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
