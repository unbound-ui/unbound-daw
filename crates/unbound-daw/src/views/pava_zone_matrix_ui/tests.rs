use std::fs;
use std::path::Path;

use crate::views::studio_theme::DawThemeId;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_PHASE_ALL_CLEAR, COPY_PHASE_EVACUATE, COPY_PRIORITY_BGM, COPY_PRIORITY_FIREMAN,
    COPY_SOURCE_FIREMAN_MIC, COPY_SOURCE_IDLE, COPY_STATUS_FAILOVER, COPY_STATUS_FAULT,
    COPY_STATUS_NOMINAL, UI_COPY_CATALOG, copy_for_key,
};
use super::render::{PAVA_ZONE_MATRIX_DRAW2D_BUDGET, build_pava_zone_matrix_commands};
use super::state::{
    PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES, PavaZoneCardVm, PavaZoneMatrixAction, PavaZoneMatrixState,
    default_pava_zone_matrix_state, reduce_pava_zone_matrix_action,
};

fn build_full_load_state(zone_count: usize) -> PavaZoneMatrixState {
    let mut zones = Vec::with_capacity(zone_count);
    for idx in 0..zone_count {
        let fault_detected = idx % 5 == 0;
        let failover_engaged = idx % 3 == 0 && !fault_detected;
        let emergency_active = idx % 4 == 0;
        let line_status_zh = if fault_detected {
            COPY_STATUS_FAULT
        } else if failover_engaged {
            COPY_STATUS_FAILOVER
        } else {
            COPY_STATUS_NOMINAL
        };
        zones.push(PavaZoneCardVm {
            zone_id: format!("分区{}", idx + 1),
            zone_name: format!("航站楼大厅分区 {}", idx + 1),
            active_source_label_zh: if emergency_active {
                COPY_SOURCE_FIREMAN_MIC.to_string()
            } else {
                COPY_SOURCE_IDLE.to_string()
            },
            priority_badge_zh: if emergency_active {
                COPY_PRIORITY_FIREMAN.to_string()
            } else {
                COPY_PRIORITY_BGM.to_string()
            },
            line_status_zh: line_status_zh.to_string(),
            emergency_active,
            failover_engaged,
            fault_detected,
            muted: idx % 2 == 1 && !emergency_active,
        });
    }
    let mut state = PavaZoneMatrixState {
        facility_name: "一号航站楼应急广播中心".to_string(),
        phase_label_zh: COPY_PHASE_EVACUATE.to_string(),
        emergency_banner_active: true,
        faulted_zone_count: 0,
        failover_zone_count: 0,
        fireman_override_engaged: true,
        selected_zone_index: Some(0),
        zones,
    };
    state.recompute_counters();
    state
}

#[test]
fn all_four_themes_render_within_budget() {
    let state = build_full_load_state(PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES);
    let mut first_root_fill = None;
    let mut saw_distinct_fill = false;

    for theme_id in DawThemeId::ALL {
        let (commands, stats) = build_pava_zone_matrix_commands(&state, theme_id, 1280.0, 760.0);
        assert!(!commands.is_empty());
        assert_eq!(stats.primitive_count, commands.len());
        assert_eq!(stats.rendered_zones, PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES);
        assert!(stats.primitive_count <= PAVA_ZONE_MATRIX_DRAW2D_BUDGET);
        assert!(stats.within_budget);

        if let Some(Draw2dCommand::Rect { fill, .. }) = commands.first() {
            if let Some(prev) = first_root_fill {
                if *fill != prev {
                    saw_distinct_fill = true;
                }
            } else {
                first_root_fill = Some(*fill);
            }
        }

        for cmd in &commands {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. }
                | Draw2dCommand::Circle { fill, stroke, .. } => {
                    if let Draw2dColor::Token(token) = fill {
                        assert_eq!(token.raw(), Token::NONE.raw());
                    }
                    if let Draw2dColor::Token(token) = stroke {
                        assert_eq!(token.raw(), Token::NONE.raw());
                    }
                }
                _ => {}
            }
        }
    }
    assert!(saw_distinct_fill);
}

#[test]
fn renders_at_most_sixteen_visible_zones() {
    let state = build_full_load_state(24);
    let (commands, stats) =
        build_pava_zone_matrix_commands(&state, DawThemeId::Dark, 1440.0, 900.0);
    assert_eq!(stats.rendered_zones, PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES);
    assert_eq!(stats.primitive_count, commands.len());
    assert!(stats.within_budget);
}

#[test]
fn degenerate_viewport_returns_empty_safely() {
    let state = default_pava_zone_matrix_state("测试场馆");
    for (w, h) in [
        (0.0, 0.0),
        (-100.0, 500.0),
        (500.0, -50.0),
        (f32::NAN, 720.0),
        (1280.0, f32::INFINITY),
    ] {
        let (commands, stats) = build_pava_zone_matrix_commands(&state, DawThemeId::Light, w, h);
        assert!(commands.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(stats.rendered_zones, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn action_reducer_handles_override_all_clear_and_mute() {
    let mut state = default_pava_zone_matrix_state("枢纽站");
    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::SelectZone(2));
    assert_eq!(state.selected_zone_index, Some(2));

    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::SelectZone(99));
    assert_eq!(state.selected_zone_index, Some(2));

    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::ToggleZoneMute(1));
    assert!(state.zones[1].muted);

    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::EngageFiremanOverride);
    assert!(state.fireman_override_engaged);
    assert!(state.emergency_banner_active);
    assert_eq!(state.phase_label_zh, COPY_PHASE_EVACUATE);
    assert!(state.zones.iter().all(|z| z.emergency_active && !z.muted));

    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::ToggleZoneMute(1));
    assert!(!state.zones[1].muted);

    reduce_pava_zone_matrix_action(&mut state, PavaZoneMatrixAction::TriggerAllClear);
    assert!(!state.fireman_override_engaged);
    assert!(!state.emergency_banner_active);
    assert_eq!(state.phase_label_zh, COPY_PHASE_ALL_CLEAR);
    assert!(state.zones.iter().all(|z| !z.emergency_active));
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_without_ascii_letters() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        assert_eq!(copy_for_key(key), value);
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
    assert_eq!(copy_for_key("nonexistent_key"), "");
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("pava_zone_matrix_ui");
    let forbidden_tokens = [
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimpl", "emented!("),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
    ];
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                continue;
            }
            let content = fs::read_to_string(&path);
            assert!(content.is_ok());
            if let Ok(text) = content {
                for token in forbidden_tokens {
                    assert!(!text.contains(token), "检测到违禁词元: {token}");
                }
                for word in text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
                    assert_ne!(word, concat!("g", "en"));
                }
            }
        }
    }
}
