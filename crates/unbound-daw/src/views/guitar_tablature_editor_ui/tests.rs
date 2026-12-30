use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::guitar_tablature_editor_ui::copy::{
    UI_COPY_CATALOG, format_curve_factor, format_ms, format_percent_ratio,
    format_selection_summary, format_semitones, format_tuning_badge, format_zoom_badge,
};
use crate::views::guitar_tablature_editor_ui::{
    FingeringStylePreset, FretPosition, GuitarTablatureEditorState, GuitarTablatureHarnessApp,
    GuitarTablatureLayoutMetrics, GuitarTablatureStyle, GuitarTablatureUiAction, GuitarTechnique,
    GuitarTechniqueKind, KEY_GUITAR_TAB_CANVAS, KEY_GUITAR_TAB_ROOT,
    MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES, MAX_GUITAR_FRETBOARD_BUDGET_REF,
    MAX_GUITAR_TABLATURE_PRIMITIVES, PickDirection, apply_guitar_tablature_action,
    build_guitar_tablature_editor_commands_with_stats, handle_guitar_tablature_pointer_event,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;

fn guitar_tab_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/guitar_tablature_editor_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read guitar_tablature_editor_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn center(rect: Rect) -> [f32; 2] {
    [
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    ]
}

#[test]
fn source_hygiene_guard() {
    let files = guitar_tab_source_files();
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

    assert!(format_ms(28.0).contains("28.0"));
    assert!(format_ms(f32::NAN).contains("0.0"));
    assert!(format_percent_ratio(0.45).contains("45%"));
    assert!(format_curve_factor(1.25).contains("1.25x"));
    assert!(format_semitones(2.0).contains("+2.0"));
    assert!(format_tuning_badge(6, 2, 120).contains("变调夹第2品"));
    assert!(format_zoom_badge(1.0).contains("100%"));
    assert!(format_selection_summary(2, Some(2), Some(5), 3).contains("已选音符 2"));
    assert!(format_selection_summary(0, None, None, 0).contains("未选中音符"));
}

#[test]
fn guitar_tablature_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let style = GuitarTablatureStyle::from_theme(theme_id);
        assert_eq!(style.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(style.text_primary, style.canvas_bg) >= min_text_ratio,
            "theme {:?} primary text on canvas_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(style.text_primary, style.panel_bg) >= min_text_ratio,
            "theme {:?} primary text on panel_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(style.text_primary, style.card_bg) >= min_text_ratio,
            "theme {:?} primary text on card_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(style.text_primary, style.staff_bg) >= min_text_ratio,
            "theme {:?} primary text on staff_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(style.text_on_accent, style.accent_primary) >= 4.5,
            "theme {:?} text_on_accent on accent_primary below 4.5",
            theme_id
        );

        let mut distinct_accents = BTreeSet::new();
        for c in [
            style.playhead,
            style.bend_curve,
            style.legato_arc,
            style.strum_arrow,
        ] {
            distinct_accents.insert((c.r, c.g, c.b));
        }
        assert!(distinct_accents.len() >= 3);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = GuitarTablatureStyle::from_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn primitive_budget_full_load_four_themes_two_resolutions() {
    const {
        assert!(
            MAX_GUITAR_TABLATURE_PRIMITIVES + MAX_GUITAR_FRETBOARD_BUDGET_REF
                <= MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES
        );
        assert!(MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES <= 2400);
    }

    let viewports = [Vec2::new(1280.0, 800.0), Vec2::new(1024.0, 720.0)];
    for theme_id in DawThemeId::ALL {
        let studio = GuitarTablatureEditorState::studio_demo(theme_id);
        let dense = GuitarTablatureEditorState::dense_eight_string_stress_demo(theme_id);

        for vp in viewports {
            let (cmds_studio, stats_studio) =
                build_guitar_tablature_editor_commands_with_stats(&studio, vp, theme_id);
            assert!(!cmds_studio.is_empty());
            assert_eq!(cmds_studio.len(), stats_studio.total_primitives);
            assert!(
                stats_studio.total_primitives <= MAX_GUITAR_TABLATURE_PRIMITIVES,
                "studio demo exceeded budget on {:?} {:?}: {}",
                theme_id,
                vp,
                stats_studio.total_primitives
            );

            let (cmds_dense, stats_dense) =
                build_guitar_tablature_editor_commands_with_stats(&dense, vp, theme_id);
            assert!(!cmds_dense.is_empty());
            assert_eq!(cmds_dense.len(), stats_dense.total_primitives);
            assert!(
                stats_dense.total_primitives <= MAX_GUITAR_TABLATURE_PRIMITIVES,
                "dense 8-string stress demo exceeded budget on {:?} {:?}: {}",
                theme_id,
                vp,
                stats_dense.total_primitives
            );
            assert!(
                stats_dense.total_primitives + MAX_GUITAR_FRETBOARD_BUDGET_REF
                    <= MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES
            );
        }
    }
}

#[test]
fn pointer_interaction_and_state_mutations() {
    let mut state = GuitarTablatureEditorState::studio_demo(DawThemeId::Dark);
    let vp = Vec2::new(1280.0, 800.0);
    let layout =
        GuitarTablatureLayoutMetrics::compute(Rect::new(0.0, 0.0, vp.x, vp.y), state.zoom_scale);

    let follow_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.btn_follow_rect),
        true,
        false,
    );
    assert_eq!(
        follow_acts,
        vec![GuitarTablatureUiAction::SetFollowPlayhead(false)]
    );
    apply_guitar_tablature_action(&mut state, &follow_acts[0]);
    assert!(!state.follow_playhead);

    let opt_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.btn_auto_optimize_rect),
        true,
        false,
    );
    assert_eq!(
        opt_acts,
        vec![GuitarTablatureUiAction::RequestAutoOptimizeFingering(
            FingeringStylePreset::Balanced
        )]
    );
    apply_guitar_tablature_action(&mut state, &opt_acts[0]);
    assert!(state.status_message.contains("指法优化"));

    let exp_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.btn_export_rect),
        true,
        false,
    );
    assert_eq!(
        exp_acts,
        vec![GuitarTablatureUiAction::RequestExportAsciiTab]
    );
    apply_guitar_tablature_action(&mut state, &exp_acts[0]);
    assert!(state.status_message.contains("文字六线谱"));

    let imp_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.btn_import_rect),
        true,
        false,
    );
    assert_eq!(imp_acts, vec![GuitarTablatureUiAction::RequestImportTab]);
    apply_guitar_tablature_action(&mut state, &imp_acts[0]);
    assert!(state.status_message.contains("导入"));

    let tech_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.technique_rects[6]),
        true,
        false,
    );
    assert_eq!(
        tech_acts,
        vec![GuitarTablatureUiAction::ToggleTechniqueKind(
            GuitarTechniqueKind::Harmonic
        )]
    );
    apply_guitar_tablature_action(&mut state, &tech_acts[0]);
    assert!(
        state
            .active_techniques
            .contains(&GuitarTechniqueKind::Harmonic)
    );

    let pick_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.pick_direction_rects[1]),
        true,
        false,
    );
    assert!(matches!(
        pick_acts.as_slice(),
        [GuitarTablatureUiAction::UpdateStrumParams(p)] if p.pick_direction == PickDirection::Upstroke
    ));
    apply_guitar_tablature_action(&mut state, &pick_acts[0]);
    assert_eq!(
        state.active_strum_params.pick_direction,
        PickDirection::Upstroke
    );

    let slider_acts = handle_guitar_tablature_pointer_event(
        &state,
        vp,
        center(layout.slider_rects[3]),
        true,
        false,
    );
    assert!(matches!(
        slider_acts.as_slice(),
        [GuitarTablatureUiAction::UpdateArticulationParams(_)]
    ));
    apply_guitar_tablature_action(&mut state, &slider_acts[0]);
    assert!((state.active_articulation_params.palm_mute_depth - 0.5).abs() < 0.05);

    apply_guitar_tablature_action(
        &mut state,
        &GuitarTablatureUiAction::SetNoteFret {
            note_id: 104,
            pos: FretPosition {
                string_index: 3,
                fret: 7,
            },
        },
    );
    let edited = state
        .notes
        .iter()
        .find(|n| n.note_id == 104)
        .expect("note 104");
    assert_eq!(edited.pos.fret, 7);

    apply_guitar_tablature_action(
        &mut state,
        &GuitarTablatureUiAction::ApplyTechnique {
            note_id: 104,
            technique: GuitarTechnique::Tap,
        },
    );
    let tapped = state
        .notes
        .iter()
        .find(|n| n.note_id == 104)
        .expect("note 104");
    assert!(
        tapped
            .techniques
            .iter()
            .any(|t| matches!(t, GuitarTechnique::Tap))
    );

    let nan_acts =
        handle_guitar_tablature_pointer_event(&state, vp, [f32::NAN, 100.0], true, false);
    assert!(nan_acts.is_empty());
}

#[test]
fn guitar_tablature_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("GUITAR_TAB_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create guitar tab capture dir");
    }

    let dark_1280 = GuitarTablatureEditorState::studio_demo(DawThemeId::Dark);
    let light_1280 = GuitarTablatureEditorState::studio_demo(DawThemeId::Light);
    let mut dark_1024 = GuitarTablatureEditorState::studio_demo(DawThemeId::Dark);
    dark_1024.active_strum_params.pick_direction = PickDirection::Alternate;
    dark_1024.fingering_style = FingeringStylePreset::HighFretLead;
    let mut light_1024 = GuitarTablatureEditorState::studio_demo(DawThemeId::Light);
    light_1024.capo_fret = 2;
    light_1024.active_strum_params.pick_direction = PickDirection::Fingerstyle;
    light_1024.fingering_style = FingeringStylePreset::OpenPosition;

    let cases = [
        (
            "guitar_tablature_editor_dark_1280x800",
            DawThemeId::Dark,
            dark_1280,
            1280u32,
            800u32,
        ),
        (
            "guitar_tablature_editor_light_1280x800",
            DawThemeId::Light,
            light_1280,
            1280u32,
            800u32,
        ),
        (
            "guitar_tablature_editor_dark_1024x720",
            DawThemeId::Dark,
            dark_1024,
            1024u32,
            720u32,
        ),
        (
            "guitar_tablature_editor_light_1024x720",
            DawThemeId::Light,
            light_1024,
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = GuitarTablatureHarnessApp::new(state, Vec2::new(width as f32, height as f32));
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render guitar tablature editor frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_TAB_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_GUITAR_TAB_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save guitar tablature png");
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
