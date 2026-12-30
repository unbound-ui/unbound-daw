use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_decay_console_ui::copy::{
    UI_COPY_CATALOG, format_fader_value, format_freq_hz, format_overview_badge,
    format_preset_index, format_rt60_seconds,
};
use crate::views::reverb_decay_console_ui::{
    BUILTIN_PRESET_COUNT, CROSSOVER_MIN_GAP_HZ, CompareSlot, ConsoleFaderId,
    FADER_CONSOLE_MAX_PRIMITIVES, FADER_COUNT, FLOORPLAN_BUDGET_PRIMITIVES,
    FOOTER_BAR_MAX_PRIMITIVES, KEY_REVERB_DECAY_CONSOLE_CANVAS, KEY_REVERB_DECAY_CONSOLE_ROOT,
    MAX_REVERB_DECAY_CONSOLE_PRIMITIVES, PRESET_BAR_MAX_PRIMITIVES, RT60_CURVE_MAX_PRIMITIVES,
    ReverbDecayConsoleAction, ReverbDecayConsoleColors, ReverbDecayConsoleHarnessApp,
    ReverbDecayConsoleLayoutMetrics, ReverbDecayConsoleState, ReverbDecayConsoleView,
    Rt60DragHandle, SPATIALREV_COMBINED_MAX_PRIMITIVES, apply_reverb_decay_console_action,
    build_reverb_decay_console_commands, builtin_presets, evaluate_rt60_curve_s, freq_to_x,
    hit_test_action, rt60_to_y,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("reverb_decay_console_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read reverb decay console ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.origin.x < b.origin.x + b.size.x - 0.5
        && a.origin.x + a.size.x > b.origin.x + 0.5
        && a.origin.y < b.origin.y + b.size.y - 0.5
        && a.origin.y + a.size.y > b.origin.y + 0.5
}

fn rect_within(inner: Rect, outer: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 1.0
        && inner.origin.y >= outer.origin.y - 1.0
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 1.0
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 1.0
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
    let hardcoded_rgba8_new = concat!("Rgba8", "::", "new(");
    let hardcoded_rgba8_rgb = concat!("Rgba8", "::", "rgb(");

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
            !content.contains(hardcoded_rgba8_new),
            "hardcoded rgba8 new found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8_rgb),
            "hardcoded rgba8 rgb found in {file_name}"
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
        "SPATIALREV",
        "RFC",
        "DSP",
        "FDN",
        "UPOLS",
        "FFT",
        "ISM",
        "HRTF",
        "Draw2dCommand",
        "Draw2d",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "Rgba",
        "NaN",
        "ADR",
        "JSON",
        "LFO",
        "RT60",
        "IR",
        "Shift",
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

    assert_eq!(format_preset_index(0, BUILTIN_PRESET_COUNT), "01/12");
    assert_eq!(format_rt60_seconds(2.35), "2.35 秒");
    assert_eq!(format_freq_hz(260.0), "260 赫兹");
    assert_eq!(format_freq_hz(4_200.0), "4.2 千赫");
    assert_eq!(
        format_fader_value(ConsoleFaderId::PreDelay, 28.0),
        "28 毫秒"
    );
    assert_eq!(
        format_fader_value(ConsoleFaderId::EarlyLateBalance, 1.5),
        "+1.5 分贝"
    );
    assert_eq!(format_fader_value(ConsoleFaderId::DryWet, 36.0), "36%");
    assert_eq!(
        format_overview_badge(2.35, 28.0, 36.0),
        "中频衰减 2.35 秒 · 预延迟 28 毫秒 · 干湿 36%"
    );
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = ReverbDecayConsoleColors::for_theme(theme_id);
        let text_floor = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= text_floor,
            "text_primary on canvas_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= text_floor,
            "text_primary on panel_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= text_floor,
            "text_primary on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.selection_fill) >= 4.5,
            "text_primary on selection_fill failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 4.5,
            "text_on_accent on accent_primary failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "lcd_digits on lcd_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.curve_stroke, colors.card_bg) >= 3.0,
            "curve_stroke on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.low_band_accent, colors.card_bg) >= 3.0,
            "low_band_accent on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.high_band_accent, colors.card_bg) >= 3.0,
            "high_band_accent on card_bg failed for {theme_id:?}"
        );
        assert!(
            contrast_ratio(colors.xover_line, colors.card_bg) >= 3.0,
            "xover_line on card_bg failed for {theme_id:?}"
        );
    }
}

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    assert_eq!(MAX_REVERB_DECAY_CONSOLE_PRIMITIVES, 1050);
    const _: () = assert!(
        FLOORPLAN_BUDGET_PRIMITIVES + MAX_REVERB_DECAY_CONSOLE_PRIMITIVES
            <= SPATIALREV_COMBINED_MAX_PRIMITIVES
    );
    assert_eq!(
        FLOORPLAN_BUDGET_PRIMITIVES + MAX_REVERB_DECAY_CONSOLE_PRIMITIVES,
        2350
    );

    let viewports = [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)];
    for (w, h) in viewports {
        let bounds = Rect::new(0.0, 0.0, w, h);
        let layout = ReverbDecayConsoleLayoutMetrics::compute(bounds);

        assert!(rect_within(layout.preset_bar_rect, bounds));
        assert!(rect_within(layout.rt60_panel_rect, bounds));
        assert!(rect_within(layout.rt60_plot_rect, layout.rt60_panel_rect));
        assert!(rect_within(layout.fader_panel_rect, bounds));
        assert!(rect_within(layout.footer_rect, bounds));

        assert!(!rects_overlap(
            layout.preset_bar_rect,
            layout.rt60_panel_rect
        ));
        assert!(!rects_overlap(
            layout.rt60_panel_rect,
            layout.fader_panel_rect
        ));
        assert!(!rects_overlap(layout.fader_panel_rect, layout.footer_rect));

        let bar_controls = [
            layout.prev_preset_rect,
            layout.preset_pill_rect,
            layout.next_preset_rect,
            layout.slot_a_rect,
            layout.slot_b_rect,
            layout.copy_slot_rect,
            layout.lock_dry_wet_rect,
            layout.binaural_rect,
            layout.reset_preset_rect,
        ];
        for i in 0..bar_controls.len() {
            assert!(rect_within(bar_controls[i], layout.preset_bar_rect));
            for j in (i + 1)..bar_controls.len() {
                assert!(!rects_overlap(bar_controls[i], bar_controls[j]));
            }
        }

        for i in 0..FADER_COUNT {
            assert!(rect_within(
                layout.fader_strips[i].card_rect,
                layout.fader_panel_rect
            ));
            for j in (i + 1)..FADER_COUNT {
                assert!(!rects_overlap(
                    layout.fader_strips[i].card_rect,
                    layout.fader_strips[j].card_rect
                ));
            }
        }

        for theme_id in DawThemeId::ALL {
            let state = ReverbDecayConsoleState::demo_full_load(theme_id);
            let theme = tokens_for(theme_id);
            let mut cmds = Vec::new();
            let stats = ReverbDecayConsoleView::render_with_stats(&mut cmds, bounds, theme, &state);

            assert!(stats.preset_bar_primitives <= PRESET_BAR_MAX_PRIMITIVES);
            assert!(stats.rt60_curve_primitives <= RT60_CURVE_MAX_PRIMITIVES);
            assert!(stats.fader_console_primitives <= FADER_CONSOLE_MAX_PRIMITIVES);
            assert!(stats.footer_primitives <= FOOTER_BAR_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= MAX_REVERB_DECAY_CONSOLE_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            eprintln!(
                "[PRIMITIVE_STATS] {w}x{h} {theme_id:?}: total={} (preset_bar={}, rt60_curve={}, fader_console={}, footer={})",
                stats.total_primitives,
                stats.preset_bar_primitives,
                stats.rt60_curve_primitives,
                stats.fader_console_primitives,
                stats.footer_primitives
            );

            for cmd in &cmds {
                match *cmd {
                    Draw2dCommand::RoundedRect { rect, .. } => {
                        assert!(
                            rect_within(rect, bounds),
                            "rounded rect out of bounds at {w}x{h}: {rect:?}"
                        );
                    }
                    Draw2dCommand::Circle { center, radius, .. } => {
                        assert!(center.x - radius >= -2.0 && center.x + radius <= w + 2.0);
                        assert!(center.y - radius >= -2.0 && center.y + radius <= h + 2.0);
                    }
                    Draw2dCommand::Line { start, end, .. } => {
                        assert!(start.x >= -2.0 && start.x <= w + 2.0);
                        assert!(start.y >= -2.0 && start.y <= h + 2.0);
                        assert!(end.x >= -2.0 && end.x <= w + 2.0);
                        assert!(end.y >= -2.0 && end.y <= h + 2.0);
                    }
                    _ => {}
                }
            }

            let standalone_cmds =
                build_reverb_decay_console_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(standalone_cmds.len(), stats.total_primitives);
        }
    }
}

#[test]
fn interactive_rt60_nodes_faders_and_ab_preset_bar() {
    assert!(builtin_presets().len() >= 12);
    let mut state = ReverbDecayConsoleState::demo_full_load(DawThemeId::Dark);
    let bounds = Rect::new(0.0, 0.0, 1280.0, 800.0);
    let layout = ReverbDecayConsoleLayoutMetrics::compute(bounds);

    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::SetFaderNorm {
            fader: ConsoleFaderId::DryWet,
            norm: 0.62,
        },
    );
    let locked_dw = state.active_snapshot().params.dry_wet_pct();
    assert!((locked_dw - 62.0).abs() < 0.01);
    assert!(state.lock_dry_wet);

    let next_pt = Vec2::new(
        layout.next_preset_rect.origin.x + 10.0,
        layout.next_preset_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, next_pt),
        Some(ReverbDecayConsoleAction::NextPreset)
    );
    apply_reverb_decay_console_action(&mut state, &ReverbDecayConsoleAction::NextPreset);
    assert_eq!(state.active_snapshot().preset_index, 1);
    assert!((state.active_snapshot().params.dry_wet_pct() - locked_dw).abs() < 0.01);

    let slot_b_pt = Vec2::new(
        layout.slot_b_rect.origin.x + 10.0,
        layout.slot_b_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, slot_b_pt),
        Some(ReverbDecayConsoleAction::SelectCompareSlot(
            CompareSlot::SlotB
        ))
    );
    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::SelectCompareSlot(CompareSlot::SlotB),
    );
    assert_eq!(state.active_slot, CompareSlot::SlotB);
    assert!((state.active_snapshot().params.dry_wet_pct() - locked_dw).abs() < 0.01);

    let lock_pt = Vec2::new(
        layout.lock_dry_wet_rect.origin.x + 10.0,
        layout.lock_dry_wet_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, lock_pt),
        Some(ReverbDecayConsoleAction::ToggleLockDryWet)
    );
    apply_reverb_decay_console_action(&mut state, &ReverbDecayConsoleAction::ToggleLockDryWet);
    assert!(!state.lock_dry_wet);

    let binaural_pt = Vec2::new(
        layout.binaural_rect.origin.x + 10.0,
        layout.binaural_rect.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_action(&state, bounds, binaural_pt),
        Some(ReverbDecayConsoleAction::ToggleBinauralMonitor)
    );
    apply_reverb_decay_console_action(&mut state, &ReverbDecayConsoleAction::ToggleBinauralMonitor);
    assert!(state.binaural_monitor);

    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::SetCrossoverHz {
            is_high: false,
            freq_hz: 9_000.0,
        },
    );
    assert!(
        state.active_snapshot().params.low_crossover_hz + CROSSOVER_MIN_GAP_HZ
            <= state.active_snapshot().params.high_crossover_hz
    );

    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::SetCrossoverHz {
            is_high: true,
            freq_hz: 100.0,
        },
    );
    assert!(
        state.active_snapshot().params.low_crossover_hz + CROSSOVER_MIN_GAP_HZ
            <= state.active_snapshot().params.high_crossover_hz
    );

    let mid_before = state.active_snapshot().params.rt60_mid_s;
    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::DragRt60Node {
            handle: Rt60DragHandle::MidNode,
            delta_s: 1.0,
            fine: true,
        },
    );
    assert!((state.active_snapshot().params.rt60_mid_s - (mid_before + 0.1)).abs() < 0.01);

    let curve_mid = evaluate_rt60_curve_s(&state.active_snapshot().params, 1_000.0);
    assert!(curve_mid.is_finite() && (0.15..=12.0).contains(&curve_mid));

    let fader_norm_before = state
        .active_snapshot()
        .params
        .fader_norm(ConsoleFaderId::ModDepth);
    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::DragFaderDelta {
            fader: ConsoleFaderId::ModDepth,
            delta_norm: 0.5,
            fine: true,
        },
    );
    let fader_norm_after = state
        .active_snapshot()
        .params
        .fader_norm(ConsoleFaderId::ModDepth);
    assert!((fader_norm_after - (fader_norm_before + 0.05).min(1.0)).abs() < 1e-4);

    apply_reverb_decay_console_action(
        &mut state,
        &ReverbDecayConsoleAction::ResetFaderDefault(ConsoleFaderId::ModDepth),
    );
    let expected_default = state
        .active_preset()
        .defaults
        .fader_value(ConsoleFaderId::ModDepth);
    assert!(
        (state
            .active_snapshot()
            .params
            .fader_value(ConsoleFaderId::ModDepth)
            - expected_default)
            .abs()
            < 1e-4
    );

    let plot = layout.rt60_plot_rect;
    let xover_pt = Vec2::new(
        freq_to_x(state.active_snapshot().params.low_crossover_hz, plot),
        rt60_to_y(state.active_snapshot().params.rt60_mid_s, plot),
    );
    assert!(matches!(
        hit_test_action(&state, bounds, xover_pt),
        Some(ReverbDecayConsoleAction::SetCrossoverHz { is_high: false, .. })
            | Some(ReverbDecayConsoleAction::SetRt60Band { .. })
    ));
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("REVERB_DECAY_CONSOLE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create reverb decay console capture dir");
    }

    let mut light_state = ReverbDecayConsoleState::demo_full_load(DawThemeId::Light);
    apply_reverb_decay_console_action(&mut light_state, &ReverbDecayConsoleAction::SelectPreset(1));

    let mut warm_state = ReverbDecayConsoleState::demo_full_load(DawThemeId::WarmAnalog);
    apply_reverb_decay_console_action(
        &mut warm_state,
        &ReverbDecayConsoleAction::SelectCompareSlot(CompareSlot::SlotB),
    );
    apply_reverb_decay_console_action(
        &mut warm_state,
        &ReverbDecayConsoleAction::ToggleBinauralMonitor,
    );

    let mut hc_state = ReverbDecayConsoleState::demo_full_load(DawThemeId::HighContrast);
    apply_reverb_decay_console_action(&mut hc_state, &ReverbDecayConsoleAction::SelectPreset(4));
    apply_reverb_decay_console_action(
        &mut hc_state,
        &ReverbDecayConsoleAction::SelectFader(ConsoleFaderId::HighDamping),
    );

    let cases = [
        (
            "reverb_decay_console_dark_1280x800",
            DawThemeId::Dark,
            ReverbDecayConsoleState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "reverb_decay_console_light_1280x800",
            DawThemeId::Light,
            light_state,
        ),
        (
            "reverb_decay_console_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            warm_state,
        ),
        (
            "reverb_decay_console_high_contrast_1280x800",
            DawThemeId::HighContrast,
            hc_state,
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = ReverbDecayConsoleHarnessApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render reverb decay console frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_REVERB_DECAY_CONSOLE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_REVERB_DECAY_CONSOLE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path)
                .expect("save reverb decay console png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
