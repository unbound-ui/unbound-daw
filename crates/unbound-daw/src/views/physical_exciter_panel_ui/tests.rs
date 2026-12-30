use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::physical_exciter_panel_ui::copy::{
    UI_COPY_CATALOG, format_active_patch_subtitle, format_audition_summary, format_decay_seconds,
    format_percent, format_preset_count, format_topology_badge,
};
use crate::views::physical_exciter_panel_ui::{
    AREA_BODY_MACRO_MAX_PRIMITIVES, AREA_EXCITER_MAX_PRIMITIVES,
    AREA_PRESET_BROWSER_MAX_PRIMITIVES, AcousticBodyKind, ExciterKind, FACTORY_PRESET_COUNT,
    KEY_PHYSICAL_EXCITER_PANEL_CANVAS, KEY_PHYSICAL_EXCITER_PANEL_ROOT,
    MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES, MAX_PHYSICAL_EXCITER_PRIMITIVES,
    MAX_PHYSICAL_RESONATOR_BUDGET_PRIMITIVES, PhysicalExciterPanelAction,
    PhysicalExciterPanelHarnessApp, PhysicalExciterPanelLayout, PhysicalExciterPanelState,
    PhysicalExciterPanelView, PhysicalExciterStyle, PhysicalPresetCategoryFilter, ResonatorKind,
    apply_physical_exciter_panel_action, build_physical_exciter_panel_commands,
    factory_physical_presets,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("physical_exciter_panel_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read physical exciter panel ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let ax2 = a.origin.x + a.size.x;
    let ay2 = a.origin.y + a.size.y;
    let bx2 = b.origin.x + b.size.x;
    let by2 = b.origin.y + b.size.y;
    a.origin.x < bx2 && ax2 > b.origin.x && a.origin.y < by2 && ay2 > b.origin.y
}

fn rect_contained(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x
        && inner.origin.y >= outer.origin.y
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 0.01
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 0.01
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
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
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let hardcoded_from_rgba = concat!("Draw2d", "Color::", "from_rgba");
    let hardcoded_rgba8 = concat!("Rgba8", "::", "new(");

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
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "hardcoded from_rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8),
            "hardcoded rgba8 constructor found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "PHYSMOD",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "DSP",
        "DTO",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Rgba",
        "Mallet",
        "Pluck",
        "BlownReed",
        "Waveguide",
        "ModalBar",
        "CircularMembrane",
        "CylindricalTube",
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

    assert_eq!(format_percent(0.76), "76%");
    assert_eq!(format_percent(f32::NAN), "0%");
    assert_eq!(format_decay_seconds(4.2), "4.2 秒");
    assert_eq!(format_preset_count(12, 12), "显示 12 / 12 套");
    assert_eq!(
        format_topology_badge(
            ExciterKind::Pluck,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::SpruceSoundboard
        ),
        "拨弦 · 波导弦 · 云杉面板"
    );
    assert!(
        format_active_patch_subtitle(
            "古筝拨弦",
            ExciterKind::Pluck,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::SpruceSoundboard
        )
        .contains("古筝拨弦")
    );
    assert!(format_audition_summary(true, 60, 2).contains("试听中"));
}

#[test]
fn physical_exciter_all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let style = PhysicalExciterStyle::from_theme(theme_id);
        assert_eq!(style.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(style.text_primary, style.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(style.text_primary, style.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(style.text_primary, style.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(style.text_primary, style.overlay_bg) >= min_text_ratio);
        assert!(contrast_ratio(style.lcd_digits, style.lcd_bg) >= 4.5);
        assert!(contrast_ratio(style.text_on_accent, style.accent_primary) >= 3.0);

        let mut distinct = BTreeSet::new();
        for c in [
            style.category_plucked,
            style.category_bowed,
            style.category_percussion,
            style.category_wind,
        ] {
            distinct.insert((c.r, c.g, c.b));
        }
        assert!(distinct.len() >= 3);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = PhysicalExciterStyle::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn physical_exciter_primitive_budget_and_dual_viewport_geometry() {
    const {
        assert!(MAX_PHYSICAL_EXCITER_PRIMITIVES == 1000);
        assert!(MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES == 2350);
        assert!(MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES <= 2400);
        assert!(
            MAX_PHYSICAL_RESONATOR_BUDGET_PRIMITIVES + MAX_PHYSICAL_EXCITER_PRIMITIVES
                <= MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES
        );
    }

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = PhysicalExciterPanelState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let root = Rect::new(0.0, 0.0, w, h);
            let layout = PhysicalExciterPanelLayout::compute(root);
            assert!(rect_contained(layout.header_rect, root));
            assert!(rect_contained(layout.exciter_rect, root));
            assert!(rect_contained(layout.body_macro_rect, root));
            assert!(rect_contained(layout.preset_browser_rect, root));
            assert!(!rects_overlap(layout.header_rect, layout.exciter_rect));
            assert!(!rects_overlap(
                layout.header_rect,
                layout.preset_browser_rect
            ));
            assert!(!rects_overlap(layout.exciter_rect, layout.body_macro_rect));
            assert!(!rects_overlap(
                layout.exciter_rect,
                layout.preset_browser_rect
            ));
            assert!(!rects_overlap(
                layout.body_macro_rect,
                layout.preset_browser_rect
            ));

            let mut cmds = Vec::new();
            let stats = PhysicalExciterPanelView::render_with_stats(&mut cmds, root, theme, &state);
            assert!(stats.exciter_area_primitives <= AREA_EXCITER_MAX_PRIMITIVES);
            assert!(stats.body_macro_area_primitives <= AREA_BODY_MACRO_MAX_PRIMITIVES);
            assert!(stats.preset_browser_area_primitives <= AREA_PRESET_BROWSER_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= MAX_PHYSICAL_EXCITER_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives + MAX_PHYSICAL_RESONATOR_BUDGET_PRIMITIVES
                    <= MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES
            );

            let via_fn = build_physical_exciter_panel_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn physical_exciter_interactive_state_machine_and_presets() {
    let presets = factory_physical_presets();
    assert_eq!(presets.len(), FACTORY_PRESET_COUNT);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for p in &presets {
        assert!(ids.insert(p.id.clone()));
        assert!(names.insert(p.name_zh.clone()));
    }

    let mut state = PhysicalExciterPanelState::demo_full_load(DawThemeId::Dark);
    assert_eq!(state.filtered_presets().len(), 12);

    let mut category_sum = 0usize;
    for filter in PhysicalPresetCategoryFilter::SPECIFIC {
        apply_physical_exciter_panel_action(
            &mut state,
            &PhysicalExciterPanelAction::SetCategoryFilter(filter),
        );
        let count = state.filtered_presets().len();
        assert!(count > 0, "category {:?} must be non-empty", filter);
        category_sum += count;
    }
    assert_eq!(category_sum, 12);

    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::SetCategoryFilter(PhysicalPresetCategoryFilter::All),
    );
    assert_eq!(state.filtered_presets().len(), 12);

    for kind in ExciterKind::ALL {
        apply_physical_exciter_panel_action(
            &mut state,
            &PhysicalExciterPanelAction::SelectExciterKind(kind),
        );
        assert_eq!(state.patch.exciter.kind, kind);
    }

    for body in AcousticBodyKind::ALL {
        apply_physical_exciter_panel_action(
            &mut state,
            &PhysicalExciterPanelAction::SelectBodyKind(body),
        );
        assert_eq!(state.patch.body.kind, body);
    }

    apply_physical_exciter_panel_action(&mut state, &PhysicalExciterPanelAction::SetBodySize(2.5));
    assert!((state.patch.body.size - 1.0).abs() < 1e-6);
    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::SetHighFreqDamping(-0.5),
    );
    assert!((state.patch.high_freq_damping - 0.0).abs() < 1e-6);
    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::SetDispersion(f32::NAN),
    );
    assert!(state.patch.dispersion_amount.is_finite());
    apply_physical_exciter_panel_action(&mut state, &PhysicalExciterPanelAction::SetBodyMix(0.85));
    assert!((state.patch.body.coupling_mix - 0.85).abs() < 1e-6);
    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::SetDecaySeconds(99.0),
    );
    assert!((state.patch.decay_seconds - 16.0).abs() < 1e-6);

    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::LoadPreset(String::from("timpani_membrane")),
    );
    assert_eq!(state.selected_preset_id, "timpani_membrane");
    assert_eq!(state.patch.exciter.kind, ExciterKind::Mallet);
    assert_eq!(state.patch.body.kind, AcousticBodyKind::KettleCavity);

    let prev_count = state.audition_trigger_count;
    apply_physical_exciter_panel_action(
        &mut state,
        &PhysicalExciterPanelAction::TriggerAuditionNote {
            midi_pitch: 64,
            velocity: 0.9,
        },
    );
    assert!(state.preview_active);
    assert_eq!(state.last_audition_pitch, 64);
    assert_eq!(state.audition_trigger_count, prev_count + 1);

    apply_physical_exciter_panel_action(&mut state, &PhysicalExciterPanelAction::StopAudition);
    assert!(!state.preview_active);
}

#[test]
fn physical_exciter_offscreen_render_four_themes_and_dual_viewports() {
    let capture_dir = std::env::var_os("PHYSICAL_EXCITER_PANEL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create physical exciter panel capture dir");
    }

    let cases = [
        (
            "physical_exciter_dark_1280x800",
            DawThemeId::Dark,
            PhysicalExciterPanelState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "physical_exciter_light_1280x800",
            DawThemeId::Light,
            PhysicalExciterPanelState::demo_full_load(DawThemeId::Light),
        ),
        (
            "physical_exciter_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            PhysicalExciterPanelState::demo_bowed_audition(DawThemeId::WarmAnalog),
        ),
        (
            "physical_exciter_high_contrast_1280x800",
            DawThemeId::HighContrast,
            PhysicalExciterPanelState::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = PhysicalExciterPanelHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render physical exciter panel frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_EXCITER_PANEL_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_PHYSICAL_EXCITER_PANEL_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save physical exciter panel png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }

    let compact_w = 1024u32;
    let compact_h = 720u32;
    let compact_rect = Rect::new(0.0, 0.0, compact_w as f32, compact_h as f32);
    let compact_app = PhysicalExciterPanelHarnessApp::new(
        PhysicalExciterPanelState::demo_full_load(DawThemeId::Dark),
        compact_w as f32,
        compact_h as f32,
    );
    if let Ok(mut harness) = OffscreenTestHarness::try_new(compact_app, compact_w, compact_h) {
        harness
            .runtime_mut()
            .set_theme(DawThemeId::Dark.theme_kind());
        let compact_img = harness
            .render_frame(0.0)
            .expect("render compact physical exciter panel frame");
        assert!(!compact_img.region_is_uniform(compact_rect));
    }
}
