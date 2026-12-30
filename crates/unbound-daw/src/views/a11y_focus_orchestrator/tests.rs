use std::collections::BTreeSet;
use std::path::PathBuf;

use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::a11y_focus_orchestrator::{
    FOCUS_WORKSPACE_COUNT, FocusControlRole, FocusKey, FocusKeyEvent, FocusNode, FocusOrchestrator,
    FocusOrchestratorHarnessApp, FocusRingStyle, FocusWorkspace, GridCoord, KeyModifiers,
    MAX_DIAGNOSTIC_CANVAS_PRIMITIVES, MAX_OVERLAY_RING_PRIMITIVES, MIN_FOCUS_TARGET_PX,
    RouteDisposition, UI_COPY_CATALOG, build_focus_ring_overlay_commands,
    build_focus_topology_canvas_commands, enforce_min_focus_target,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn covers_all_eight_workspaces_and_every_node_is_keyboard_reachable() {
    let mut orchestrator = FocusOrchestrator::new(DawThemeId::Dark);
    let covered = orchestrator.graph.covered_workspaces();
    assert_eq!(covered.len(), FOCUS_WORKSPACE_COUNT);
    for ws in FocusWorkspace::ALL {
        assert!(covered.contains(&ws));
    }

    let expected_ids: BTreeSet<String> = orchestrator.graph.tab_order_ids().into_iter().collect();
    assert!(!expected_ids.is_empty());

    let mut visited = BTreeSet::new();
    if let Some(first) = orchestrator.focused_id() {
        visited.insert(first.to_string());
    }
    for _ in 0..expected_ids.len() + 2 {
        let disp = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Tab));
        if let RouteDisposition::FocusMoved { node_id, .. } = disp {
            visited.insert(node_id);
        }
    }
    assert_eq!(visited, expected_ids);
}

#[test]
fn f6_and_shift_f6_cycle_workspaces_skip_collapsed_and_preserve_roving_tabindex() {
    let mut orchestrator = FocusOrchestrator::new(DawThemeId::Dark);

    assert_eq!(orchestrator.active_workspace, FocusWorkspace::Transport);
    let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowRight));
    assert_eq!(orchestrator.focused_id(), Some("transport.stop"));

    orchestrator.set_workspace_visible(FocusWorkspace::Browser, false);
    let disp = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
    assert_eq!(
        disp,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t1_mute".to_string(),
            workspace_changed: true,
        }
    );

    let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowDown));
    assert_eq!(orchestrator.focused_id(), Some("track_list.t2_mute"));

    let back = orchestrator.handle_key_event(FocusKeyEvent::new(FocusKey::F6, KeyModifiers::SHIFT));
    assert_eq!(
        back,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::Transport,
            node_id: "transport.stop".to_string(),
            workspace_changed: true,
        }
    );

    let forward = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
    assert_eq!(
        forward,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t2_mute".to_string(),
            workspace_changed: true,
        }
    );
}

#[test]
fn directional_2d_navigation_home_end_and_shift_fine_numeric_stepping() {
    let mut orchestrator = FocusOrchestrator::new(DawThemeId::WarmAnalog);
    let _ = orchestrator.focus_node("track_list.t1_mute");

    let right = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowRight));
    assert_eq!(
        right,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t1_solo".to_string(),
            workspace_changed: false,
        }
    );

    let down = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowDown));
    assert_eq!(
        down,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t2_solo".to_string(),
            workspace_changed: false,
        }
    );

    let home = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Home));
    assert_eq!(
        home,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t1_mute".to_string(),
            workspace_changed: false,
        }
    );

    let end = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::End));
    assert_eq!(
        end,
        RouteDisposition::FocusMoved {
            workspace: FocusWorkspace::TrackList,
            node_id: "track_list.t2_solo".to_string(),
            workspace_changed: false,
        }
    );

    let _ = orchestrator.focus_node("mixer.ch1_fader");
    let coarse = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowUp));
    assert_eq!(
        coarse,
        RouteDisposition::NumericAdjusted {
            node_id: "mixer.ch1_fader".to_string(),
            formatted_value: "-5.0 分贝".to_string(),
            fine: false,
        }
    );

    let fine =
        orchestrator.handle_key_event(FocusKeyEvent::new(FocusKey::ArrowUp, KeyModifiers::SHIFT));
    assert_eq!(
        fine,
        RouteDisposition::NumericAdjusted {
            node_id: "mixer.ch1_fader".to_string(),
            formatted_value: "-4.9 分贝".to_string(),
            fine: true,
        }
    );
}

#[test]
fn nested_modal_trap_stack_blocks_f6_cycles_inside_and_restores_focus_on_escape() {
    let mut orchestrator = FocusOrchestrator::new(DawThemeId::Dark);
    let _ = orchestrator.focus_node("piano_roll.note2");
    assert_eq!(orchestrator.active_workspace, FocusWorkspace::PianoRoll);

    let modal_rect = Rect::new(0.0, 0.0, 120.0, 30.0);
    assert!(orchestrator.graph.register_node(FocusNode::new(
        "modal.export.format",
        FocusWorkspace::BottomDrawer,
        "导出格式选择",
        FocusControlRole::MenuItem,
        GridCoord::new(0, 0),
        modal_rect,
    )));
    assert!(orchestrator.graph.register_node(FocusNode::new(
        "modal.export.confirm",
        FocusWorkspace::BottomDrawer,
        "确认导出",
        FocusControlRole::Button,
        GridCoord::new(1, 0),
        modal_rect,
    )));
    assert!(orchestrator.graph.register_node(FocusNode::new(
        "modal.overwrite.yes",
        FocusWorkspace::BottomDrawer,
        "覆盖同名文件",
        FocusControlRole::Button,
        GridCoord::new(0, 0),
        modal_rect,
    )));

    let entered_outer = orchestrator.push_trap(
        "export_dialog",
        "音频导出设置",
        vec![
            "modal.export.format".to_string(),
            "modal.export.confirm".to_string(),
        ],
    );
    assert_eq!(
        entered_outer,
        RouteDisposition::ModalTrapEntered {
            trap_id: "export_dialog".to_string(),
            focused_node_id: "modal.export.format".to_string(),
        }
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::F6)),
        RouteDisposition::NoOp
    );

    let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Tab));
    assert_eq!(orchestrator.focused_id(), Some("modal.export.confirm"));
    let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Tab));
    assert_eq!(orchestrator.focused_id(), Some("modal.export.format"));

    let _ = orchestrator.push_trap(
        "overwrite_confirm",
        "覆盖确认",
        vec!["modal.overwrite.yes".to_string()],
    );
    assert_eq!(orchestrator.trap_depth(), 2);
    assert_eq!(orchestrator.focused_id(), Some("modal.overwrite.yes"));

    let exit_inner = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Escape));
    assert_eq!(
        exit_inner,
        RouteDisposition::ModalTrapExited {
            trap_id: "overwrite_confirm".to_string(),
            restored_workspace: FocusWorkspace::PianoRoll,
            restored_node_id: Some("modal.export.format".to_string()),
        }
    );
    assert_eq!(orchestrator.trap_depth(), 1);

    let exit_outer = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Escape));
    assert_eq!(
        exit_outer,
        RouteDisposition::ModalTrapExited {
            trap_id: "export_dialog".to_string(),
            restored_workspace: FocusWorkspace::PianoRoll,
            restored_node_id: Some("piano_roll.note2".to_string()),
        }
    );
    assert_eq!(orchestrator.trap_depth(), 0);
    assert_eq!(orchestrator.active_workspace, FocusWorkspace::PianoRoll);
    assert_eq!(orchestrator.focused_id(), Some("piano_roll.note2"));
}

#[test]
fn text_input_single_key_suppression_guard_blocks_plain_keys_and_allows_cmd_and_escape() {
    let mut orchestrator = FocusOrchestrator::new(DawThemeId::Light);

    let _ = orchestrator.focus_node("transport.play");
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Space)),
        RouteDisposition::PassThroughShortcut
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Character('r'))),
        RouteDisposition::PassThroughShortcut
    );

    let _ = orchestrator.focus_node("inspector.name");
    assert!(orchestrator.is_text_input_focused());
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Space)),
        RouteDisposition::SuppressedForTextInput {
            node_id: "inspector.name".to_string(),
        }
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Character('m'))),
        RouteDisposition::SuppressedForTextInput {
            node_id: "inspector.name".to_string(),
        }
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::new(
            FocusKey::Character('s'),
            KeyModifiers::CTRL
        )),
        RouteDisposition::PassThroughCommand
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::new(
            FocusKey::Character('z'),
            KeyModifiers::META
        )),
        RouteDisposition::PassThroughCommand
    );
    assert_eq!(
        orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::Escape)),
        RouteDisposition::PassThroughCommand
    );
}

#[test]
fn four_theme_focus_ring_contrast_min_target_and_primitive_budgets() {
    let tiny = enforce_min_focus_target(Rect::new(10.0, 10.0, 12.0, 14.0));
    assert!(tiny.size.x >= MIN_FOCUS_TARGET_PX);
    assert!(tiny.size.y >= MIN_FOCUS_TARGET_PX);

    for theme_id in DawThemeId::ALL {
        let style = FocusRingStyle::from_theme(theme_id);
        assert!(
            style.meets_contrast_threshold(),
            "theme {:?} ring contrast failed: inner={:.2}, zone={:.2}, node={:.2}, min={:.2}",
            theme_id,
            style.outer_vs_inner_contrast(),
            style.outer_vs_zone_contrast(),
            style.outer_vs_node_contrast(),
            style.min_required_contrast()
        );

        let overlay_cmds = build_focus_ring_overlay_commands(tiny, theme_id, 4.0);
        assert!(!overlay_cmds.is_empty());
        assert!(overlay_cmds.len() <= MAX_OVERLAY_RING_PRIMITIVES);

        let orchestrator = FocusOrchestrator::new(theme_id);
        let canvas_cmds =
            build_focus_topology_canvas_commands(&orchestrator, Vec2::new(1256.0, 696.0), theme_id);
        assert!(!canvas_cmds.is_empty());
        assert!(canvas_cmds.len() <= MAX_DIAGNOSTIC_CANVAS_PRIMITIVES);
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("A11Y", "-W"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("A", "DR"),
        concat!("TO", "DO"),
        concat!("BTree", "Map"),
        concat!("Hash", "Map"),
        concat!("Draw", "2d"),
        concat!("Rgba", "8"),
        concat!("View", "Builder"),
        concat!("Tab", "index"),
        concat!("Rov", "ing"),
        concat!("Orchestr", "ator"),
        concat!("Mod", "al"),
        concat!("Offscreen", "TestHarness"),
        concat!("F", "6"),
        concat!("Es", "c"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}

#[test]
fn focus_orchestrator_offscreen_render_dark_and_light_at_standard_and_narrow_viewports() {
    let out_dir = std::env::var_os("UNBOUND_A11Y_FOCUS_SCREENSHOT_DIR").map(PathBuf::from);
    if let Some(dir) = &out_dir {
        std::fs::create_dir_all(dir).expect("create screenshot dir");
    }

    let viewports = [
        ("1280x800", 1280u32, 800u32, 1.0_f32),
        ("1024x720", 1024u32, 720u32, 1.0_f32),
    ];

    for (vp_slug, width, height, scale) in viewports {
        let mut rendered_samples = Vec::new();
        for (theme_kind, theme_id, theme_slug) in [
            (ThemeKind::Dark, DawThemeId::Dark, "dark"),
            (ThemeKind::Light, DawThemeId::Light, "light"),
        ] {
            let mut orchestrator = FocusOrchestrator::new(theme_id);
            let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
            let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::F6));
            let _ = orchestrator.handle_key_event(FocusKeyEvent::plain(FocusKey::ArrowRight));
            let app =
                FocusOrchestratorHarnessApp::new(orchestrator, width as f32, height as f32, scale);
            let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
                continue;
            };
            harness.runtime_mut().set_theme(theme_kind);
            let img = harness.render_frame(0.0).expect("render offscreen frame");
            let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
            assert!(!img.region_is_uniform(full_rect));

            if let Some(dir) = &out_dir {
                let png_path = dir.join(format!(
                    "a11y-focus-orchestrator-{vp_slug}-{theme_slug}.png"
                ));
                img.save_png(&png_path).expect("save preview png");
            }

            let mut sample_pixels = Vec::with_capacity(64);
            for gy in 0..8 {
                for gx in 0..8 {
                    let px = (gx * width / 8).min(width.saturating_sub(1));
                    let py = (gy * height / 8).min(height.saturating_sub(1));
                    sample_pixels.push(img.pixel(px, py));
                }
            }
            rendered_samples.push(sample_pixels);
        }
        if rendered_samples.len() == 2 {
            assert_ne!(
                rendered_samples[0], rendered_samples[1],
                "dark and light renders must differ visually for {vp_slug}"
            );
        }
    }
}
