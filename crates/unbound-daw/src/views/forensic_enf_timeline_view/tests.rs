use crate::views::forensic_enf_timeline_view::copy::copy_by_key;
use crate::views::forensic_enf_timeline_view::{
    EnfAnomalyPinVm, EnfTimelinePointVm, FORENSIC_ENF_MAX_VISIBLE_POINTS,
    FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET, ForensicEnfTimelineAction, ForensicEnfTimelineState,
    UI_COPY_CATALOG, build_forensic_enf_timeline_commands, reduce_forensic_enf_timeline_action,
};
use crate::views::studio_theme::DawThemeId;

fn sample_full_load_state() -> ForensicEnfTimelineState {
    let mut points = Vec::with_capacity(FORENSIC_ENF_MAX_VISIBLE_POINTS);
    let mut idx = 0_usize;
    while idx < FORENSIC_ENF_MAX_VISIBLE_POINTS {
        let phase = idx as f32 * 0.14;
        let reference = phase.sin() * 24.0;
        let has_anomaly = idx % 8 == 4;
        let extracted = if has_anomaly {
            reference + 18.0
        } else {
            reference + phase.cos() * 1.2
        };
        points.push(EnfTimelinePointVm {
            time_sec: idx as f32 * 0.5,
            extracted_offset_mhz: extracted,
            reference_offset_mhz: reference,
            snr_db: 22.0 + (phase * 0.5).cos() * 6.0,
            has_anomaly,
        });
        idx += 1;
    }

    let mut anomaly_pins = Vec::with_capacity(16);
    let mut pin_idx = 0_usize;
    while pin_idx < 16 {
        let frame_index = (pin_idx * 8 + 4) as u32;
        anomaly_pins.push(EnfAnomalyPinVm {
            frame_index,
            norm_x: frame_index as f32 / (FORENSIC_ENF_MAX_VISIBLE_POINTS - 1) as f32,
            kind_label_zh: String::from("频率阶跃"),
            severity_0_100: (40 + pin_idx * 3).min(100) as u8,
            selected: pin_idx == 0,
        });
        pin_idx += 1;
    }

    ForensicEnfTimelineState {
        exhibit_label: String::from("检材甲号 · 会议室现场录音"),
        grid_standard_label_zh: String::from(copy_by_key("grid_50_label")),
        verdict_label_zh: String::from(copy_by_key("verdict_tampered")),
        verdict_tampered: true,
        ncc_score: 0.72,
        mean_snr_db: 21.8,
        audition_mode_index: 1,
        selected_pin_index: Some(0),
        points,
        anomaly_pins,
    }
}

fn contains_ident(source: &str, needle: &str) -> bool {
    let bytes = source.as_bytes();
    let target = needle.as_bytes();
    if target.is_empty() || bytes.len() < target.len() {
        return false;
    }
    let mut pos = 0;
    while pos + target.len() <= bytes.len() {
        if &bytes[pos..pos + target.len()] == target {
            let left_ok = if pos == 0 {
                true
            } else {
                let b = bytes[pos - 1];
                !(b.is_ascii_alphanumeric() || b == b'_')
            };
            let right_pos = pos + target.len();
            let right_ok = if right_pos == bytes.len() {
                true
            } else {
                let b = bytes[right_pos];
                !(b.is_ascii_alphanumeric() || b == b'_')
            };
            if left_ok && right_ok {
                return true;
            }
        }
        pos += 1;
    }
    false
}

#[test]
fn four_themes_render_all_valid() {
    let state = sample_full_load_state();
    let mut counts = Vec::new();
    for theme_id in DawThemeId::ALL {
        let (cmds, stats) = build_forensic_enf_timeline_commands(&state, theme_id, 1280.0, 640.0);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), stats.primitive_count);
        assert!(stats.within_budget);
        counts.push(stats.primitive_count);
    }
    assert!(counts.iter().all(|count| *count == counts[0]));
}

#[test]
fn full_load_128_points_16_pins_within_budget() {
    let state = sample_full_load_state();
    let (cmds, stats) =
        build_forensic_enf_timeline_commands(&state, DawThemeId::Dark, 1440.0, 720.0);
    assert_eq!(stats.rendered_points, 128);
    assert_eq!(stats.rendered_pins, 16);
    assert!(stats.primitive_count <= FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET);
    assert!(stats.within_budget);
    assert_eq!(cmds.len(), stats.primitive_count);
}

#[test]
fn degenerate_viewport_safe() {
    let state = sample_full_load_state();
    let viewports = [
        (0.0, 0.0),
        (-320.0, 400.0),
        (800.0, -20.0),
        (f32::NAN, 400.0),
        (800.0, f32::INFINITY),
    ];
    for (w, h) in viewports {
        let (cmds, stats) = build_forensic_enf_timeline_commands(&state, DawThemeId::Light, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn empty_state_renders_cleanly() {
    let state = ForensicEnfTimelineState::default();
    let (cmds, stats) =
        build_forensic_enf_timeline_commands(&state, DawThemeId::WarmAnalog, 1024.0, 560.0);
    assert!(!cmds.is_empty());
    assert_eq!(stats.rendered_points, 0);
    assert_eq!(stats.rendered_pins, 0);
    assert!(stats.within_budget);
}

#[test]
fn action_reducer_deterministic() {
    let mut state = sample_full_load_state();
    reduce_forensic_enf_timeline_action(&mut state, ForensicEnfTimelineAction::SelectAnomalyPin(3));
    assert_eq!(state.selected_pin_index, Some(3));
    assert!(state.anomaly_pins[3].selected);
    assert!(!state.anomaly_pins[0].selected);

    reduce_forensic_enf_timeline_action(
        &mut state,
        ForensicEnfTimelineAction::SwitchAuditionMode(9),
    );
    assert_eq!(state.audition_mode_index, 2);

    reduce_forensic_enf_timeline_action(&mut state, ForensicEnfTimelineAction::ToggleGridStandard);
    assert_eq!(state.grid_standard_label_zh, copy_by_key("grid_60_label"));
    reduce_forensic_enf_timeline_action(&mut state, ForensicEnfTimelineAction::ToggleGridStandard);
    assert_eq!(state.grid_standard_label_zh, copy_by_key("grid_50_label"));

    reduce_forensic_enf_timeline_action(&mut state, ForensicEnfTimelineAction::RequestReanalyze);
    assert!(state.verdict_tampered);
    assert_eq!(state.verdict_label_zh, copy_by_key("verdict_tampered"));

    state.anomaly_pins.clear();
    for point in &mut state.points {
        point.has_anomaly = false;
    }
    state.ncc_score = 0.96;
    state.mean_snr_db = 24.0;
    reduce_forensic_enf_timeline_action(&mut state, ForensicEnfTimelineAction::RequestReanalyze);
    assert!(!state.verdict_tampered);
    assert_eq!(state.verdict_label_zh, copy_by_key("verdict_authentic"));
}

#[test]
fn ui_copy_catalog_zh_completeness() {
    let forbidden_abbr = ["ENF", "NCC", "Hz", "dB", "mHz"];
    assert_eq!(UI_COPY_CATALOG.len(), 13);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        for abbr in forbidden_abbr {
            assert!(!value.contains(abbr));
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let files = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("state.rs", include_str!("state.rs")),
        ("render.rs", include_str!("render.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let rgba_literal = concat!("Draw2dColor", "::Rgba");
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimp", "lemented!"),
    ];
    let reserved_gen = concat!("g", "en");

    for (name, content) in files {
        assert!(!content.contains(slash_comment), "{name}");
        assert!(!content.contains(block_comment), "{name}");
        assert!(!content.contains(rgba_literal), "{name}");
        for tok in forbidden_tokens {
            assert!(!content.contains(tok), "{name}: {tok}");
        }
        assert!(!contains_ident(content, reserved_gen), "{name}");
    }
}
