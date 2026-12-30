use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::drum_trigger_mixer_ui::copy::{
    UI_COPY_CATALOG, format_audition_badge, format_envelope_summary, format_fine_delay_samples,
    format_gain_db, format_pan_label, format_percent_norm, format_phase_readout,
    format_tune_semitones, format_velocity_range,
};
use crate::views::drum_trigger_mixer_ui::{
    DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES, DRUM_TRIGGER_MIXER_MAX_PRIMITIVES, DrumPieceKind,
    DrumTriggerMixerAction, DrumTriggerMixerColors, DrumTriggerMixerState, DrumTriggerMixerView,
    KEY_DRUM_TRIGGER_MIXER_CANVAS, KEY_DRUM_TRIGGER_MIXER_ROOT, MASTER_BAR_MAX_PRIMITIVES,
    PhaseAlignMode, RoundRobinMode, SLOT_STRIPS_MAX_PRIMITIVES, VELOCITY_RR_MATRIX_MAX_PRIMITIVES,
    apply_drum_trigger_mixer_action, build_drum_trigger_mixer_commands,
    build_drum_trigger_mixer_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct DrumTriggerMixerTestApp {
    state: DrumTriggerMixerState,
    width: f32,
    height: f32,
}

impl DrumTriggerMixerTestApp {
    fn new(state: DrumTriggerMixerState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for DrumTriggerMixerTestApp {
    type State = DrumTriggerMixerState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<DrumTriggerMixerAction>(ctx) {
            apply_drum_trigger_mixer_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_drum_trigger_mixer_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("drum_trigger_mixer_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read drum trigger mixer ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
    assert_eq!(files.len(), 9);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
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
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "DRUMTRIG-W1",
        "DRUMTRIG-W2",
        "DRUMTRIG-W3",
        "DRUMTRIG-W4",
        "DRUMTRIG-W5",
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
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Rgba",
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

    assert_eq!(format_gain_db(0.0), "0.0 dB");
    assert_eq!(format_gain_db(2.5), "+2.5 dB");
    assert_eq!(format_gain_db(-60.0), "-∞ dB");
    assert_eq!(format_gain_db(f32::NAN), "0.0 dB");
    assert_eq!(format_pan_label(0.0), "居中");
    assert_eq!(format_pan_label(-0.25), "左 25");
    assert_eq!(format_pan_label(0.4), "右 40");
    assert_eq!(format_tune_semitones(1.5), "+1.5 半音");
    assert_eq!(format_tune_semitones(f32::INFINITY), "0.0 半音");
    assert_eq!(format_envelope_summary(1.2, 260.0), "起 1.2 / 衰 260ms");
    assert_eq!(format_fine_delay_samples(1.4), "+1.4 采样");
    assert_eq!(format_percent_norm(0.72), "72%");
    assert_eq!(format_percent_norm(f32::NAN), "0%");
    assert_eq!(
        format_phase_readout(0.94, 0.35),
        "相位 +0.94 · 偏移 +0.35 采样"
    );
    assert_eq!(format_velocity_range(108, 127), "108–127");
    assert_eq!(format_audition_badge(1, 3), "试听：第 2 层 · 轮询 4");
}

#[test]
fn drum_trigger_mixer_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = DrumTriggerMixerColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);

        let mut distinct = BTreeSet::new();
        for c in [
            colors.mute_active,
            colors.solo_active,
            colors.status_success,
            colors.accent_primary,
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
        let bridged = DrumTriggerMixerColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn drum_trigger_mixer_full_load_primitive_budget_four_themes_dual_res() {
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = DrumTriggerMixerState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = DrumTriggerMixerView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.master_bar_primitives <= MASTER_BAR_MAX_PRIMITIVES);
            assert!(stats.slot_strips_primitives <= SLOT_STRIPS_MAX_PRIMITIVES);
            assert!(stats.velocity_rr_matrix_primitives <= VELOCITY_RR_MATRIX_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= DRUM_TRIGGER_MIXER_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives + 1300 <= DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES);

            let via_fn = build_drum_trigger_mixer_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn drum_trigger_mixer_actions_update_state_deterministically() {
    let mut state = DrumTriggerMixerState::demo_full_load(DawThemeId::Dark);

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::SelectSlot(3));
    assert_eq!(state.selected_slot, 3);
    assert_eq!(state.audition_cell, None);

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleSlotEnabled(3));
    assert!(!state.slots[3].enabled);
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleSlotEnabled(3));
    assert!(state.slots[3].enabled);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotGainDb {
            slot_index: 3,
            gain_db: 25.0,
        },
    );
    assert!((state.slots[3].gain_db - 12.0).abs() < 1e-6);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotPan {
            slot_index: 3,
            pan: -0.5,
        },
    );
    assert!((state.slots[3].pan + 0.5).abs() < 1e-6);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotTuneSemitones {
            slot_index: 3,
            semitones: 3.5,
        },
    );
    assert!((state.slots[3].tune_semitones - 3.5).abs() < 1e-6);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotAttackMs {
            slot_index: 3,
            attack_ms: 4.0,
        },
    );
    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotDecayMs {
            slot_index: 3,
            decay_ms: 480.0,
        },
    );
    assert!((state.slots[3].attack_ms - 4.0).abs() < 1e-6);
    assert!((state.slots[3].decay_ms - 480.0).abs() < 1e-6);

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleSlotMute(3));
    assert!(state.slots[3].mute);
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleSlotSolo(3));
    assert!(state.slots[3].solo);
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleSlotPolarity(3));
    assert!(state.slots[3].polarity_inverted);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetSlotFineDelaySamples {
            slot_index: 3,
            samples: -12.5,
        },
    );
    assert!((state.slots[3].fine_delay_samples + 12.5).abs() < 1e-6);

    let prev_rr = state.slots[3].rr_mode;
    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::CycleSlotRoundRobinMode(3),
    );
    assert_eq!(state.slots[3].rr_mode, prev_rr.next());
    assert_ne!(state.slots[3].rr_mode, RoundRobinMode::WeightedCycle);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::AuditionMatrixCell {
            slot_index: 2,
            layer_index: 1,
            rr_index: 4,
        },
    );
    assert_eq!(state.selected_slot, 2);
    assert_eq!(state.audition_cell, Some((1, 4)));
    assert_eq!(state.slots[2].last_triggered_layer, Some(1));
    assert_eq!(state.slots[2].last_triggered_rr, Some(4));

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SelectDrumPiece(DrumPieceKind::SnareTop),
    );
    assert_eq!(state.drum_piece, DrumPieceKind::SnareTop);
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::CycleDrumPiece);
    assert_eq!(state.drum_piece, DrumPieceKind::SnareBottom);

    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetPhaseAlignMode(PhaseAlignMode::ManualSamples),
    );
    assert_eq!(state.phase_align_mode, PhaseAlignMode::ManualSamples);
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::CyclePhaseAlignMode);
    assert_eq!(state.phase_align_mode, PhaseAlignMode::Disabled);

    let prev_corr = state.phase_correlation;
    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ToggleMasterPolarity);
    assert!(state.master_polarity_inverted);
    assert!((state.phase_correlation + prev_corr).abs() < 1e-6);

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::SetDryWetMix(0.45));
    assert!((state.dry_wet_mix - 0.45).abs() < 1e-6);
    apply_drum_trigger_mixer_action(
        &mut state,
        &DrumTriggerMixerAction::SetDynamicsPreserve(0.92),
    );
    assert!((state.dynamics_preserve - 0.92).abs() < 1e-6);

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ExportMidiDrumTrack);
    assert_eq!(state.last_export_midi_count, 1);
    assert!(state.status_summary_zh.contains("MIDI"));

    apply_drum_trigger_mixer_action(&mut state, &DrumTriggerMixerAction::ExtractGrooveTemplate);
    assert_eq!(state.last_groove_extract_count, 1);
    assert!(state.status_summary_zh.contains("律动"));
}

#[test]
fn drum_trigger_mixer_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("DRUM_TRIGGER_MIXER_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create drum trigger mixer capture dir");
    }

    let cases = [
        (
            "drum_trigger_mixer_dark_1280x800",
            DawThemeId::Dark,
            DrumTriggerMixerState::demo_full_load(DawThemeId::Dark),
            1280u32,
            800u32,
        ),
        (
            "drum_trigger_mixer_light_1280x800",
            DawThemeId::Light,
            DrumTriggerMixerState::demo_full_load(DawThemeId::Light),
            1280u32,
            800u32,
        ),
        (
            "drum_trigger_mixer_dark_1024x720",
            DawThemeId::Dark,
            DrumTriggerMixerState::demo_phase_warning(DawThemeId::Dark),
            1024u32,
            720u32,
        ),
        (
            "drum_trigger_mixer_light_1024x720",
            DawThemeId::Light,
            DrumTriggerMixerState::demo_phase_warning(DawThemeId::Light),
            1024u32,
            720u32,
        ),
    ];

    let mut pair_1280 = Vec::new();
    for (name, theme_id, state, width, height) in cases {
        let app = DrumTriggerMixerTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render drum trigger mixer frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_MIXER_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DRUM_TRIGGER_MIXER_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save drum trigger mixer png");
        }
        if width == 1280 {
            pair_1280.push(img);
        }
    }

    if pair_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(pair_1280[0].diff_region_ratio(&pair_1280[1], full_rect, 4) > 0.15);
    }
}
