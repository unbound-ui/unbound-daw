use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, Rect, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::vocal_harmony_model::{HarmonyDriveMode, MAX_HARMONY_VOICES, VoiceRole};

use crate::views::studio_theme::contrast::{audit_theme_tokens, contrast_ratio};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::vocal_harmony_mixer_ui::copy::{
    UI_COPY_CATALOG, format_dry_wet_percent, format_formant_semitones, format_gain_db,
    format_interval_semitones, format_micro_delay_ms, format_midi_note_name, format_pan_label,
    format_percent_q8, format_throat_ratio, root_pitch_class_name,
};
use crate::views::vocal_harmony_mixer_ui::render::{
    VocalHarmonyMixerLayout, build_vocal_harmony_mixer_draw_commands,
    build_vocal_harmony_mixer_view, count_vocal_harmony_mixer_primitives,
    hit_test_vocal_harmony_mixer,
};
use crate::views::vocal_harmony_mixer_ui::state::{
    ScaleKind, VOCALHARM_MIXER_MAX_PRIMITIVES, VOCALHARM_STAGE_BUDGET_RESERVE,
    VOCALHARM_STUDIO_COMBINED_MAX_PRIMITIVES, VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES,
    VocalHarmonyMixerAction, VocalHarmonyMixerState,
};
use crate::views::vocal_harmony_mixer_ui::theme::VocalHarmonyMixerColors;

fn module_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/views/vocal_harmony_mixer_ui")
}

struct VocalHarmonyMixerTestApp {
    state: VocalHarmonyMixerState,
    width: f32,
    height: f32,
}

impl Application for VocalHarmonyMixerTestApp {
    type State = VocalHarmonyMixerState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<VocalHarmonyMixerAction>(ctx) {
            *state = state.apply_action(&action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_vocal_harmony_mixer_view(state, self.width, self.height, builder);
    }
}

#[test]
fn primitive_budget_max_load_all_themes_and_viewports() {
    for theme in DawThemeId::ALL {
        let states = [
            VocalHarmonyMixerState::default_demo(theme),
            VocalHarmonyMixerState::satb_demo(theme),
            VocalHarmonyMixerState::empty_demo(theme),
        ];
        assert_eq!(states[0].active_voice_count(), MAX_HARMONY_VOICES);
        assert_eq!(states[1].active_voice_count(), 4);
        assert_eq!(states[2].active_voice_count(), 0);
        for state in states {
            for (w, h) in [(1280.0, 800.0), (1024.0, 720.0)] {
                let stats = count_vocal_harmony_mixer_primitives(&state, w, h);
                assert!(stats.total_primitives > 150);
                assert!(
                    stats.total_primitives <= VOCALHARM_MIXER_MAX_PRIMITIVES,
                    "theme={theme:?} viewport={w}x{h} primitives={}",
                    stats.total_primitives
                );
                assert!(
                    VOCALHARM_STAGE_BUDGET_RESERVE + stats.total_primitives
                        <= VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES,
                    "combined primitives exceed 2350"
                );
                assert!(
                    VOCALHARM_STAGE_BUDGET_RESERVE + stats.total_primitives
                        <= VOCALHARM_STUDIO_COMBINED_MAX_PRIMITIVES,
                    "combined primitives exceed 2400"
                );
            }
        }
    }
    const {
        assert!(
            VOCALHARM_STAGE_BUDGET_RESERVE + VOCALHARM_MIXER_MAX_PRIMITIVES
                <= VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES
        );
        assert!(
            VOCALHARM_STUDIO_TARGET_COMBINED_PRIMITIVES <= VOCALHARM_STUDIO_COMBINED_MAX_PRIMITIVES
        );
    }
}

#[test]
fn four_themes_pass_wcag_contrast_audit() {
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        let report = audit_theme_tokens(tokens);
        assert!(
            report.all_passed(),
            "theme {theme:?} contrast failures: {:?}",
            report.failures()
        );
        let colors = VocalHarmonyMixerColors::for_theme(theme);
        let min_body = theme.min_body_contrast_ratio();
        let min_ui = theme.min_ui_contrast_ratio();
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_body);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_body);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= min_body);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= min_body);
        assert!(contrast_ratio(colors.accent_primary, colors.card_bg) >= min_ui);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        "ADR",
        "Issue",
        "PR",
        "RFC",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
        "VOCALHARM-W5",
        "HashMap",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in forbidden {
            assert!(!entry.contains(term), "forbidden term {term} in {entry}");
        }
    }
    assert_eq!(root_pitch_class_name(0), "C");
    assert_eq!(root_pitch_class_name(9), "A");
    assert_eq!(format_midi_note_name(60), "C4");
    assert_eq!(format_interval_semitones(4), "+4 半音");
    assert_eq!(format_interval_semitones(0), "同度 0");
    assert_eq!(format_interval_semitones(-5), "-5 半音");
    assert_eq!(format_formant_semitones(250), "+2.5");
    assert_eq!(format_formant_semitones(0), "0.0");
    assert_eq!(format_throat_ratio(4096), "1.00x");
    assert_eq!(format_micro_delay_ms(160), "10.0 毫秒");
    assert_eq!(format_pan_label(0), "居中");
    assert_eq!(format_pan_label(-2048), "左50");
    assert_eq!(format_pan_label(4096), "右100");
    assert_eq!(format_gain_db(-15360), "-∞ dB");
    assert_eq!(format_gain_db(0), "0.0 dB");
    assert_eq!(format_percent_q8(255), "100%");
    assert_eq!(format_dry_wet_percent(2048), "50%");
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(err) => panic!("read_dir failed: {err}"),
    };
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_token = ["Draw2dColor", "::", "Rgba"].concat();
    let hash_map_token = ["Hash", "Map"].concat();
    let hash_set_token = ["Hash", "Set"].concat();
    let unwrap_token = [".unwrap", "("].concat();
    let expect_token = [".expect", "("].concat();
    let panic_token = ["panic!", "("].concat();
    let todo_token = ["todo!", "("].concat();
    let unimpl_token = ["unimplemented!", "("].concat();
    let unsafe_token = ["un", "safe "].concat();
    let extern_token = ["ex", "tern "].concat();
    let dark_branch_a = ["is_dark", "_theme"].concat();
    let dark_branch_b = ["if ", "dark"].concat();

    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(err) => panic!("read_to_string failed for {name}: {err}"),
        };
        checked += 1;
        assert!(!text.contains(&slash_slash), "line comment in {name}");
        assert!(!text.contains(&slash_star), "block comment open in {name}");
        assert!(!text.contains(&star_slash), "block comment close in {name}");
        assert!(!text.contains(&rgba_token), "hardcoded color in {name}");
        assert!(!text.contains(&unsafe_token), "forbidden kw1 in {name}");
        assert!(!text.contains(&extern_token), "forbidden kw2 in {name}");
        assert!(!text.contains(&dark_branch_a), "theme branch a in {name}");
        assert!(!text.contains(&dark_branch_b), "theme branch b in {name}");
        if name != "tests.rs" {
            assert!(!text.contains(&hash_map_token), "forbidden col1 in {name}");
            assert!(!text.contains(&hash_set_token), "forbidden col2 in {name}");
            assert!(!text.contains(&unwrap_token), "unwrap in {name}");
            assert!(!text.contains(&expect_token), "expect in {name}");
            assert!(!text.contains(&panic_token), "panic in {name}");
            assert!(!text.contains(&todo_token), "todo in {name}");
            assert!(!text.contains(&unimpl_token), "unimplemented in {name}");
        }
    }
    assert!(checked >= 5);
}

#[test]
fn state_action_machine_and_hit_testing() {
    let state = VocalHarmonyMixerState::default_demo(DawThemeId::Dark);
    assert_eq!(state.presets().len(), 4);
    assert_eq!(state.active_voice_count(), 8);

    let satb = state.apply_action(&VocalHarmonyMixerAction::ApplyBuiltinPreset(0));
    assert_eq!(satb.active_voice_count(), 4);
    assert_eq!(satb.studio.drive_mode, HarmonyDriveMode::AutoSatbSolver);

    let fixed = satb.apply_action(&VocalHarmonyMixerAction::SetDriveMode(
        HarmonyDriveMode::FixedInterval,
    ));
    assert_eq!(fixed.studio.drive_mode, HarmonyDriveMode::FixedInterval);

    let root_up = fixed.apply_action(&VocalHarmonyMixerAction::StepRootPitchClass(2));
    assert_eq!(root_up.studio.scale.root_pc, 2);

    let scale_next = root_up.apply_action(&VocalHarmonyMixerAction::CycleScaleKind(1));
    assert_eq!(scale_next.scale_kind(), ScaleKind::NaturalMinor);

    let soloed = state.apply_action(&VocalHarmonyMixerAction::ToggleVoiceSolo(1));
    assert_eq!(soloed.active_voice_count(), 1);
    assert!(soloed.studio.is_voice_audible(1));
    assert!(!soloed.studio.is_voice_audible(0));

    let muted = state.apply_action(&VocalHarmonyMixerAction::ToggleVoiceMute(0));
    assert_eq!(muted.active_voice_count(), 7);
    assert!(!muted.studio.is_voice_audible(0));

    let cycled_role = state.apply_action(&VocalHarmonyMixerAction::CycleVoiceRole(0));
    assert_eq!(cycled_role.voice_config(0).role, VoiceRole::Alto);

    let stepped_iv = state.apply_action(&VocalHarmonyMixerAction::StepVoiceInterval {
        slot: 0,
        delta_semitones: -2,
    });
    assert_eq!(stepped_iv.voice_config(0).interval_semitones, 10);

    let lead_changed = state.apply_action(&VocalHarmonyMixerAction::SetLeadReferenceMidi(64));
    assert_eq!(lead_changed.lead_reference_midi, 64);

    let layout = VocalHarmonyMixerLayout::from_viewport(1280.0, 800.0);
    let mode_btn = layout.drive_mode_chip_rect(3);
    assert_eq!(
        hit_test_vocal_harmony_mixer(
            &state,
            1280.0,
            800.0,
            mode_btn.origin.x + 8.0,
            mode_btn.origin.y + 8.0
        ),
        Some(VocalHarmonyMixerAction::SetDriveMode(
            HarmonyDriveMode::AutoSatbSolver
        ))
    );

    let preset_btn = layout.preset_chip_rect(0);
    assert_eq!(
        hit_test_vocal_harmony_mixer(
            &state,
            1280.0,
            800.0,
            preset_btn.origin.x + 8.0,
            preset_btn.origin.y + 8.0
        ),
        Some(VocalHarmonyMixerAction::ApplyBuiltinPreset(0))
    );

    let solo_btn = layout.voice_ems_button_rect(2, 2);
    assert_eq!(
        hit_test_vocal_harmony_mixer(
            &state,
            1280.0,
            800.0,
            solo_btn.origin.x + 4.0,
            solo_btn.origin.y + 4.0
        ),
        Some(VocalHarmonyMixerAction::ToggleVoiceSolo(2))
    );

    let fader = layout.voice_fader_track_rect(3);
    let gain_hit = hit_test_vocal_harmony_mixer(
        &state,
        1280.0,
        800.0,
        fader.origin.x + 5.0,
        fader.origin.y + fader.size.y * 0.5,
    );
    assert!(matches!(
        gain_hit,
        Some(VocalHarmonyMixerAction::SetVoiceGainDbfsQ8 { slot: 3, .. })
    ));

    let hum = layout.humanize_slider_track_rect(1);
    let hum_hit = hit_test_vocal_harmony_mixer(
        &state,
        1280.0,
        800.0,
        hum.origin.x + hum.size.x * 0.5,
        hum.origin.y + 4.0,
    );
    assert!(matches!(
        hum_hit,
        Some(VocalHarmonyMixerAction::SetHumanizeTimingSpread(_))
    ));

    let key_c4 = layout.keyboard_key_rect(60).expect("C4 key rect");
    assert_eq!(
        hit_test_vocal_harmony_mixer(
            &state,
            1280.0,
            800.0,
            key_c4.origin.x + 5.0,
            key_c4.origin.y + key_c4.size.y - 6.0
        ),
        Some(VocalHarmonyMixerAction::SetLeadReferenceMidi(60))
    );

    let (_, empty_stats) = build_vocal_harmony_mixer_draw_commands(
        &VocalHarmonyMixerState::empty_demo(DawThemeId::Dark),
        1024.0,
        720.0,
    );
    assert!(empty_stats.total_primitives <= VOCALHARM_MIXER_MAX_PRIMITIVES);
}

#[test]
fn offscreen_render_dark_light_two_viewports_and_capture() {
    let out_dir = std::env::var_os("VOCALHARM_W5_VISUAL_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create visual dir");
    }

    for (width, height) in [(1280u32, 800u32), (1024u32, 720u32)] {
        let mut dark_img_opt = None;
        let mut light_img_opt = None;
        for (theme, slug) in [(DawThemeId::Dark, "dark"), (DawThemeId::Light, "light")] {
            let state = VocalHarmonyMixerState::default_demo(theme);
            let app = VocalHarmonyMixerTestApp {
                state,
                width: width as f32,
                height: height as f32,
            };
            if let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) {
                harness.runtime_mut().set_theme(theme.theme_kind());
                let img = harness.render_frame(0.0).expect("render offscreen frame");
                let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
                assert!(!img.region_is_uniform(full_rect));
                if let Some(dir) = &out_dir {
                    let png_path =
                        dir.join(format!("vocal_harmony_mixer_{slug}_{width}x{height}.png"));
                    img.save_png(&png_path).expect("save visual png");
                }
                if theme == DawThemeId::Dark {
                    dark_img_opt = Some(img);
                } else {
                    light_img_opt = Some(img);
                }
            }
        }
        if let (Some(dark_img), Some(light_img)) = (dark_img_opt, light_img_opt) {
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(dark_img.diff_region_ratio(&light_img, full_rect, 4) > 0.05);
        }
    }

    for theme in [DawThemeId::WarmAnalog, DawThemeId::HighContrast] {
        let state = VocalHarmonyMixerState::default_demo(theme);
        let app = VocalHarmonyMixerTestApp {
            state,
            width: 1280.0,
            height: 800.0,
        };
        if let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) {
            harness.runtime_mut().set_theme(theme.theme_kind());
            let img = harness.render_frame(0.0).expect("render extra theme frame");
            let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
            assert!(!img.region_is_uniform(full_rect));
        }
    }
}
