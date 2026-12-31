use std::fs;
use std::path::PathBuf;

use crate::views::cabin_seat_stage_ui::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageUiEvent, CabinSeatStageViewState, MAX_TRIM_DB,
    MIN_TRIM_DB, UI_COPY_CATALOG, build_cabin_seat_stage_commands,
    render_cabin_seat_stage_primitives,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn contains_ascii_alpha(text: &str) -> bool {
    text.chars().any(|ch| ch.is_ascii_alphabetic())
}

fn module_rs_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/cabin_seat_stage_ui");
    let mut files = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return files,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn all_four_themes_render_within_budget() {
    let state = CabinSeatStageViewState::full_load_preset();
    let mut counts = Vec::new();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        assert_eq!(tokens.id, theme_id);
        let stats = render_cabin_seat_stage_primitives(&state, theme_id, 1280.0, 720.0);
        assert!(stats.primitive_count > 0);
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= CABIN_SEAT_STAGE_DRAW2D_BUDGET);
        counts.push(stats.primitive_count);
    }
    let first = counts[0];
    for count in counts {
        assert_eq!(count, first);
    }
}

#[test]
fn full_load_6_zones_24_speakers_respects_draw2d_budget() {
    let state = CabinSeatStageViewState::full_load_preset();
    assert_eq!(state.zones.len(), 6);
    assert_eq!(state.speakers.len(), 24);
    let cmds = build_cabin_seat_stage_commands(&state, DawThemeId::Dark, 1024.0, 680.0);
    assert!(cmds.len() <= CABIN_SEAT_STAGE_DRAW2D_BUDGET);
    let stats = render_cabin_seat_stage_primitives(&state, DawThemeId::Dark, 1024.0, 680.0);
    assert_eq!(stats.primitive_count, cmds.len());
    assert!(stats.within_budget);
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese() {
    let fields = [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.focus_mode_label,
        UI_COPY_CATALOG.speaker_delay_label,
        UI_COPY_CATALOG.speaker_trim_label,
        UI_COPY_CATALOG.polarity_invert_label,
        UI_COPY_CATALOG.headrest_isolation_label,
        UI_COPY_CATALOG.auto_align_action,
    ];
    for field in fields {
        assert!(!field.trim().is_empty());
        assert!(contains_cjk(field));
        assert!(!contains_ascii_alpha(field));
    }
}

#[test]
fn event_state_machine_handles_selection_polarity_trim_and_alignment() {
    let mut state = CabinSeatStageViewState::full_load_preset();
    let sel_out = state.apply_event(CabinSeatStageUiEvent::SelectChannel(5));
    assert!(sel_out.state_changed);
    assert_eq!(state.selected_channel, Some(5));

    let invalid_sel = state.apply_event(CabinSeatStageUiEvent::SelectChannel(99));
    assert!(!invalid_sel.state_changed);
    assert_eq!(state.selected_channel, Some(5));

    let before_pol = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.polarity_inverted);
    let pol_out = state.apply_event(CabinSeatStageUiEvent::ToggleChannelPolarity(5));
    assert!(pol_out.state_changed);
    let after_pol = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.polarity_inverted);
    assert_ne!(before_pol, after_pol);

    let trim_high = state.apply_event(CabinSeatStageUiEvent::AdjustChannelTrimDb {
        channel_index: 5,
        trim_db: 40.0,
    });
    assert!(trim_high.state_changed);
    let trimmed_hi = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.trim_db);
    assert_eq!(trimmed_hi, Some(MAX_TRIM_DB));

    let _ = state.apply_event(CabinSeatStageUiEvent::AdjustChannelTrimDb {
        channel_index: 5,
        trim_db: -60.0,
    });
    let trimmed_lo = state
        .speakers
        .iter()
        .find(|s| s.channel_index == 5)
        .map(|s| s.trim_db);
    assert_eq!(trimmed_lo, Some(MIN_TRIM_DB));

    let align_out = state.apply_event(CabinSeatStageUiEvent::RequestAutoTimeAlignment);
    assert_eq!(align_out.aligned_channel_count, 24);
    let mut min_delay = f32::MAX;
    for sp in &state.speakers {
        assert!(sp.auto_delay_ms.is_finite());
        assert!(sp.auto_delay_ms >= 0.0);
        if sp.auto_delay_ms < min_delay {
            min_delay = sp.auto_delay_ms;
        }
    }
    assert!(min_delay <= 1e-4);
}

#[test]
fn degenerate_viewport_renders_safely() {
    let state = CabinSeatStageViewState::full_load_preset();
    let stats_zero = render_cabin_seat_stage_primitives(&state, DawThemeId::Light, 0.0, -50.0);
    assert!(stats_zero.primitive_count > 0);
    assert!(stats_zero.within_budget);
    let stats_nan =
        render_cabin_seat_stage_primitives(&state, DawThemeId::WarmAnalog, f32::NAN, f32::INFINITY);
    assert!(stats_nan.within_budget);
}

#[test]
fn source_hygiene_guard() {
    let files = module_rs_files();
    assert_eq!(files.len(), 5);

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let low_level_kw = concat!("un", "safe ");
    let ffi_kw = concat!("ex", "tern ");
    let hmap_kw = concat!("Hash", "Map");
    let hset_kw = concat!("Hash", "Set");
    let unw_call = concat!(".un", "wrap(");
    let exp_call = concat!(".ex", "pect(");
    let pnc_macro = concat!("pa", "nic!(");
    let td_macro = concat!("to", "do!(");
    let unimp_macro = concat!("unimple", "mented!(");
    let rgba_lit = concat!("Draw2d", "Color::", "Rgba");
    let reserved_var = concat!("let ", "g", "en ");
    let reserved_fn = concat!("fn ", "g", "en(");

    for path in files {
        let content = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(path.exists());
                continue;
            }
        };
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();

        assert!(
            !content.contains(line_comment),
            "line comment in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment in {file_name}"
        );
        assert!(
            !content.contains(low_level_kw),
            "forbidden keyword in {file_name}"
        );
        assert!(!content.contains(ffi_kw), "forbidden ffi in {file_name}");
        assert!(!content.contains(hmap_kw), "forbidden map in {file_name}");
        assert!(!content.contains(hset_kw), "forbidden set in {file_name}");
        assert!(
            !content.contains(unw_call),
            "forbidden unwrap call in {file_name}"
        );
        assert!(
            !content.contains(exp_call),
            "forbidden expect call in {file_name}"
        );
        assert!(
            !content.contains(pnc_macro),
            "forbidden macro in {file_name}"
        );
        assert!(!content.contains(td_macro), "forbidden stub in {file_name}");
        assert!(
            !content.contains(unimp_macro),
            "forbidden unimpl in {file_name}"
        );
        assert!(
            !content.contains(rgba_lit),
            "forbidden rgba literal in {file_name}"
        );
        assert!(
            !content.contains(reserved_var),
            "forbidden reserved var in {file_name}"
        );
        assert!(
            !content.contains(reserved_fn),
            "forbidden reserved fn in {file_name}"
        );
    }
}
