use std::fs;
use std::path::{Path, PathBuf};

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Rect;

use crate::views::keyzone_mapper_ui::KeyzoneMapperHarnessApp;
use crate::views::keyzone_mapper_ui::copy::{
    UI_COPY_CATALOG, format_midi_note_name, format_rr_badge, format_selected_summary,
    format_tune_badge,
};
use crate::views::keyzone_mapper_ui::piano_keyboard::{
    hit_test_piano_keyboard, is_black_key, midi_key_to_rect,
};
use crate::views::keyzone_mapper_ui::render::{
    KEY_KEYZONE_MAPPER_CANVAS, KEY_KEYZONE_MAPPER_ROOT, build_keyzone_mapper_draw_commands,
    hit_test_keyzone_mapper,
};
use crate::views::keyzone_mapper_ui::state::{
    DEFAULT_VISIBLE_HIGH_KEY, DEFAULT_VISIBLE_LOW_KEY, KEYBOARD_PRIMITIVE_BUDGET,
    KEYZONE_MAPPER_MAX_PRIMITIVES, KeyzoneMapperAction, KeyzoneMapperLayout, KeyzoneMapperUiState,
    MATRIX_PRIMITIVE_BUDGET, TOOLBAR_PRIMITIVE_BUDGET, ZoneEdgeHandle,
};
use crate::views::keyzone_mapper_ui::theme_bridge::{
    KeyzoneMapperThemeBridge, ROUND_ROBIN_COLOR_SLOTS, audit_keyzone_mapper_theme_contrast,
    blend_rgba8,
};
use crate::views::keyzone_mapper_ui::zone_matrix_canvas::{
    hit_test_zone_matrix, pointer_to_key_vel, zone_to_rect,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

fn module_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("keyzone_mapper_ui")
}

fn collect_rs_files(include_tests: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let entries = fs::read_dir(module_dir()).expect("read keyzone_mapper_ui dir");
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        if !include_tests && path.file_name().and_then(|s| s.to_str()) == Some("tests.rs") {
            continue;
        }
        files.push(path);
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_zero_unsafe_extern_hash_comments_and_hardcoded_rgba() {
    let all_files = collect_rs_files(true);
    let prod_files = collect_rs_files(false);
    assert!(prod_files.len() >= 6);

    let forbidden_prod_tokens = [
        concat!("Draw2dColor::", "Rgba"),
        concat!("is_dark_", "theme"),
        concat!("if ", "dark"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];

    for path in &prod_files {
        let content = fs::read_to_string(path).expect("read prod file");
        for token in forbidden_prod_tokens {
            assert!(
                !content.contains(token),
                "forbidden token {token} in {}",
                path.display()
            );
        }
    }

    let line_comment = concat!("/", "/");
    let block_comment_open = concat!("/", "*");
    let block_comment_close = concat!("*", "/");
    for path in &all_files {
        let content = fs::read_to_string(path).expect("read rs file");
        assert!(
            !content.contains(line_comment),
            "line comment forbidden in {}",
            path.display()
        );
        assert!(
            !content.contains(block_comment_open),
            "block comment forbidden in {}",
            path.display()
        );
        assert!(
            !content.contains(block_comment_close),
            "block comment close forbidden in {}",
            path.display()
        );
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("L", "OD"),
        concat!("Dirty", "Rect"),
        concat!("Draw", "2d"),
        concat!("To", "ken"),
        concat!("BTree", "Map"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("R", "FC"),
        concat!("P", "R"),
        concat!("AUTOSAMP", "-W"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Keyzone", "Mapper"),
        concat!("Round-", "Robin"),
        concat!("Key", "switch"),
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

    assert_eq!(format_midi_note_name(60), "C4");
    assert_eq!(format_midi_note_name(21), "A0");
    assert_eq!(format_midi_note_name(108), "C8");
    assert_eq!(format_rr_badge(0), "轮循1");
    assert!(format_selected_summary(2, 5).contains("+5"));
    assert_eq!(format_tune_badge(3), "+3");
    assert_eq!(format_tune_badge(-4), "-4");
}

#[test]
fn all_four_themes_pass_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let audit = audit_keyzone_mapper_theme_contrast(theme_id);
        assert!(audit.ssot_passed, "ssot failed for {theme_id:?}");
        assert!(
            audit.all_passed,
            "contrast audit failed for {theme_id:?}: {audit:?}"
        );
        let bridge = KeyzoneMapperThemeBridge::from_theme_id(theme_id);
        let mut unique_fills = std::collections::BTreeSet::new();
        for slot in 0..ROUND_ROBIN_COLOR_SLOTS {
            let swatch = bridge.rr_swatch(slot as u8);
            unique_fills.insert((swatch.fill.r, swatch.fill.g, swatch.fill.b));
        }
        assert!(
            unique_fills.len() >= 4,
            "round robin swatches must be visually distinct for {theme_id:?}"
        );
    }

    let blended = blend_rgba8(
        Rgba8::new(0, 0, 0, 255),
        Rgba8::new(100, 200, 255, 255),
        0.5,
    );
    assert_eq!(blended.r, 50);
    assert_eq!(blended.g, 100);
    assert_eq!(blend_rgba8(blended, blended, f32::NAN), blended);
}

#[test]
fn full_load_primitive_budget_stays_within_limits() {
    for theme_id in DawThemeId::ALL {
        let state = KeyzoneMapperUiState::new_full_load_state(theme_id);
        assert_eq!(state.zones.len(), 96);
        assert_eq!(state.visible_low_key, DEFAULT_VISIBLE_LOW_KEY);
        assert_eq!(state.visible_high_key, DEFAULT_VISIBLE_HIGH_KEY);

        let (cmds, stats) = build_keyzone_mapper_draw_commands(&state, 1280.0, 560.0);
        assert_eq!(cmds.len(), stats.total_primitives);
        assert!(
            stats.toolbar_primitives <= TOOLBAR_PRIMITIVE_BUDGET,
            "toolbar primitives exceeded: {}",
            stats.toolbar_primitives
        );
        assert!(
            stats.matrix_primitives <= MATRIX_PRIMITIVE_BUDGET,
            "matrix primitives exceeded: {}",
            stats.matrix_primitives
        );
        assert!(
            stats.keyboard_primitives <= KEYBOARD_PRIMITIVE_BUDGET,
            "keyboard primitives exceeded: {}",
            stats.keyboard_primitives
        );
        assert!(
            stats.total_primitives <= KEYZONE_MAPPER_MAX_PRIMITIVES,
            "total primitives exceeded for {theme_id:?}: {}",
            stats.total_primitives
        );
    }
}

#[test]
fn zone_resize_autofill_tune_and_filters_work() {
    let mut state = KeyzoneMapperUiState::new_demo_state(DawThemeId::Dark);
    let initial_selected = state.selected_zone_ids.clone();
    assert_eq!(initial_selected.len(), 1);

    assert!(state.apply_action(KeyzoneMapperAction::SelectZone {
        zone_id: 7,
        additive: true,
    }));
    assert_eq!(state.selected_zone_ids.len(), 2);

    let before_6 = state
        .zones
        .iter()
        .find(|z| z.zone_id == 6)
        .expect("zone 6")
        .tune_cents;
    let before_7 = state
        .zones
        .iter()
        .find(|z| z.zone_id == 7)
        .expect("zone 7")
        .tune_cents;
    assert!(state.apply_action(KeyzoneMapperAction::BatchAdjustTuneCents(12)));
    for z in &state.zones {
        if z.zone_id == 6 {
            assert_eq!(z.tune_cents, before_6 + 12);
        }
        if z.zone_id == 7 {
            assert_eq!(z.tune_cents, before_7 + 12);
        }
    }

    assert!(state.apply_action(KeyzoneMapperAction::ResizeZoneEdge {
        zone_id: 6,
        edge: ZoneEdgeHandle::LeftKey,
        target_key: 40,
        target_vel: 60,
    }));
    let z6 = state.zones.iter().find(|z| z.zone_id == 6).expect("zone 6");
    assert_eq!(z6.low_key, 40);

    assert!(state.apply_action(KeyzoneMapperAction::ResizeZoneEdge {
        zone_id: 6,
        edge: ZoneEdgeHandle::HighVelocity,
        target_key: 50,
        target_vel: 95,
    }));
    let z6 = state.zones.iter().find(|z| z.zone_id == 6).expect("zone 6");
    assert_eq!(z6.high_vel, 95);

    assert!(state.apply_action(KeyzoneMapperAction::ResizeZoneEdge {
        zone_id: 6,
        edge: ZoneEdgeHandle::RightKey,
        target_key: 10,
        target_vel: 60,
    }));
    let z6 = state.zones.iter().find(|z| z.zone_id == 6).expect("zone 6");
    assert_eq!(z6.high_key, z6.low_key);

    assert!(state.apply_action(KeyzoneMapperAction::SetZoneRootKey {
        zone_id: 6,
        root_key: 58,
    }));
    assert_eq!(
        state
            .zones
            .iter()
            .find(|z| z.zone_id == 6)
            .expect("zone 6")
            .root_key,
        58
    );

    let filled = state.auto_fill_visible_zones();
    assert!(filled > 0);
    let band0: Vec<_> = state
        .zones
        .iter()
        .filter(|z| !z.is_release_trigger && z.low_vel == 0)
        .collect();
    assert_eq!(band0.first().expect("first").low_key, state.visible_low_key);
    assert_eq!(band0.last().expect("last").high_key, state.visible_high_key);

    let before_rel_count = state.visible_zones().len();
    assert!(state.apply_action(KeyzoneMapperAction::ToggleReleaseLayer(false)));
    assert_eq!(state.visible_zones().len(), before_rel_count - 1);

    assert!(state.apply_action(KeyzoneMapperAction::FilterRoundRobinGroup(Some(0))));
    assert!(
        state
            .visible_zones()
            .iter()
            .all(|z| z.round_robin_group == 0)
    );

    assert!(state.apply_action(KeyzoneMapperAction::SelectKeyswitchGroup(Some(2))));
    assert_eq!(state.active_keyswitch_group, Some(2));
    assert!(state.keyswitch_chips[2].active);
    assert!(!state.keyswitch_chips[0].active);
}

#[test]
fn hit_testing_covers_toolbar_matrix_edges_and_piano_keyboard() {
    let state = KeyzoneMapperUiState::new_demo_state(DawThemeId::Dark);
    let width = 1280.0_f32;
    let height = 720.0_f32;
    let layout = KeyzoneMapperLayout::compute(width, height);

    let center_of = |r: Rect| (r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    let (x, y) = center_of(layout.btn_auto_fill);
    assert_eq!(
        hit_test_keyzone_mapper(&state, width, height, x, y),
        Some(KeyzoneMapperAction::AutoFillSelectedGroup)
    );

    let (x, y) = center_of(layout.btn_tune_down);
    assert_eq!(
        hit_test_keyzone_mapper(&state, width, height, x, y),
        Some(KeyzoneMapperAction::BatchAdjustTuneCents(-1))
    );

    let (x, y) = center_of(layout.btn_tune_up);
    assert_eq!(
        hit_test_keyzone_mapper(&state, width, height, x, y),
        Some(KeyzoneMapperAction::BatchAdjustTuneCents(1))
    );

    let (x, y) = center_of(layout.btn_release_layer);
    assert_eq!(
        hit_test_keyzone_mapper(&state, width, height, x, y),
        Some(KeyzoneMapperAction::ToggleReleaseLayer(false))
    );

    let zone = state.zones.iter().find(|z| z.zone_id == 6).expect("zone 6");
    let zrect = zone_to_rect(
        zone,
        state.visible_low_key,
        state.visible_high_key,
        layout.matrix,
    )
    .expect("zone rect");
    let body_hit = hit_test_zone_matrix(
        &state,
        layout.matrix,
        zrect.origin.x + zrect.size.x * 0.5,
        zrect.origin.y + zrect.size.y * 0.5,
    );
    assert_eq!(
        body_hit,
        Some(KeyzoneMapperAction::SelectZone {
            zone_id: 6,
            additive: false,
        })
    );

    let left_edge_hit = hit_test_zone_matrix(
        &state,
        layout.matrix,
        zrect.origin.x + 1.5,
        zrect.origin.y + zrect.size.y * 0.5,
    );
    assert!(matches!(
        left_edge_hit,
        Some(KeyzoneMapperAction::ResizeZoneEdge {
            zone_id: 6,
            edge: ZoneEdgeHandle::LeftKey,
            ..
        })
    ));

    let (k, v) = pointer_to_key_vel(
        21,
        108,
        layout.matrix,
        layout.matrix.origin.x,
        layout.matrix.origin.y,
    );
    assert_eq!(k, 21);
    assert_eq!(v, 127);

    let key60_rect = midi_key_to_rect(60, 21, 108, layout.keyboard).expect("key 60 rect");
    assert_eq!(
        hit_test_piano_keyboard(
            &state,
            layout.keyboard,
            key60_rect.origin.x + key60_rect.size.x * 0.5,
            key60_rect.origin.y + key60_rect.size.y * 0.5,
        ),
        Some(60)
    );
    assert!(is_black_key(61));
    assert!(!is_black_key(60));
    assert_eq!(
        hit_test_keyzone_mapper(&state, width, height, f32::NAN, 10.0),
        None
    );
}

#[test]
fn keyzone_mapper_offscreen_render_dark_and_light_two_viewports() {
    let out_dir = std::env::var_os("UNBOUND_KEYZONE_MAPPER_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [("1280x800", 1280u32, 800u32), ("1024x720", 1024u32, 720u32)];

    for (vp_slug, width, height) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_id, theme_slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = KeyzoneMapperUiState::new_demo_state(theme_id);
            let app = KeyzoneMapperHarnessApp::new(state, width as f32, height as f32);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_id.theme_kind());
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_KEYZONE_MAPPER_ROOT)
                    .is_some()
            );
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_KEYZONE_MAPPER_CANVAS)
                    .is_some()
            );
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!("keyzone-mapper-{vp_slug}-{theme_slug}.png"));
                img.save_png(&png_path).expect("save keyzone mapper png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
