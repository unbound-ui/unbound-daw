use crate::views::rf_fleet_monitor_ui::copy::{
    COPY_OVERLOAD_BADGE, COPY_PILOT_LOST_BADGE, COPY_SQUELCH_MUTED_BADGE, UI_COPY_CATALOG,
    copy_text,
};
use crate::views::rf_fleet_monitor_ui::render::render_rf_fleet_monitor_scene;
use crate::views::rf_fleet_monitor_ui::state::{
    Draw2dScene, FleetSlotCardVm, RF_COMBINED_UI_MAX_PRIMITIVES, RF_FLEET_UI_MAX_PRIMITIVES,
    RF_SPECTRUM_UI_BUDGET_REF, RfFleetMonitorViewModel,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::widgets::Draw2dCommand;

fn sample_full_load_vm(card_count: usize) -> RfFleetMonitorViewModel {
    let mut cards = Vec::with_capacity(card_count);
    for idx in 0..card_count {
        cards.push(FleetSlotCardVm {
            slot_id: format!("RX-{idx:02}"),
            performer_name: format!("歌手-{idx:02}"),
            freq_khz: 520_000 + (idx as u32) * 350,
            rssi_a_norm: 0.2 + (idx as f32 * 0.025) % 0.8,
            rssi_b_norm: 0.3 + (idx as f32 * 0.031) % 0.7,
            audio_peak_norm: 0.15 + (idx as f32 * 0.04) % 0.85,
            battery_percent: ((idx * 7) % 101) as u8,
            squelch_muted: true,
            pilot_lost: true,
            rf_overload: true,
            critical_alert: true,
        });
    }
    RfFleetMonitorViewModel {
        venue_name: "主舞台一号馆".to_string(),
        available_spares: 6,
        critical_count: 3,
        warning_count: 5,
        cards,
        selected_slot_id: Some("RX-00".to_string()),
    }
}

fn all_themes() -> [DawThemeId; 4] {
    [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ]
}

#[test]
fn fleet_ui_primitive_budget_and_combined_cap() {
    let vm = sample_full_load_vm(32);
    for theme_id in all_themes() {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats = render_rf_fleet_monitor_scene(&mut scene, 1440.0, 900.0, theme_id, tokens, &vm);
        assert_eq!(stats.rendered_cards, 32);
        assert_eq!(stats.primitive_count, scene.len());
        assert!(stats.primitive_count <= RF_FLEET_UI_MAX_PRIMITIVES);
        assert!(stats.within_budget);
        let combined = stats.primitive_count + RF_SPECTRUM_UI_BUDGET_REF;
        assert!(combined <= 2100);
        assert!(combined <= RF_COMBINED_UI_MAX_PRIMITIVES);
    }
}

#[test]
fn fleet_ui_four_themes_distinct_colors() {
    let vm = sample_full_load_vm(4);
    let mut scenes = Vec::new();
    for theme_id in all_themes() {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats = render_rf_fleet_monitor_scene(&mut scene, 1280.0, 720.0, theme_id, tokens, &vm);
        assert!(stats.within_budget);
        scenes.push(scene);
    }
    for i in 0..scenes.len() {
        for j in (i + 1)..scenes.len() {
            assert_ne!(scenes[i].commands(), scenes[j].commands());
        }
    }
}

#[test]
fn fleet_ui_copy_catalog_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 13);
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert_eq!(copy_text(key), value);
    }
}

#[test]
fn fleet_ui_handles_nan_inf_and_empty_cards() {
    let vm = RfFleetMonitorViewModel {
        venue_name: String::new(),
        available_spares: 0,
        critical_count: 0,
        warning_count: 0,
        cards: vec![FleetSlotCardVm {
            slot_id: "RX-01".to_string(),
            performer_name: "测试".to_string(),
            freq_khz: 500_000,
            rssi_a_norm: f32::NAN,
            rssi_b_norm: f32::INFINITY,
            audio_peak_norm: f32::NEG_INFINITY,
            battery_percent: 255,
            squelch_muted: false,
            pilot_lost: false,
            rf_overload: false,
            critical_alert: false,
        }],
        selected_slot_id: None,
    };
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut scene = Draw2dScene::new();
    let stats = render_rf_fleet_monitor_scene(
        &mut scene,
        f32::NAN,
        f32::NEG_INFINITY,
        DawThemeId::Dark,
        tokens,
        &vm,
    );
    assert!(stats.within_budget);
    assert_eq!(stats.rendered_cards, 1);
    for cmd in scene.commands() {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite());
                assert!(rect.size.y.is_finite());
            }
            _ => {}
        }
    }
}

#[test]
fn fleet_ui_renders_alert_badges_and_selection() {
    let vm = sample_full_load_vm(2);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut scene = Draw2dScene::new();
    let stats =
        render_rf_fleet_monitor_scene(&mut scene, 1280.0, 720.0, DawThemeId::Dark, tokens, &vm);
    assert!(stats.within_budget);

    let mut saw_squelch = false;
    let mut saw_pilot = false;
    let mut saw_overload = false;
    for cmd in scene.commands() {
        if let Draw2dCommand::Text { text, .. } = cmd {
            if text == COPY_SQUELCH_MUTED_BADGE {
                saw_squelch = true;
            }
            if text == COPY_PILOT_LOST_BADGE {
                saw_pilot = true;
            }
            if text == COPY_OVERLOAD_BADGE {
                saw_overload = true;
            }
        }
    }
    assert!(saw_squelch);
    assert!(saw_pilot);
    assert!(saw_overload);
}

#[test]
fn fleet_ui_caps_over_32_cards_within_budget() {
    let vm = sample_full_load_vm(64);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::HighContrast);
    let mut scene = Draw2dScene::new();
    let stats = render_rf_fleet_monitor_scene(
        &mut scene,
        1440.0,
        900.0,
        DawThemeId::HighContrast,
        tokens,
        &vm,
    );
    assert_eq!(stats.rendered_cards, 32);
    assert!(stats.primitive_count <= RF_FLEET_UI_MAX_PRIMITIVES);
    assert!(stats.within_budget);
}

#[test]
fn source_hygiene_guard() {
    let dir_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("rf_fleet_monitor_ui");
    let entries = std::fs::read_dir(&dir_path);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };

    let pat_01 = concat!("/", "/");
    let pat_02 = concat!("/", "*");
    let pat_03 = concat!("uns", "afe");
    let pat_04 = concat!("ext", "ern");
    let pat_05 = concat!("Hash", "Map");
    let pat_06 = concat!("Hash", "Set");
    let pat_07 = concat!("Draw2dColor::", "Rgba");
    let pat_08 = concat!(".unw", "rap(");
    let pat_09 = concat!(".exp", "ect(");
    let pat_10 = concat!("pan", "ic!(");
    let pat_11 = concat!("to", "do!(");
    let pat_12 = concat!("unimple", "mented!(");

    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(pat_01));
        assert!(!content.contains(pat_02));
        assert!(!content.contains(pat_03));
        assert!(!content.contains(pat_04));
        assert!(!content.contains(pat_05));
        assert!(!content.contains(pat_06));
        assert!(!content.contains(pat_07));
        assert!(!content.contains(pat_08));
        assert!(!content.contains(pat_09));
        assert!(!content.contains(pat_10));
        assert!(!content.contains(pat_11));
        assert!(!content.contains(pat_12));
    }
}
