use std::path::Path;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cryo_glacier_spectrometer_ui::{
    CRYO_SPECTROMETER_MAX_DRAW_COMMANDS, CryoEventMarkerVm, CryoGlacierSpectrometerViewState,
    CryoSpectrometerTab, CryoSpectrometerViewport, CryoStratumBarVm, UI_COPY_CATALOG, copy_text,
    render_cryo_glacier_spectrometer_view,
};
use crate::views::studio_theme::DawThemeId;

fn build_sample_state(
    cols: usize,
    rows: usize,
    marker_count: usize,
    strata_count: usize,
) -> CryoGlacierSpectrometerViewState {
    let mut cells = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        let freq_norm = r as f32 / rows.max(1) as f32;
        for c in 0..cols {
            let time_norm = c as f32 / cols.max(1) as f32;
            let calving_ridge =
                (-((time_norm - 0.56).powi(2) * 18.0 + (freq_norm - 0.16).powi(2) * 20.0)).exp();
            let tremor_band = (-((freq_norm - 0.28).powi(2) * 45.0)).exp() * 0.62;
            let icequake_spike =
                (-((time_norm - 0.25).powi(2) * 80.0 + (freq_norm - 0.55).powi(2) * 14.0)).exp()
                    * 0.88;
            let bg = 0.08 + 0.06 * ((c * 3 + r * 5) as f32 * 0.41).sin().abs();
            let val = (bg + calving_ridge * 0.95 + tremor_band + icequake_spike).clamp(0.02, 1.0);
            cells.push(val);
        }
    }

    let labels = ["冰裂脉冲", "冰川崩解", "水道震颤", "冻土微裂"];
    let mut markers = Vec::with_capacity(marker_count);
    for idx in 0..marker_count {
        let nx = (idx as f32 + 0.5) / marker_count.max(1) as f32;
        markers.push(CryoEventMarkerVm {
            normalized_x: nx,
            category_label_zh: String::from(labels[idx % labels.len()]),
            intensity_norm: 0.35 + 0.6 * ((idx % 4) as f32 / 3.0),
        });
    }

    let strata_names = [
        "表层粒雪带",
        "冷多晶冰层",
        "温湿冰体带",
        "冻结活动层",
        "融沉滑移带",
        "冰下融水通道",
    ];
    let speeds = [
        2520.0_f32, 3890.0_f32, 3410.0_f32, 2980.0_f32, 1780.0_f32, 1410.0_f32,
    ];
    let mut strata = Vec::with_capacity(strata_count);
    for idx in 0..strata_count {
        strata.push(CryoStratumBarVm {
            stratum_id: (idx + 1) as u16,
            label_zh: String::from(strata_names[idx % strata_names.len()]),
            thickness_ratio: 1.0 / strata_count.max(1) as f32,
            p_wave_speed_m_s: speeds[idx % speeds.len()],
        });
    }

    CryoGlacierSpectrometerViewState {
        glacier_name_zh: String::from("极地末端崩解示范冰川"),
        active_station_zh: String::from("冰舌前缘冰面地震站"),
        active_tab: CryoSpectrometerTab::TimeFrequencyWaterfall,
        sta_lta_ratio: 4.85,
        spectral_centroid_hz: 62.4,
        spectral_flatness: 0.241,
        active_layer_temp_c: -2.4,
        icequake_active: true,
        calving_active: true,
        tremor_active: true,
        time_cols: cols,
        freq_rows: rows,
        normalized_cells: cells,
        event_markers: markers,
        strata_bars: strata,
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
    let state = build_sample_state(32, 24, 6, 6);
    let viewport = CryoSpectrometerViewport::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut baseline: Option<usize> = None;
    for theme in themes {
        let (commands, stats) = render_cryo_glacier_spectrometer_view(&state, viewport, theme);
        assert!(stats.within_budget);
        assert_eq!(commands.len(), stats.total_commands);
        assert!(stats.total_commands <= CRYO_SPECTROMETER_MAX_DRAW_COMMANDS);
        match baseline {
            None => baseline = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
    }
}

#[test]
fn max_cryo_spectrogram_and_strata_budget_cap() {
    let state = build_sample_state(64, 48, 32, 32);
    let viewport = CryoSpectrometerViewport::default();
    let (commands, stats) =
        render_cryo_glacier_spectrometer_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.total_commands <= CRYO_SPECTROMETER_MAX_DRAW_COMMANDS);
    assert_eq!(stats.cells_rendered, 32 * 24);
    assert_eq!(stats.markers_rendered, 16);
}

#[test]
fn velocity_profile_tab_renders_within_budget() {
    let mut state = build_sample_state(32, 24, 4, 16);
    state.active_tab = CryoSpectrometerTab::StratumVelocityProfile;
    let viewport = CryoSpectrometerViewport::default();
    let (commands, stats) =
        render_cryo_glacier_spectrometer_view(&state, viewport, DawThemeId::Light);
    assert!(stats.within_budget);
    assert_eq!(commands.len(), stats.total_commands);
    assert!(stats.total_commands <= CRYO_SPECTROMETER_MAX_DRAW_COMMANDS);
}

#[test]
fn empty_spectrogram_zh_copy() {
    let state = CryoGlacierSpectrometerViewState::empty();
    let viewport = CryoSpectrometerViewport::default();
    let (commands, stats) =
        render_cryo_glacier_spectrometer_view(&state, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(stats.cells_rendered, 0);
    assert_eq!(stats.markers_rendered, 0);
    let expected = copy_text("empty_spectrogram");
    assert!(!expected.is_empty());
    let has_empty_text = commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == expected,
        _ => false,
    });
    assert!(has_empty_text);
}

#[test]
fn no_rgba_token_only() {
    let state = build_sample_state(32, 24, 12, 8);
    let viewport = CryoSpectrometerViewport::default();
    for theme in [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ] {
        let (commands, _) = render_cryo_glacier_spectrometer_view(&state, viewport, theme);
        for cmd in &commands {
            assert!(command_uses_only_tokens(cmd));
        }
    }
    for &(_, val) in UI_COPY_CATALOG {
        assert!(!val.is_empty());
        assert!(val.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

fn contains_ident(haystack: &str, target: &str) -> bool {
    let bytes = haystack.as_bytes();
    let t_bytes = target.as_bytes();
    if t_bytes.is_empty() || bytes.len() < t_bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0;
    while i + t_bytes.len() <= bytes.len() {
        if &bytes[i..i + t_bytes.len()] == t_bytes {
            let left_ok = i == 0 || !is_word(bytes[i - 1]);
            let right_ok = i + t_bytes.len() == bytes.len() || !is_word(bytes[i + t_bytes.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cryo_glacier_spectrometer_ui");
    let banned_substrings = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let gen_ident = concat!("g", "en");
    let entries = std::fs::read_dir(&dir);
    assert!(entries.is_ok());
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                assert!(!text.is_empty());
                for pat in &banned_substrings {
                    assert!(!text.contains(pat), "forbidden pattern found in {:?}", path);
                }
                assert!(
                    !contains_ident(&text, gen_ident),
                    "reserved ident found in {:?}",
                    path
                );
            }
        }
    }
}
