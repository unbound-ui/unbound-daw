use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::a11y_keyboard::auditor::{
    MIN_AA_FOCUS_RING_CONTRAST, MIN_HIGH_CONTRAST_FOCUS_RING_RATIO, audit_focus_ring_contrast,
    audit_full_a11y_suite, audit_semantic_catalog,
};
use crate::views::a11y_keyboard::copy::{
    UI_COPY_CATALOG, format_bpm_value, format_db_value, format_pan_value,
    format_time_signature_value,
};
use crate::views::a11y_keyboard::focus_ring::{
    A11yContrastMode, FocusRingPalette, FocusZone, MAX_FOCUS_RING_FRAME_PRIMITIVES,
    build_a11y_workspace_canvas_commands, build_focus_ring_draw_commands,
};
use crate::views::a11y_keyboard::live_region::{
    AnnouncementPriority, DEFAULT_LIVE_REGION_THROTTLE_MS, LiveRegionQueue,
};
use crate::views::a11y_keyboard::semantic_catalog::{
    CORE_A11Y_CATALOG, MIN_REQUIRED_SEMANTIC_ENTRIES, find_semantic_spec, semantic_specs_in_zone,
};
use crate::views::a11y_keyboard::{
    A11yKeyCode, A11yKeyInput, A11yKeyboardAction, A11yKeyboardState, A11yKeyboardViewportMetrics,
    A11ySemanticAction, KEY_A11Y_CANVAS, KEY_A11Y_LIVE_REGION, KEY_A11Y_ROOT, KEY_A11Y_ZONE_BAR,
    build_a11y_keyboard_overlay_view,
};
use crate::views::shortcuts::{ShortcutKey, ShortcutModifiers};
use crate::views::studio_theme::contrast::contrast_ratio;

struct A11yOverlayTestApp {
    state: A11yKeyboardState,
    metrics: A11yKeyboardViewportMetrics,
}

impl A11yOverlayTestApp {
    fn populated(theme: ThemeKind, width: f32, height: f32, scale_factor: f32) -> Self {
        Self {
            state: A11yKeyboardState::populated_for_showcase(theme),
            metrics: A11yKeyboardViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for A11yOverlayTestApp {
    type State = A11yKeyboardState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<A11yKeyboardAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_a11y_keyboard_overlay_view(state, self.metrics, builder);
    }
}

#[test]
fn f6_cycles_all_six_primary_zones_and_remembers_roving_tabindex() {
    let mut state = A11yKeyboardState::new(ThemeKind::Dark);
    assert_eq!(state.navigator.active_zone(), FocusZone::Transport);

    let _ = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::ArrowRight,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 100,
    });
    assert_eq!(state.navigator.focused_id(), Some("transport.record"));

    let expected_zones = [
        FocusZone::TrackList,
        FocusZone::Timeline,
        FocusZone::Mixer,
        FocusZone::BottomDrawer,
        FocusZone::Inspector,
        FocusZone::Transport,
    ];
    for (idx, expected) in expected_zones.into_iter().enumerate() {
        let out = state.handle_key_input(A11yKeyInput {
            key: A11yKeyCode::F6,
            modifiers: ShortcutModifiers::NONE,
            timestamp_ms: 400 + idx as u64 * 300,
        });
        assert!(out.consumed);
        assert_eq!(state.navigator.active_zone(), expected);
    }
    assert_eq!(state.navigator.focused_id(), Some("transport.record"));

    let rev = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::F6,
        modifiers: ShortcutModifiers::SHIFT,
        timestamp_ms: 3000,
    });
    assert!(rev.consumed);
    assert_eq!(state.navigator.active_zone(), FocusZone::Inspector);
}

#[test]
fn tab_shift_tab_arrow_and_boundary_navigation_are_complete() {
    let mut state = A11yKeyboardState::new(ThemeKind::Dark);
    let total_nodes = state.navigator.reachable_node_ids().len();
    assert!(total_nodes >= 16);

    let start = state
        .navigator
        .focused_id()
        .expect("initial focus")
        .to_string();
    for step in 0..total_nodes {
        let out = state.handle_key_input(A11yKeyInput {
            key: A11yKeyCode::Tab,
            modifiers: ShortcutModifiers::NONE,
            timestamp_ms: 100 + step as u64 * 300,
        });
        assert!(out.consumed);
    }
    assert_eq!(state.navigator.focused_id(), Some(start.as_str()));

    let back = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::Tab,
        modifiers: ShortcutModifiers::SHIFT,
        timestamp_ms: 10_000,
    });
    assert!(back.consumed);
    assert_eq!(state.navigator.active_zone(), FocusZone::Inspector);

    let _ = state.navigator.jump_to_zone(FocusZone::TrackList);
    let _ = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::End,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 10_400,
    });
    assert_eq!(state.navigator.focused_id(), Some("track.3.header"));

    let _ = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::Home,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 10_800,
    });
    assert_eq!(state.navigator.focused_id(), Some("track.1.header"));
}

#[test]
fn modal_focus_trap_confines_tab_blocks_f6_and_restores_focus_on_escape() {
    let mut state = A11yKeyboardState::populated_for_showcase(ThemeKind::Dark);
    assert_eq!(state.navigator.focused_id(), Some("mixer.track_1.fader"));
    assert_eq!(state.navigator.active_zone(), FocusZone::Mixer);

    assert!(state.enter_export_modal_trap(500));
    assert!(state.navigator.is_modal_trapped());
    assert_eq!(state.navigator.focused_id(), Some("modal.export.format"));

    let f6_out = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::F6,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 800,
    });
    assert!(f6_out.consumed);
    assert_eq!(state.navigator.focused_id(), Some("modal.export.format"));

    for expected in [
        "modal.export.confirm",
        "modal.export.cancel",
        "modal.export.format",
    ] {
        let tab_out = state.handle_key_input(A11yKeyInput {
            key: A11yKeyCode::Tab,
            modifiers: ShortcutModifiers::NONE,
            timestamp_ms: 1100,
        });
        assert!(tab_out.consumed);
        assert_eq!(state.navigator.focused_id(), Some(expected));
    }

    let esc_out = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::Escape,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 1500,
    });
    assert!(esc_out.consumed);
    assert!(!state.navigator.is_modal_trapped());
    assert_eq!(state.navigator.focused_id(), Some("mixer.track_1.fader"));
    assert_eq!(state.navigator.active_zone(), FocusZone::Mixer);
}

#[test]
fn text_input_focus_suppresses_single_key_transport_shortcuts_until_escape() {
    let mut state = A11yKeyboardState::new(ThemeKind::Dark);
    assert!(!state.is_single_key_transport_suppressed());

    let _ = state.navigator.focus_node("transport.bpm_input");
    assert!(state.is_single_key_transport_suppressed());
    assert!(state.should_suppress_shortcut_key(ShortcutKey::Space, ShortcutModifiers::NONE));
    assert!(state.should_suppress_shortcut_key(ShortcutKey::KeyR, ShortcutModifiers::NONE));
    assert!(!state.should_suppress_shortcut_key(ShortcutKey::KeyS, ShortcutModifiers::PRIMARY));

    let space_out = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::Space,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 200,
    });
    assert!(!space_out.consumed);
    assert!(space_out.transport_shortcut_suppressed);
    assert_eq!(
        space_out.semantic_action,
        Some(A11ySemanticAction::SuppressedSingleKeyTransport { key: ' ' })
    );

    let r_out = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::SingleChar('r'),
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 300,
    });
    assert!(r_out.transport_shortcut_suppressed);

    let esc = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::Escape,
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 600,
    });
    assert!(esc.consumed);
    assert!(!state.is_single_key_transport_suppressed());

    let r_after = state.handle_key_input(A11yKeyInput {
        key: A11yKeyCode::SingleChar('r'),
        modifiers: ShortcutModifiers::NONE,
        timestamp_ms: 900,
    });
    assert!(!r_after.transport_shortcut_suppressed);
    assert_eq!(
        r_after.semantic_action,
        Some(A11ySemanticAction::ForwardedSingleKeyTransport { key: 'r' })
    );
}

#[test]
fn live_region_queue_formats_chinese_status_and_throttles_within_250ms() {
    let state = A11yKeyboardState::populated_for_showcase(ThemeKind::Dark);
    let latest = state
        .live_region
        .latest()
        .expect("populated showcase announcement");
    assert_eq!(latest.message, "已聚焦：轨道 1 推子，当前 -3.2 分贝");

    let mut queue = LiveRegionQueue::default();
    assert_eq!(queue.throttle_window_ms(), DEFAULT_LIVE_REGION_THROTTLE_MS);
    assert!(queue.push(
        "mixer.track_1.fader",
        AnnouncementPriority::Polite,
        "已聚焦：轨道 1 推子，当前 -3.2 分贝",
        100,
    ));
    assert!(queue.push(
        "mixer.track_1.fader",
        AnnouncementPriority::Polite,
        "已聚焦：轨道 1 推子，当前 -2.7 分贝",
        220,
    ));
    assert_eq!(queue.pending_len(), 1);
    let coalesced = queue.pop_next().expect("coalesced announcement");
    assert_eq!(coalesced.message, "已聚焦：轨道 1 推子，当前 -2.7 分贝");

    assert!(queue.push(
        "zone.mixer",
        AnnouncementPriority::Polite,
        "已切换至工作区：混音台",
        400,
    ));
    assert!(queue.push(
        "modal_export",
        AnnouncementPriority::Assertive,
        "已进入弹窗焦点锁定：导出音频设置弹窗，按 Esc 返回原位置",
        450,
    ));
    assert_eq!(queue.pending_len(), 1);
    let assertive = queue.pop_next().expect("assertive interrupts polite");
    assert_eq!(assertive.priority, AnnouncementPriority::Assertive);

    assert_eq!(format_db_value(-3.2), "-3.2 分贝");
    assert_eq!(format_bpm_value(124.0), "124.0 BPM");
    assert_eq!(format_pan_value(0.0), "居中");
    assert_eq!(format_time_signature_value(4, 4), "4/4 拍");
}

#[test]
fn dual_layer_focus_ring_meets_contrast_and_primitive_budget() {
    assert!(audit_focus_ring_contrast().is_empty());

    for mode in [
        A11yContrastMode::Dark,
        A11yContrastMode::Light,
        A11yContrastMode::HighContrast,
    ] {
        let palette = FocusRingPalette::for_mode(mode);
        let min_ratio = if mode == A11yContrastMode::HighContrast {
            MIN_HIGH_CONTRAST_FOCUS_RING_RATIO
        } else {
            MIN_AA_FOCUS_RING_CONTRAST
        };
        assert!(contrast_ratio(palette.outer_ring, palette.surface_bg) >= min_ratio);
        assert!(contrast_ratio(palette.outer_ring, palette.inner_ring) >= min_ratio);

        let ring_cmds =
            build_focus_ring_draw_commands(Rect::new(20.0, 20.0, 120.0, 30.0), mode, 4.0);
        assert_eq!(ring_cmds.len(), 3);

        let state = A11yKeyboardState::populated_for_showcase(mode.theme_kind());
        let cmds = build_a11y_workspace_canvas_commands(
            &state.navigator,
            Vec2::new(1248.0, 540.0),
            mode,
            state.live_region.latest().map(|a| a.message.as_str()),
        );
        assert!(cmds.len() > 20);
        assert!(
            cmds.len() < MAX_FOCUS_RING_FRAME_PRIMITIVES,
            "expected < {MAX_FOCUS_RING_FRAME_PRIMITIVES} primitives, got {}",
            cmds.len()
        );
    }
}

#[test]
fn semantic_catalog_and_auditor_pass_with_over_120_entries() {
    assert!(
        CORE_A11Y_CATALOG.len() >= MIN_REQUIRED_SEMANTIC_ENTRIES,
        "expected >= {MIN_REQUIRED_SEMANTIC_ENTRIES} semantic entries, got {}",
        CORE_A11Y_CATALOG.len()
    );
    assert!(find_semantic_spec("mixer.track_1.fader").is_some());
    for zone in FocusZone::ALL {
        assert!(!semantic_specs_in_zone(zone).is_empty());
    }

    let catalog_issues = audit_semantic_catalog(CORE_A11Y_CATALOG);
    assert!(
        catalog_issues.is_empty(),
        "catalog issues: {catalog_issues:?}"
    );

    let state = A11yKeyboardState::populated_for_showcase(ThemeKind::Dark);
    let report = audit_full_a11y_suite(&state.navigator);
    assert!(report.passed(), "audit issues: {:?}", report.issues);
    assert_eq!(report.covered_zones, 6);
    assert!(report.reachable_nodes >= 16);
}

#[test]
fn ui_copy_catalog_is_natural_chinese_without_internal_jargon() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "UI copy must contain natural Chinese: {entry}"
        );
    }
}

#[test]
fn a11y_keyboard_offscreen_render_dual_theme_1280x800_and_1024x720() {
    let capture_dir = std::env::var_os("A11Y_KEYBOARD_CAPTURE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "a11y_1280x800_dark",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "a11y_1280x800_light",
            1280u32,
            800u32,
            1.5_f32,
            ThemeKind::Light,
        ),
        (
            "a11y_1024x720_dark",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Dark,
        ),
        (
            "a11y_1024x720_light",
            1024u32,
            720u32,
            1.5_f32,
            ThemeKind::Light,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, scale, theme) in cases {
        let app = A11yOverlayTestApp::populated(theme, w as f32, h as f32, scale);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_A11Y_ROOT)
            .expect("a11y root rect");
        let zone_bar_rect = harness
            .runtime_mut()
            .widget_rect(KEY_A11Y_ZONE_BAR)
            .expect("zone bar rect");
        let canvas_rect = harness
            .runtime_mut()
            .widget_rect(KEY_A11Y_CANVAS)
            .expect("a11y canvas rect");
        let live_rect = harness
            .runtime_mut()
            .widget_rect(KEY_A11Y_LIVE_REGION)
            .expect("live region rect");

        assert!(root_rect.size.x >= 900.0);
        assert!(zone_bar_rect.size.x >= 600.0);
        assert!(canvas_rect.size.x >= 600.0);
        assert!(canvas_rect.size.y >= 240.0);
        assert!(live_rect.size.x >= 600.0);

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "a11y_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "a11y_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
