use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::guitar_fretboard_canvas_ui::copy::{
    UI_COPY_CATALOG, format_audition_readout, format_capo_badge, format_header_summary,
};
use crate::views::guitar_fretboard_canvas_ui::{
    FretLabelMode, FretPosition, GuitarFretboardCanvasState, GuitarFretboardHarnessApp,
    GuitarFretboardLayoutMetrics, GuitarFretboardStyle, GuitarFretboardUiAction,
    GuitarTuningPreset, Handedness, KEY_GUITAR_FRETBOARD_CANVAS, KEY_GUITAR_FRETBOARD_ROOT,
    MAX_GUITAR_FRETBOARD_PRIMITIVES, apply_guitar_fretboard_action,
    build_guitar_fretboard_canvas_commands_with_stats, fret_scale_position,
    handle_guitar_fretboard_pointer,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

const GUITAR_W5_BUDGET_CAP: usize = 1050;
const COMBINED_GUITAR_BUDGET_CAP: usize = 2400;

fn guitar_fretboard_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/guitar_fretboard_canvas_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read guitar_fretboard_canvas_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = guitar_fretboard_source_files();
    assert_eq!(files.len(), 6);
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
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden low-level block keyword found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba color found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect found in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro found in {file_name}"
            );
            assert!(
                !content.contains(todo_macro),
                "forbidden placeholder macro found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "GUITAR-W1",
        "GUITAR-W2",
        "GUITAR-W3",
        "GUITAR-W4",
        "GUITAR-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "DSP",
        "OffscreenTestHarness",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    let formatted = [
        format_capo_badge(0),
        format_capo_badge(4),
        format_header_summary("标准六弦", 6, 0, 24, 2),
        format_audition_readout(2, 5, 60),
    ];
    for text in formatted {
        assert!(
            text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "formatted copy must contain Simplified Chinese: {text}"
        );
        for term in forbidden_jargon {
            assert!(!text.contains(term));
        }
    }
}

#[test]
fn guitar_fretboard_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let style = GuitarFretboardStyle::from_theme(theme_id);
        let min_body = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(
            contrast_ratio(style.text_primary, style.canvas_bg) >= min_body,
            "{theme_id:?} text_primary vs canvas_bg contrast below {min_body}"
        );
        assert!(
            contrast_ratio(style.text_primary, style.panel_bg) >= min_body,
            "{theme_id:?} text_primary vs panel_bg contrast below {min_body}"
        );
        assert!(
            contrast_ratio(style.text_primary, style.card_bg) >= min_body,
            "{theme_id:?} text_primary vs card_bg contrast below {min_body}"
        );
        assert!(
            contrast_ratio(style.lcd_digits, style.lcd_bg) >= 4.5,
            "{theme_id:?} lcd_digits vs lcd_bg contrast below 4.5"
        );
        let root_fg = style.readable_text_on(style.root_fill);
        assert!(
            contrast_ratio(root_fg, style.root_fill) >= 3.0,
            "{theme_id:?} root badge text contrast below 3.0"
        );
        let chord_fg = style.readable_text_on(style.chord_fill);
        assert!(
            contrast_ratio(chord_fg, style.chord_fill) >= 3.0,
            "{theme_id:?} chord badge text contrast below 3.0"
        );
    }
}

#[test]
fn guitar_fretboard_full_load_primitive_budget_guard() {
    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];
    for theme_id in DawThemeId::ALL {
        let full_load = GuitarFretboardCanvasState::demo_eight_string_full_load(theme_id);
        for size in viewports {
            let (cmds, stats) =
                build_guitar_fretboard_canvas_commands_with_stats(&full_load, size, theme_id);
            assert!(!cmds.is_empty());
            assert_eq!(cmds.len(), stats.total_primitives);
            assert!(
                stats.total_primitives <= MAX_GUITAR_FRETBOARD_PRIMITIVES,
                "{theme_id:?} {size:?} total primitives {} exceeded {}",
                stats.total_primitives,
                MAX_GUITAR_FRETBOARD_PRIMITIVES
            );
            assert!(
                stats.total_primitives + GUITAR_W5_BUDGET_CAP <= COMBINED_GUITAR_BUDGET_CAP,
                "combined W4+W5 primitives exceeded {COMBINED_GUITAR_BUDGET_CAP}"
            );
        }
    }
}

#[test]
fn guitar_fretboard_scale_ratio_and_left_handed_mirror_test() {
    assert!((fret_scale_position(0) - 0.0).abs() < 1e-6);
    assert!((fret_scale_position(12) - 0.5).abs() < 1e-5);
    assert!((fret_scale_position(24) - 0.75).abs() < 1e-5);

    let mut prev_gap = f32::INFINITY;
    for fret in 1..=24u8 {
        let gap = fret_scale_position(fret) - fret_scale_position(fret - 1);
        assert!(gap > 0.0 && gap < prev_gap);
        prev_gap = gap;
    }

    let size = Vec2::new(1280.0, 800.0);
    let mut state = GuitarFretboardCanvasState::demo_c_major_six_string(DawThemeId::Dark);
    let right_layout = GuitarFretboardLayoutMetrics::compute(size, &state);
    let rx0 = right_layout.wire_x(0).expect("right wire 0");
    let rx12 = right_layout.wire_x(12).expect("right wire 12");
    let rx24 = right_layout.wire_x(24).expect("right wire 24");
    assert!(rx0 < rx12 && rx12 < rx24);

    apply_guitar_fretboard_action(
        &mut state,
        &GuitarFretboardUiAction::ToggleHandedness(Handedness::LeftHanded),
    );
    let left_layout = GuitarFretboardLayoutMetrics::compute(size, &state);
    let lx0 = left_layout.wire_x(0).expect("left wire 0");
    let lx12 = left_layout.wire_x(12).expect("left wire 12");
    let lx24 = left_layout.wire_x(24).expect("left wire 24");
    assert!(lx0 > lx12 && lx12 > lx24);

    let c12 = Vec2::new(
        left_layout.fret_center_x(12).expect("left fret 12 center"),
        left_layout.string_ys[2],
    );
    let action = handle_guitar_fretboard_pointer(&mut state, size, c12, true);
    assert!(matches!(
        action,
        Some(GuitarFretboardUiAction::AuditionFret {
            pos: FretPosition {
                string_index: 2,
                fret: 12,
            },
            ..
        })
    ));

    let preset_center = Vec2::new(
        left_layout.tuning_btn_rects[5].origin.x + 10.0,
        left_layout.tuning_btn_rects[5].origin.y + 10.0,
    );
    let preset_action = handle_guitar_fretboard_pointer(&mut state, size, preset_center, true);
    assert_eq!(
        preset_action,
        Some(GuitarFretboardUiAction::SelectTuningPreset(
            GuitarTuningPreset::EightStringStandard
        ))
    );
    if let Some(act) = preset_action {
        apply_guitar_fretboard_action(&mut state, &act);
    }
    assert_eq!(state.tuning.string_count(), 8);

    let mode_center = Vec2::new(
        left_layout.label_btn_rects[2].origin.x + 10.0,
        left_layout.label_btn_rects[2].origin.y + 10.0,
    );
    let mode_action = handle_guitar_fretboard_pointer(&mut state, size, mode_center, true);
    assert_eq!(
        mode_action,
        Some(GuitarFretboardUiAction::SetLabelMode(
            FretLabelMode::FingerNumber
        ))
    );

    assert!(
        handle_guitar_fretboard_pointer(&mut state, size, Vec2::new(f32::NAN, 100.0), true)
            .is_none()
    );
}

#[test]
fn guitar_fretboard_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("GUITAR_FRETBOARD_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create guitar fretboard capture dir");
    }

    let dark_1280 = GuitarFretboardCanvasState::demo_c_major_six_string(DawThemeId::Dark);
    let mut light_1280 = GuitarFretboardCanvasState::demo_c_major_six_string(DawThemeId::Light);
    light_1280.label_mode = FretLabelMode::ScaleDegree;
    light_1280.visible_start_fret = 0;
    light_1280.visible_end_fret = 12;

    let mut dark_1024 = GuitarFretboardCanvasState::demo_eight_string_full_load(DawThemeId::Dark);
    dark_1024.label_mode = FretLabelMode::NoteName;

    let mut light_1024 = GuitarFretboardCanvasState::demo_c_major_six_string(DawThemeId::Light);
    light_1024.handedness = Handedness::LeftHanded;
    light_1024.label_mode = FretLabelMode::FingerNumber;

    let cases = [
        (
            "guitar_fretboard_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "guitar_fretboard_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "guitar_fretboard_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "guitar_fretboard_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = GuitarFretboardHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render guitar fretboard frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_FRETBOARD_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_FRETBOARD_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save guitar fretboard png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
