use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::console_bus_rack_ui::copy::{
    UI_COPY_CATALOG, format_crosstalk_db, format_delta_level_badge, format_delta_thd_badge,
    format_group_header, format_group_tracks_badge, format_noise_floor_dbfs, format_percent_norm,
    format_signed_db,
};
use crate::views::console_bus_rack_ui::{
    AB_COMPARE_BAR_MAX_PRIMITIVES, AbSnapshotSlot, CALIBRATION_KNOBS_MAX_PRIMITIVES,
    CONSOLE_BUS_RACK_MAX_PRIMITIVES, CalibrationKnobId, ConsoleBusRackAction, ConsoleBusRackColors,
    ConsoleBusRackState, ConsoleBusRackView, ConsoleTopologyKind, GROUP_LINK_RACK_MAX_PRIMITIVES,
    KEY_CONSOLE_BUS_RACK_CANVAS, KEY_CONSOLE_BUS_RACK_ROOT, TAPE_CONSOLE_COMBINED_MAX_PRIMITIVES,
    TOPOLOGY_SELECTOR_MAX_PRIMITIVES, TapeSpeedSetting, apply_console_bus_rack_action,
    build_console_bus_rack_commands, build_console_bus_rack_view,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct ConsoleBusRackTestApp {
    state: ConsoleBusRackState,
    width: f32,
    height: f32,
}

impl ConsoleBusRackTestApp {
    fn new(state: ConsoleBusRackState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ConsoleBusRackTestApp {
    type State = ConsoleBusRackState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ConsoleBusRackAction>(ctx) {
            apply_console_bus_rack_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_console_bus_rack_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("console_bus_rack_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read console bus rack ui dir") {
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
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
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
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "TAPECON-W1",
        "TAPECON-W2",
        "TAPECON-W3",
        "TAPECON-W4",
        "TAPECON-W5",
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

    assert_eq!(format_signed_db(0.0, -12.0, 12.0), "0.0 dB");
    assert_eq!(format_signed_db(3.2, -12.0, 12.0), "+3.2 dB");
    assert_eq!(format_signed_db(-2.3, -12.0, 12.0), "-2.3 dB");
    assert_eq!(format_signed_db(f32::NAN, -12.0, 12.0), "0.0 dB");
    assert_eq!(format_crosstalk_db(0.0), "-58.0 dB");
    assert_eq!(format_crosstalk_db(1.0), "-36.0 dB");
    assert_eq!(format_noise_floor_dbfs(0.0), "静音");
    assert_eq!(format_noise_floor_dbfs(0.5), "-72.0 dBFS");
    assert_eq!(format_percent_norm(0.64), "64%");
    assert_eq!(format_percent_norm(f32::INFINITY), "0%");
    assert_eq!(format_delta_thd_badge(0.45), "ΔTHD +0.45%");
    assert_eq!(format_delta_level_badge(-0.15), "Δ电平 -0.15 dB");
    assert_eq!(format_group_tracks_badge(8), "8 轨");
    assert_eq!(format_group_header(0), "编组 1");
}

#[test]
fn console_bus_rack_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ConsoleBusRackColors::for_theme(theme_id);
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
            colors.topology_british,
            colors.topology_american,
            colors.topology_tube,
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
        let bridged = ConsoleBusRackColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn console_bus_rack_full_load_primitive_budget_four_themes_dual_res() {
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = ConsoleBusRackState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = ConsoleBusRackView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.ab_compare_bar_primitives <= AB_COMPARE_BAR_MAX_PRIMITIVES);
            assert!(stats.topology_selector_primitives <= TOPOLOGY_SELECTOR_MAX_PRIMITIVES);
            assert!(stats.group_link_rack_primitives <= GROUP_LINK_RACK_MAX_PRIMITIVES);
            assert!(stats.calibration_knobs_primitives <= CALIBRATION_KNOBS_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= CONSOLE_BUS_RACK_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives + 1300 <= TAPE_CONSOLE_COMBINED_MAX_PRIMITIVES);

            let via_fn = build_console_bus_rack_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn console_bus_rack_actions_update_state_deterministically() {
    let mut state = ConsoleBusRackState::demo_full_load(DawThemeId::Dark);

    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::SelectTopology(ConsoleTopologyKind::TubeBus),
    );
    assert_eq!(state.topology, ConsoleTopologyKind::TubeBus);
    assert!((state.transformer_depth_norm - 0.84).abs() < 1e-6);

    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::CycleTopology);
    assert_eq!(state.topology, ConsoleTopologyKind::BritishVca);

    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::SetTapeSpeed(TapeSpeedSetting::Ips7_5),
    );
    assert_eq!(state.speed_ips, TapeSpeedSetting::Ips7_5);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::CycleTapeSpeed);
    assert_eq!(state.speed_ips, TapeSpeedSetting::Ips15);

    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::SelectGroup(4));
    assert_eq!(state.selected_group, 4);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleGroupEnabled(5));
    assert!(state.groups[5].enabled);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleGroupBypass(5));
    assert!(state.groups[5].bypassed);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleGroupBypass(5));
    assert!(!state.groups[5].bypassed);

    let prev_g0 = state.groups[0].drive_trim_db;
    let prev_g1 = state.groups[1].drive_trim_db;
    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::AdjustGroupDriveTrim {
            group_index: 0,
            delta_db: 0.5,
        },
    );
    assert!((state.groups[0].drive_trim_db - (prev_g0 + 0.5)).abs() < 1e-5);
    assert!((state.groups[1].drive_trim_db - (prev_g1 + 0.5)).abs() < 1e-5);

    let prev_drive = state.knob_normalized(CalibrationKnobId::InputDriveDb);
    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::DragKnobDelta {
            knob: CalibrationKnobId::InputDriveDb,
            delta_norm: 0.2,
            fine: true,
        },
    );
    assert!(
        (state.knob_normalized(CalibrationKnobId::InputDriveDb)
            - (prev_drive + 0.05).clamp(0.0, 1.0))
        .abs()
            < 1e-5
    );

    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::ResetKnobDefault(CalibrationKnobId::InputDriveDb),
    );
    assert!(state.input_drive_db.abs() < 1e-6);

    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::SetKnobNormalized {
            knob: CalibrationKnobId::InputDriveDb,
            value_norm: 0.75,
        },
    );
    let prev_auto_count = state.auto_gain_trigger_count;
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::TriggerAutoGainStaging);
    assert!(state.auto_gain_calibrated);
    assert_eq!(state.auto_gain_trigger_count, prev_auto_count + 1);
    assert!((state.measured_level_dbfs - state.vu_reference_dbfs).abs() < 0.05);

    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::CopyAToB);
    assert!((state.delta_thd_percent).abs() < 1e-5);
    assert!((state.delta_level_db).abs() < 1e-5);

    apply_console_bus_rack_action(
        &mut state,
        &ConsoleBusRackAction::SwitchAbSlot(AbSnapshotSlot::SlotB),
    );
    assert_eq!(state.active_snapshot, AbSnapshotSlot::SlotB);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleAbSlot);
    assert_eq!(state.active_snapshot, AbSnapshotSlot::SlotA);

    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleBypass);
    assert!(state.bypass_active);
    assert!(state.measured_thd_percent.abs() < 1e-6);
    apply_console_bus_rack_action(&mut state, &ConsoleBusRackAction::ToggleBypass);
    assert!(!state.bypass_active);
}

#[test]
fn console_bus_rack_offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("CONSOLE_BUS_RACK_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create console bus rack capture dir");
    }

    let cases = [
        (
            "console_bus_rack_dark_1280x800",
            DawThemeId::Dark,
            ConsoleBusRackState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "console_bus_rack_light_1280x800",
            DawThemeId::Light,
            ConsoleBusRackState::demo_full_load(DawThemeId::Light),
        ),
        (
            "console_bus_rack_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            ConsoleBusRackState::demo_tube_ab_compare(DawThemeId::WarmAnalog),
        ),
        (
            "console_bus_rack_high_contrast_1280x800",
            DawThemeId::HighContrast,
            ConsoleBusRackState::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = ConsoleBusRackTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render console bus rack frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONSOLE_BUS_RACK_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_CONSOLE_BUS_RACK_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save console bus rack png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
