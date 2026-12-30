use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::harmony_studio_ui::chord_pads_view::{
    ChordPadsCanvasMetrics, KEY_HARMONY_PADS_CANVAS, KEY_HARMONY_PADS_PANEL,
    MAX_CHORD_PADS_PRIMITIVES, build_chord_pads_draw_commands, hit_test_chord_pad,
};
use crate::views::harmony_studio_ui::circle_of_fifths::{
    CIRCLE_KEY_COUNT, CircleOfFifthsMetrics, KEY_HARMONY_CIRCLE_CANVAS, KEY_HARMONY_CIRCLE_PANEL,
    MAX_CIRCLE_OF_FIFTHS_PRIMITIVES, build_circle_of_fifths_draw_commands, hit_test_circle_sector,
};
use crate::views::harmony_studio_ui::copy::HARMONY_STUDIO_UI_COPY_CATALOG;
use crate::views::harmony_studio_ui::state::{
    CHORD_PAD_COUNT, ChordQuality, HarmonicFunction, HarmonyChordSpec, HarmonyStudioAction,
    HarmonyStudioState, KeyMode, KeySignature, PadPlayMode, PitchClass, solve_voice_leading,
};
use crate::views::harmony_studio_ui::theme_bridge::HarmonyStudioColors;
use crate::views::harmony_studio_ui::{
    HarmonyStudioViewportMetrics, KEY_HARMONY_STUDIO_ROOT, MAX_HARMONY_STUDIO_FRAME_PRIMITIVES,
    build_harmony_studio_view, count_harmony_studio_frame_primitives,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;

struct HarmonyStudioTestApp {
    state: HarmonyStudioState,
    width: f32,
    height: f32,
}

impl HarmonyStudioTestApp {
    fn new(theme_id: StudioThemeId, width: f32, height: f32) -> Self {
        Self {
            state: HarmonyStudioState::new(theme_id),
            width,
            height,
        }
    }
}

impl Application for HarmonyStudioTestApp {
    type State = HarmonyStudioState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(harmony_action) = event.action::<HarmonyStudioAction>(ctx) {
            state.apply_action(harmony_action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_harmony_studio_view(state, self.width, self.height, builder);
    }
}

fn harmony_studio_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/harmony_studio_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read harmony_studio_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn harmony_studio_zero_hardcoded_draw2d_rgba_static_scan() {
    let forbidden = concat!("Draw2d", "Color::", "Rgba");
    let files = harmony_studio_source_files();
    assert_eq!(files.len(), 7);
    let mut hits = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        if content.contains(forbidden) {
            hits.push(path.display().to_string());
        }
    }
    assert!(hits.is_empty(), "hardcoded Draw2d rgba found in: {hits:?}");
}

#[test]
fn harmony_studio_static_hygiene_guard() {
    let files = harmony_studio_source_files();
    let forbidden_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    let mut violations = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        for token in forbidden_tokens {
            if content.contains(token) {
                violations.push(format!("{}: contains `{token}`", path.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "static hygiene violations: {violations:?}"
    );
}

#[test]
fn harmony_studio_three_themes_contrast_audit() {
    for theme_id in StudioThemeId::ALL {
        let colors = HarmonyStudioColors::for_theme(theme_id);
        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= 4.5,
            "primary text contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= 4.5,
            "panel text contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "lcd digits contrast failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.circle_selected_fill) >= 4.5,
            "selected circle key text contrast failed for {theme_id:?}"
        );

        let funcs = [
            HarmonicFunction::Tonic,
            HarmonicFunction::Subdominant,
            HarmonicFunction::Dominant,
            HarmonicFunction::Borrowed,
            HarmonicFunction::SecondaryDominant,
        ];
        for func in funcs {
            let fc = colors.function_colors(func);
            assert!(
                contrast_ratio(fc.text_primary, fc.fill) >= 4.5,
                "pad text contrast failed for {theme_id:?} / {func:?}"
            );
            assert!(
                contrast_ratio(fc.accent, fc.fill) >= 3.0,
                "pad semantic accent contrast failed for {theme_id:?} / {func:?}"
            );
        }
    }
}

#[test]
fn harmony_studio_24_keys_pad_generation_and_hit_testing() {
    let all_keys = KeySignature::all_24_keys();
    assert_eq!(all_keys.len(), CIRCLE_KEY_COUNT);
    let unique_keys: BTreeSet<KeySignature> = all_keys.into_iter().collect();
    assert_eq!(unique_keys.len(), CIRCLE_KEY_COUNT);

    let mut state = HarmonyStudioState::new(StudioThemeId::MidnightStudio);
    for key in all_keys {
        state.apply_action(HarmonyStudioAction::SelectKey(key));
        assert_eq!(state.key, key);
        assert_eq!(state.pads.len(), CHORD_PAD_COUNT);
        let funcs: BTreeSet<HarmonicFunction> = state.pads.iter().map(|p| p.function).collect();
        assert!(funcs.contains(&HarmonicFunction::Tonic));
        assert!(funcs.contains(&HarmonicFunction::Subdominant));
        assert!(funcs.contains(&HarmonicFunction::Dominant));
        assert!(funcs.contains(&HarmonicFunction::Borrowed));
        assert!(funcs.contains(&HarmonicFunction::SecondaryDominant));
    }

    let circle_metrics = CircleOfFifthsMetrics::new(480.0, 560.0);
    for fifth_idx in 0..12 {
        let major_pt = circle_metrics.outer_node_center(fifth_idx);
        let minor_pt = circle_metrics.inner_node_center(fifth_idx);
        let expected_major = PitchClass::from_fifth_index(fifth_idx);
        assert_eq!(
            hit_test_circle_sector(circle_metrics, major_pt),
            Some(KeySignature::new(expected_major, KeyMode::Major))
        );
        assert_eq!(
            hit_test_circle_sector(circle_metrics, minor_pt),
            Some(KeySignature::new(
                expected_major.relative_minor(),
                KeyMode::Minor
            ))
        );
    }
    assert_eq!(
        hit_test_circle_sector(circle_metrics, circle_metrics.center),
        None
    );

    let pad_metrics = ChordPadsCanvasMetrics::new(720.0, 560.0);
    for idx in 0..CHORD_PAD_COUNT {
        let rect = pad_metrics.pad_rect(idx).expect("pad rect");
        let center = Vec2::new(
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        );
        assert_eq!(hit_test_chord_pad(pad_metrics, center), Some(idx));
    }
}

#[test]
fn harmony_studio_voice_leading_and_play_mode_actions() {
    let c_maj = HarmonyChordSpec::new(PitchClass::C, ChordQuality::Major);
    let f_maj = HarmonyChordSpec::new(PitchClass::F, ChordQuality::Major);
    let g_dom7 = HarmonyChordSpec::new(PitchClass::G, ChordQuality::Dominant7);

    let v0 = c_maj.default_voicing();
    let vl_to_f = solve_voice_leading(&v0, &f_maj);
    assert!(vl_to_f.avoided_parallels);
    assert!(vl_to_f.common_tones >= 1);
    assert!(vl_to_f.total_semitone_distance <= 12);

    let vl_to_g7 = solve_voice_leading(&vl_to_f.curr_voicing, &g_dom7);
    assert!(vl_to_g7.avoided_parallels);
    assert!(vl_to_g7.total_semitone_distance <= 14);

    let mut state = HarmonyStudioState::new(StudioThemeId::WarmAnalog);
    let before_mode = state.pads[0].play_mode;
    state.apply_action(HarmonyStudioAction::CyclePadPlayMode(0));
    assert_eq!(state.pads[0].play_mode, before_mode.next());
    assert_ne!(state.pads[0].play_mode, PadPlayMode::BlockChord);

    state.apply_action(HarmonyStudioAction::TriggerPad(5));
    assert_eq!(state.active_pad_index, Some(5));
    assert!(state.pads[5].last_semitone_distance.is_some());

    state.apply_action(HarmonyStudioAction::ToggleKeyMode);
    assert_eq!(state.key.mode, KeyMode::Minor);

    state.apply_action(HarmonyStudioAction::ResetVoiceLeading);
    assert_eq!(state.last_voice_leading.total_semitone_distance, 0);
}

#[test]
fn harmony_studio_full_frame_primitive_budget_guard() {
    let viewports = [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)];
    for theme_id in StudioThemeId::ALL {
        let mut state = HarmonyStudioState::new(theme_id);
        for idx in 0..CHORD_PAD_COUNT {
            state.apply_action(HarmonyStudioAction::TriggerPad(idx));
        }
        for (w, h) in viewports {
            let metrics = HarmonyStudioViewportMetrics::from_viewport(w, h);
            let canvas_h = (metrics.content_height - 32.0).max(300.0);
            let pads_cmds = build_chord_pads_draw_commands(&state, metrics.pads_width, canvas_h);
            let circle_cmds =
                build_circle_of_fifths_draw_commands(&state, metrics.circle_width, canvas_h);
            let total = count_harmony_studio_frame_primitives(&state, w, h);

            assert!(
                pads_cmds.len() <= MAX_CHORD_PADS_PRIMITIVES,
                "pads primitives {} exceeded {}",
                pads_cmds.len(),
                MAX_CHORD_PADS_PRIMITIVES
            );
            assert!(
                circle_cmds.len() <= MAX_CIRCLE_OF_FIFTHS_PRIMITIVES,
                "circle primitives {} exceeded {}",
                circle_cmds.len(),
                MAX_CIRCLE_OF_FIFTHS_PRIMITIVES
            );
            assert_eq!(total, pads_cmds.len() + circle_cmds.len());
            assert!(
                total <= MAX_HARMONY_STUDIO_FRAME_PRIMITIVES,
                "total primitives {total} exceeded {MAX_HARMONY_STUDIO_FRAME_PRIMITIVES}"
            );
        }
    }
}

#[test]
fn harmony_studio_ui_copy_is_natural_chinese_and_zero_jargon() {
    assert!(!HARMONY_STUDIO_UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "CQT",
        "HMM",
        "Viterbi",
        "ZCR",
        "BTreeMap",
        "Draw2d",
        "JSON",
        "ADR",
        "ViewBuilder",
        "OffscreenTestHarness",
    ];
    for &entry in HARMONY_STUDIO_UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
    }
}

#[test]
fn harmony_studio_offscreen_render_dark_light_two_viewports_and_capture() {
    let capture_dir = std::env::var_os("HARMONY_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "harmony_studio_dark_1280x800",
            StudioThemeId::MidnightStudio,
            1280u32,
            800u32,
        ),
        (
            "harmony_studio_light_1280x800",
            StudioThemeId::DaylightHighContrast,
            1280u32,
            800u32,
        ),
        (
            "harmony_studio_dark_1024x720",
            StudioThemeId::MidnightStudio,
            1024u32,
            720u32,
        ),
        (
            "harmony_studio_light_1024x720",
            StudioThemeId::DaylightHighContrast,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = HarmonyStudioTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render harmony studio frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_PADS_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_PADS_CANVAS)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_CIRCLE_PANEL)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_HARMONY_CIRCLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save harmony studio png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
