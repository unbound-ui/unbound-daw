use crate::views::rf_fleet_monitor_ui::copy::{UI_COPY_CATALOG, lookup_copy};
use crate::views::rf_fleet_monitor_ui::render::{
    Draw2dScene, RF_COMBINED_UI_MAX_PRIMITIVES, RF_FLEET_UI_MAX_PRIMITIVES,
    render_rf_fleet_monitor_scene,
};
use crate::views::rf_fleet_monitor_ui::state::{FleetSlotCardVm, RfFleetMonitorViewModel};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

const RF_SPECTRUM_W4_CAP: usize = 1150;

fn sample_full_fleet_vm(count: usize) -> RfFleetMonitorViewModel {
    let mut cards = Vec::with_capacity(count);
    let mut index = 0usize;
    while index < count {
        cards.push(FleetSlotCardVm {
            slot_id: format!("通道-{:02}", index + 1),
            performer_name: format!("歌手{}", index + 1),
            freq_khz: 518_000 + (index as u32) * 350,
            rssi_a_norm: 0.25 + ((index % 7) as f32) * 0.1,
            rssi_b_norm: 0.30 + ((index % 6) as f32) * 0.1,
            audio_peak_norm: 0.40 + ((index % 6) as f32) * 0.1,
            battery_percent: ((index * 13) % 101) as u8,
            squelch_muted: index % 5 == 0,
            pilot_lost: index % 7 == 0,
            rf_overload: index % 11 == 0,
            critical_alert: index % 7 == 0 || index % 11 == 0,
        });
        index += 1;
    }
    RfFleetMonitorViewModel {
        venue_name: String::from("主体育场舞台"),
        available_spares: 6,
        critical_count: 5,
        warning_count: 7,
        cards,
        selected_slot_id: Some(String::from("通道-02")),
    }
}

fn color_is_rgba(color: &Draw2dColor) -> bool {
    format!("{color:?}").contains("Rgba")
}

#[test]
fn fleet_ui_primitive_budget_and_combined_cap() {
    let vm = sample_full_fleet_vm(32);
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats = render_rf_fleet_monitor_scene(&mut scene, 1440.0, 900.0, theme_id, tokens, &vm);
        assert!(stats.within_budget);
        assert_eq!(stats.rendered_cards, 32);
        assert!(stats.primitive_count <= RF_FLEET_UI_MAX_PRIMITIVES);
        assert!(stats.primitive_count + RF_SPECTRUM_W4_CAP <= 2100);
        assert!(stats.primitive_count + RF_SPECTRUM_W4_CAP <= RF_COMBINED_UI_MAX_PRIMITIVES);
        for cmd in &scene {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    assert!(!color_is_rgba(fill));
                    assert!(!color_is_rgba(stroke));
                }
                Draw2dCommand::Text { color, .. } => {
                    assert!(!color_is_rgba(color));
                }
                Draw2dCommand::Line { color, .. } => {
                    assert!(!color_is_rgba(color));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn empty_and_non_finite_inputs_stay_safe() {
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut vm = RfFleetMonitorViewModel::default();
    let mut zero_scene = Draw2dScene::new();
    let zero_stats = render_rf_fleet_monitor_scene(
        &mut zero_scene,
        f32::NAN,
        -10.0,
        DawThemeId::Dark,
        tokens,
        &vm,
    );
    assert_eq!(zero_stats.primitive_count, 0);
    assert_eq!(zero_stats.rendered_cards, 0);
    assert!(zero_stats.within_budget);

    vm.cards.push(FleetSlotCardVm {
        slot_id: String::from("通道-01"),
        performer_name: String::from("主唱"),
        freq_khz: 520_000,
        rssi_a_norm: f32::NAN,
        rssi_b_norm: f32::INFINITY,
        audio_peak_norm: f32::NEG_INFINITY,
        battery_percent: 255,
        squelch_muted: false,
        pilot_lost: false,
        rf_overload: false,
        critical_alert: false,
    });
    let mut scene = Draw2dScene::new();
    let stats =
        render_rf_fleet_monitor_scene(&mut scene, 1280.0, 720.0, DawThemeId::Light, tokens, &vm);
    assert!(stats.within_budget);
    assert_eq!(stats.rendered_cards, 1);
    let has_token_none = scene.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
            matches!(stroke, Draw2dColor::Token(token) if *token == Token::NONE)
        }
        _ => false,
    });
    assert!(has_token_none);
}

#[test]
fn ui_copy_catalog_is_complete_and_simplified_chinese() {
    let required_keys = [
        "panel_title",
        "antenna_a_label",
        "antenna_b_label",
        "audio_peak_label",
        "battery_label",
        "squelch_muted_badge",
        "pilot_lost_badge",
        "overload_badge",
        "action_deploy_backup",
        "action_export_cue",
        "spare_pool_label",
        "alert_normal",
        "alert_critical",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), required_keys.len());
    for key in required_keys {
        let value = lookup_copy(key);
        assert!(!value.is_empty());
        assert!(value.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn source_hygiene_guard() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    let banned = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("un", "implemented!("),
        concat!("Draw2dColor::", "Rgba"),
    ];
    for source in sources {
        for needle in banned {
            assert!(!source.contains(needle));
        }
    }
}
