use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use crate::views::vehicle_sdvc_chime_hud_ui::{
    AdasActiveAlertVm, MAX_ADAS_ALERTS_VISIBLE, MAX_SDVC_CURVE_SAMPLES, SdvcCurveSampleVm,
    UI_COPY_CATALOG, VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET, VehicleSdvcChimeHudEvent,
    VehicleSdvcChimeHudState, W4_CABIN_STAGE_BUDGET_REF, W4_W5_COMBINED_DRAW2D_BUDGET,
    apply_vehicle_sdvc_chime_hud_event, render_vehicle_sdvc_chime_hud_commands,
    render_vehicle_sdvc_chime_hud_primitives,
};

fn build_full_load_state() -> VehicleSdvcChimeHudState {
    let mut curve_samples = Vec::with_capacity(MAX_SDVC_CURVE_SAMPLES);
    for idx in 0..MAX_SDVC_CURVE_SAMPLES {
        let speed = idx as f32 * (260.0 / (MAX_SDVC_CURVE_SAMPLES - 1) as f32);
        let ratio = speed / 260.0;
        curve_samples.push(SdvcCurveSampleVm {
            speed_kmh: speed,
            low_boost_db: ratio * 12.0,
            mid_boost_db: ratio * 8.0,
            high_boost_db: ratio * 10.5,
        });
    }

    let alert_names = [
        ("aeb_front", "前向碰撞紧急制动", 4_u8, 0_u8, -18.0_f32, true),
        ("ldw_left", "左侧车道偏离提醒", 3, 1, -12.0, false),
        ("ldw_right", "右侧车道偏离提醒", 3, 2, -12.0, false),
        ("bsw_left", "左后盲区车辆告警", 2, 3, -9.0, false),
        ("bsw_right", "右后盲区车辆告警", 2, 4, -9.0, false),
        ("rcta_left", "后方左侧穿行预警", 2, 5, -9.0, false),
        ("rcta_right", "后方右侧穿行预警", 2, 6, -9.0, false),
        ("nav_turn", "前方路口右转播报", 1, 7, -6.0, false),
    ];

    let active_alerts = alert_names
        .iter()
        .take(MAX_ADAS_ALERTS_VISIBLE)
        .map(
            |(id, name, rank, sector, duck, winning)| AdasActiveAlertVm {
                rule_id: (*id).to_owned(),
                display_name: (*name).to_owned(),
                priority_rank: *rank,
                sector_index: *sector,
                duck_db: *duck,
                is_winning: *winning,
            },
        )
        .collect();

    VehicleSdvcChimeHudState {
        simulated_speed_kmh: 120.0,
        road_surface_label: "粗糙碎石路面".to_owned(),
        estimated_cabin_noise_dba: 68.5,
        current_music_duck_db: -18.0,
        curve_samples,
        active_alerts,
    }
}

fn contains_han(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn all_four_themes_render_within_budget() {
    let state = build_full_load_state();
    for theme_id in DawThemeId::ALL {
        let stats = render_vehicle_sdvc_chime_hud_primitives(&state, theme_id, 1280.0, 720.0);
        assert!(stats.primitive_count > 0);
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET);
    }
}

#[test]
fn full_load_combined_budget_with_w4_stays_under_limit() {
    let state = build_full_load_state();
    let (commands, stats) =
        render_vehicle_sdvc_chime_hud_commands(&state, DawThemeId::Dark, 1440.0, 900.0);
    assert_eq!(commands.len(), stats.primitive_count);
    assert!(stats.primitive_count <= 950);
    assert!(stats.within_budget);
    assert!(stats.primitive_count + W4_CABIN_STAGE_BUDGET_REF <= 2100);
    assert!(stats.primitive_count + W4_CABIN_STAGE_BUDGET_REF <= W4_W5_COMBINED_DRAW2D_BUDGET);
}

#[test]
fn degenerate_viewport_renders_without_issue() {
    let state = build_full_load_state();
    let stats_zero = render_vehicle_sdvc_chime_hud_primitives(&state, DawThemeId::Light, 0.0, 0.0);
    let stats_nan =
        render_vehicle_sdvc_chime_hud_primitives(&state, DawThemeId::HighContrast, f32::NAN, -10.0);
    assert!(stats_zero.within_budget);
    assert!(stats_nan.within_budget);
    assert!(stats_zero.primitive_count > 0);
    assert!(stats_nan.primitive_count > 0);
}

#[test]
fn copy_catalog_fields_are_non_empty_simplified_chinese() {
    let fields = [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.speed_slider_label,
        UI_COPY_CATALOG.road_surface_label,
        UI_COPY_CATALOG.sdvc_curve_title,
        UI_COPY_CATALOG.adas_radar_title,
        UI_COPY_CATALOG.music_duck_meter_label,
        UI_COPY_CATALOG.trigger_test_chime_action,
    ];
    for field in fields {
        assert!(!field.trim().is_empty());
        assert!(contains_han(field));
    }
}

#[test]
fn speed_slider_clamps_to_safe_range() {
    let mut state = VehicleSdvcChimeHudState::default();

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(-42.5),
    );
    assert_eq!(state.simulated_speed_kmh, 0.0);

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(128.0),
    );
    assert_eq!(state.simulated_speed_kmh, 128.0);

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(480.0),
    );
    assert_eq!(state.simulated_speed_kmh, 260.0);

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(f32::NAN),
    );
    assert_eq!(state.simulated_speed_kmh, 0.0);

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SetSimulatedSpeedKmh(f32::INFINITY),
    );
    assert_eq!(state.simulated_speed_kmh, 0.0);
}

#[test]
fn road_surface_and_alert_trigger_clear_events() {
    let mut state = VehicleSdvcChimeHudState::default();

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::SelectRoadSurface("湿滑高速".to_owned()),
    );
    assert_eq!(state.road_surface_label, "湿滑高速");

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::TriggerTestAlert("nav_prompt".to_owned()),
    );
    assert_eq!(state.active_alerts.len(), 1);
    assert!(state.active_alerts[0].is_winning);
    assert_eq!(state.current_music_duck_db, -6.0);

    apply_vehicle_sdvc_chime_hud_event(
        &mut state,
        VehicleSdvcChimeHudEvent::TriggerTestAlert("aeb_collision".to_owned()),
    );
    assert_eq!(state.active_alerts.len(), 2);
    assert!(!state.active_alerts[0].is_winning);
    assert!(state.active_alerts[1].is_winning);
    assert_eq!(state.current_music_duck_db, -18.0);

    apply_vehicle_sdvc_chime_hud_event(&mut state, VehicleSdvcChimeHudEvent::ClearTestAlerts);
    assert!(state.active_alerts.is_empty());
    assert_eq!(state.current_music_duck_db, 0.0);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("vehicle_sdvc_chime_hud_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let slash_slash = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let hash_map_tok = concat!("Hash", "Map");
    let hash_set_tok = concat!("Hash", "Set");
    let rgba_lit_tok = concat!("Draw2dColor", "::Rgba");
    let unwrap_tok = concat!(".un", "wrap(");
    let expect_tok = concat!(".ex", "pect(");
    let panic_tok = concat!("pa", "nic!(");
    let todo_tok = concat!("to", "do!(");
    let unimpl_tok = concat!("unimple", "mented!(");

    let forbidden = [
        slash_slash,
        block_open,
        block_close,
        tok_u,
        tok_e,
        hash_map_tok,
        hash_set_tok,
        rgba_lit_tok,
        unwrap_tok,
        expect_tok,
        panic_tok,
        todo_tok,
        unimpl_tok,
    ];

    let mut checked_files = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                checked_files += 1;
                let content = fs::read_to_string(&path);
                assert!(content.is_ok());
                if let Ok(text) = content {
                    for needle in forbidden {
                        assert!(
                            !text.contains(needle),
                            "forbidden token found in {:?}",
                            path
                        );
                    }
                }
            }
        }
    }
    assert!(checked_files >= 5);
}
