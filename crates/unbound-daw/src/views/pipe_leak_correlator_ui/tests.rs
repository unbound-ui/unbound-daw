use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::pipe_leak_correlator_ui::{
    PIPE_CORRELATOR_MAX_DRAW_COMMANDS, PipeCorrelatorTab, PipeCorrelatorViewport,
    PipeLeakCorrelatorViewState, PipeSegmentBarVm, UI_COPY_CATALOG, copy_text,
    render_pipe_leak_correlator_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_sample_state(curve_len: usize, segment_count: usize) -> PipeLeakCorrelatorViewState {
    let peak_idx = (curve_len * 3) / 5;
    let mut curve = Vec::with_capacity(curve_len);
    for idx in 0..curve_len {
        let dist = (idx as f32 - peak_idx as f32).abs();
        let main_lobe = (-dist * dist / 9.5).exp();
        let side_ripple = 0.14 * (idx as f32 * 0.72).sin().abs();
        let val = (main_lobe * 0.92 + side_ripple * (1.0 - main_lobe)).clamp(0.04, 1.0);
        curve.push(val);
    }

    let materials = ["球墨铸铁", "无缝钢管", "高密度聚乙烯", "预应力混凝土"];
    let speeds = [1180.0_f32, 1340.0_f32, 420.0_f32, 980.0_f32];
    let mut segments = Vec::with_capacity(segment_count);
    let ratio = if segment_count > 0 {
        1.0 / segment_count as f32
    } else {
        1.0
    };
    for idx in 0..segment_count {
        segments.push(PipeSegmentBarVm {
            segment_id: (idx + 1) as u16,
            label_zh: format!("管段{}", idx + 1),
            material_label_zh: String::from(materials[idx % materials.len()]),
            length_ratio: ratio,
            effective_speed_m_s: speeds[idx % speeds.len()],
        });
    }

    PipeLeakCorrelatorViewState {
        corridor_name_zh: String::from("华东引水干线东段"),
        active_tab: PipeCorrelatorTab::CorrelationCurve,
        span_length_m: 1200.0,
        measured_tdoa_ms: 184.5,
        effective_wave_speed_m_s: 1126.4,
        leak_distance_m: 703.8,
        uncertainty_half_width_m: 4.65,
        peak_coherence: 0.892,
        peak_to_sidelobe_db: 14.6,
        leak_alert_active: true,
        correlation_curve_norm: curve,
        peak_bin_index: peak_idx,
        segments,
    }
}

fn is_token_only(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn command_uses_only_tokens(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::RoundedRect { fill, stroke, .. } => {
            is_token_only(fill) && is_token_only(stroke)
        }
        Draw2dCommand::Circle { fill, stroke, .. } => is_token_only(fill) && is_token_only(stroke),
        Draw2dCommand::Line { color, .. } => is_token_only(color),
        Draw2dCommand::Polyline { color, .. } => is_token_only(color),
        Draw2dCommand::Text { color, .. } => is_token_only(color),
        _ => true,
    }
}

#[test]
fn four_themes_render_parity() {
    let state = build_sample_state(65, 6);
    let viewport = PipeCorrelatorViewport::default();
    let mut expected_count: Option<usize> = None;

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_pipe_leak_correlator_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        match expected_count {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => expected_count = Some(stats.total_commands),
        }
    }

    let mut map_state = state;
    map_state.active_tab = PipeCorrelatorTab::PipelineSegmentMap;
    let mut map_count: Option<usize> = None;
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_pipe_leak_correlator_view(&map_state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        match map_count {
            Some(prev) => assert_eq!(prev, stats.total_commands),
            None => map_count = Some(stats.total_commands),
        }
    }
}

#[test]
fn max_correlator_and_segments_budget_cap() {
    let state = build_sample_state(65, 16);
    let viewport = PipeCorrelatorViewport::default();
    let (cmds, stats) = render_pipe_leak_correlator_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert!(cmds.len() <= PIPE_CORRELATOR_MAX_DRAW_COMMANDS);
    assert_eq!(stats.curve_points_rendered, 65);
    assert_eq!(stats.segments_rendered, 16);

    let oversized = build_sample_state(512, 32);
    let (over_cmds, over_stats) =
        render_pipe_leak_correlator_view(&oversized, viewport, DawThemeId::HighContrast);
    assert!(over_stats.within_budget);
    assert!(over_cmds.len() <= PIPE_CORRELATOR_MAX_DRAW_COMMANDS);
    assert!(over_stats.segments_rendered <= 16);
}

#[test]
fn empty_correlator_zh_copy() {
    let state = PipeLeakCorrelatorViewState::empty();
    let viewport = PipeCorrelatorViewport::default();
    let (cmds, stats) = render_pipe_leak_correlator_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    let expected = copy_text("empty_correlator");
    assert_eq!(expected, "当前暂无双传感器互相关测漏采集数据");
    let found = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(expected),
        _ => false,
    });
    assert!(found);
}

#[test]
fn no_rgba_token_only() {
    let states = [
        build_sample_state(65, 16),
        PipeLeakCorrelatorViewState::empty(),
    ];
    let viewport = PipeCorrelatorViewport::default();
    for state in &states {
        for theme in DawThemeId::ALL {
            let (cmds, _) = render_pipe_leak_correlator_view(state, viewport, theme);
            for cmd in &cmds {
                assert!(command_uses_only_tokens(cmd));
            }
        }
    }
}

#[test]
fn ui_copy_pure_zh_guard() {
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    for &(_key, value) in UI_COPY_CATALOG {
        assert!(!value.is_empty());
        let has_cjk = value
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_cjk);
        let has_ascii_alpha = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_alpha);
    }
}

fn contains_standalone_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut pos = 0usize;
    while pos + needle.len() <= bytes.len() {
        if &bytes[pos..pos + needle.len()] == needle {
            let left_ok = pos == 0 || !is_ident_byte(bytes[pos - 1]);
            let right_ok =
                pos + needle.len() == bytes.len() || !is_ident_byte(bytes[pos + needle.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        pos += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/pipe_leak_correlator_ui");
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let forbidden_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];
    let forbidden_ident = concat!("ge", "n");

    for file in files {
        let path = dir.join(file);
        let content = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                String::new()
            }
        };
        for needle in forbidden_substrings {
            assert!(!content.contains(needle));
        }
        assert!(!contains_standalone_ident(&content, forbidden_ident));
    }
}
