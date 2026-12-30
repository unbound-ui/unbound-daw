use serde_json::json;
use unbound_app::ExecutionMode;
use unbound_app::prelude::{AppEvent, AppKey, AppRuntime, Modifiers};
use unbound_daw::app::DawApp;
use unbound_daw::config::LaunchConfig;
use unbound_daw::control::{daw_capability_registry, daw_control_commands};
use unbound_daw::views::command_palette::{
    CommandPaletteTarget, UI_COPY_CATALOG, build_default_command_registry,
};
use unbound_ui::math::Vec2;

#[test]
fn m8_wave3_ctl_schemas_strict_and_delivery_async_job() {
    let cmds = daw_control_commands();
    let m8_prefixes = [
        "daw.hardware_prefs.",
        "daw.archive.",
        "daw.delivery.",
        "daw.m8.delivery.",
        "daw.collab.proposal_",
    ];
    let mut matched = 0usize;
    for spec in &cmds {
        if m8_prefixes.iter().any(|p| spec.name.starts_with(p)) {
            matched += 1;
            assert_eq!(
                spec.params_schema.get("additionalProperties"),
                Some(&json!(false)),
                "missing additionalProperties:false on {}",
                spec.name
            );
        }
    }
    assert!(
        matched >= 20,
        "expected >=20 M8 ctl commands, got {matched}"
    );

    let registry = daw_capability_registry();
    for async_name in ["daw.delivery.run", "daw.m8.delivery.export"] {
        let cap = registry
            .get(async_name)
            .unwrap_or_else(|| panic!("missing {async_name}"));
        assert_eq!(
            cap.execution_mode,
            ExecutionMode::AsyncJob,
            "{async_name} must use ExecutionMode::AsyncJob"
        );
    }
}

#[test]
fn m8_wave3_command_palette_entries_and_shortcuts() {
    let entries = build_default_command_registry();
    let expected = [
        (
            "cmd_open_hardware_prefs",
            CommandPaletteTarget::OpenHardwarePrefs,
        ),
        (
            "cmd_open_project_archive",
            CommandPaletteTarget::OpenProjectArchive,
        ),
        (
            "cmd_open_asset_relocator",
            CommandPaletteTarget::OpenAssetRelocator,
        ),
        (
            "cmd_open_streaming_delivery",
            CommandPaletteTarget::OpenStreamingDelivery,
        ),
        (
            "cmd_open_collab_proposal_review",
            CommandPaletteTarget::OpenCollabProposalReview,
        ),
    ];
    for (id, target) in expected {
        let entry = entries
            .iter()
            .find(|c| c.id == id)
            .unwrap_or_else(|| panic!("missing command palette entry {id}"));
        assert_eq!(entry.target, target);
        assert!(UI_COPY_CATALOG.contains(&entry.title.as_str()));
    }

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);
    assert!(!runtime.application().workspace().layout.hardware_prefs_open);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Character(','),
        pressed: true,
        modifiers: Modifiers {
            ctrl: true,
            ..Modifiers::default()
        },
    });
    assert!(runtime.application().workspace().layout.hardware_prefs_open);
    let report = runtime.frame(1.0 / 60.0);
    assert!(report.primitives > 0);

    let _ = runtime.dispatch(AppEvent::Key {
        key: AppKey::Escape,
        pressed: true,
        modifiers: Modifiers::default(),
    });
    assert!(!runtime.application().workspace().layout.has_open_m8_modal());
}

#[test]
fn m8_wave3_four_domains_ctl_and_archive_metadata_undo() {
    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1440.0, 900.0));
    let _ = runtime.frame(0.0);

    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.hardware_prefs.open", &json!({}))
            .expect("open hardware prefs");
        assert!(app_ref.workspace().layout.hardware_prefs_open);
        let summary = app_ref
            .execute_control(
                state_ref,
                "daw.hardware_prefs.set_sample_rate",
                &json!({ "sample_rate_hz": 48000 }),
            )
            .expect("set sample rate");
        assert_eq!(summary.hardware_sample_rate_hz, 48000);
    }
    let _ = runtime.frame(1.0 / 60.0);
    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.hardware_prefs.close", &json!({}))
            .expect("close hardware prefs");
    }

    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.archive.open", &json!({ "tab": "metadata" }))
            .expect("open project archive");
        assert!(app_ref.workspace().layout.project_archive_open);
        let initial_title = app_ref.workspace().project_archive.metadata.title.clone();
        app_ref
            .execute_control(
                state_ref,
                "daw.archive.metadata_set",
                &json!({ "title": "夜航者母带版", "author": "未央音坊" }),
            )
            .expect("set archive metadata");
        assert_eq!(
            app_ref.workspace().project_archive.metadata.title,
            "夜航者母带版"
        );
        app_ref
            .execute_control(state_ref, "daw.history.undo", &json!({}))
            .expect("undo archive metadata");
        app_ref
            .execute_control(state_ref, "daw.archive.metadata_get", &json!({}))
            .expect("refresh archive metadata after undo");
        assert_eq!(
            app_ref.workspace().project_archive.metadata.title,
            initial_title
        );
    }
    let _ = runtime.frame(1.0 / 60.0);
    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.archive.close", &json!({}))
            .expect("close project archive");
    }

    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.delivery.open", &json!({}))
            .expect("open streaming delivery");
        assert!(app_ref.workspace().layout.streaming_delivery_open);
    }
    let _ = runtime.frame(1.0 / 60.0);
    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.delivery.close", &json!({}))
            .expect("close streaming delivery");
    }

    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        let summary = app_ref
            .execute_control(
                state_ref,
                "daw.collab.proposal_open",
                &json!({ "load_demo_proposals": true }),
            )
            .expect("open collab proposal review");
        assert!(summary.collab_proposal_review_open);
        assert!(summary.collab_proposal_count >= 1);
        let summary = app_ref
            .execute_control(
                state_ref,
                "daw.collab.proposal_audition_slot",
                &json!({ "slot": "proposal_b" }),
            )
            .expect("switch audition slot");
        assert_eq!(summary.collab_proposal_active_slot, "proposal_b");
    }
    let _ = runtime.frame(1.0 / 60.0);
    {
        let (app_ref, state_ref) = runtime.application_and_state_mut();
        app_ref
            .execute_control(state_ref, "daw.collab.proposal_close", &json!({}))
            .expect("close collab proposal review");
        assert!(!app_ref.workspace().layout.has_open_m8_modal());
    }
}
