use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;
use unbound_app::capability::{
    CAPABILITY_THEME_DIAGNOSTICS, CAPABILITY_THEME_GET, CAPABILITY_THEME_PATCH,
    CAPABILITY_THEME_RESET,
};
use unbound_app::prelude::{AppRuntime, DirtyFlags};
use unbound_app::theme_persistence::{
    ThemeLoadStatus, ThemePersistenceError, write_theme_json_atomic,
};
use unbound_app::{CommandRisk, InvocationActor, InvocationContext};
use unbound_daw::app::DawApp;
use unbound_daw::app::theme_host::{
    DawThemeHost, DawThemePreset, OwnedFloatingWindowKind, OwnedFloatingWindowSpec,
};
use unbound_daw::config::{LaunchConfig, parse_launch_config, parse_theme_value};
use unbound_daw::control::{daw_capability_registry, is_theme_capability, theme_label};
use unbound_ui::math::Vec2;
use unbound_ui::platform::WindowId;
use unbound_ui::theme::{
    CURRENT_THEME_SCHEMA_VERSION, DEFAULT_SLIDER_COALESCE_WINDOW_MS, DIAG_L1_TEXT_CONTRAST,
    FLOATING_BLUR_MAX, SurfaceStyle, ThemeDirtyFlags, ThemeKind, Token,
};
use unbound_ui::theme_editor::{
    PaletteOverrideSlot, SLIDER_BLUR_RADIUS_MAX, SLIDER_BLUR_RADIUS_MIN, ThemeEditorAction,
    ThemeEditorApp, ThemeEditorController,
};

fn unique_test_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "unbound_daw_m5_theme_host_{tag}_{}_{seq}",
        std::process::id()
    ))
}

#[test]
fn resolved_theme_ssot_and_color_only_zero_relayout_fast_path() {
    let dir = unique_test_dir("zero_relayout");
    let path = dir.join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    let app = DawApp::new(LaunchConfig::default()).expect("init daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut host = DawThemeHost::new(ThemeKind::Dark, &path);

    let _ = host.sync_runtime(&mut runtime);
    assert!(runtime.context().resolved_theme().is_some());
    let _ = runtime.frame(0.0);
    let _ = runtime.context_mut().take_pending_dirty_flags();

    let mut overrides = BTreeMap::new();
    overrides.insert("PRIMARY".to_owned(), [0.22, 0.72, 0.94, 1.0]);
    let outcome = host
        .apply_color_only_patch(Some([0.22, 0.72, 0.94, 1.0]), overrides)
        .expect("color-only patch should succeed");
    assert!(outcome.changed);
    assert!(
        outcome
            .dirty_flags
            .contains(ThemeDirtyFlags::VISUAL_UNIFORM)
    );
    assert!(
        !outcome
            .dirty_flags
            .contains(ThemeDirtyFlags::LAYOUT_METRICS)
    );

    let app_dirty = host.sync_runtime(&mut runtime);
    assert!(app_dirty.contains(DirtyFlags::THEME_LUT));
    assert!(app_dirty.contains(DirtyFlags::PAINT));
    assert!(!app_dirty.contains(DirtyFlags::LAYOUT));

    let pending = runtime.context_mut().take_pending_dirty_flags();
    assert!(!pending.contains(DirtyFlags::LAYOUT));
    assert!(runtime.context().resolved_theme().is_some());
    assert_eq!(
        runtime
            .context()
            .active_palette()
            .color(Token::PRIMARY)
            .a
            .round(),
        1.0
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_persistence_atomic_roundtrip_debounce_corrupt_quarantine_and_future_guard() {
    let dir = unique_test_dir("persistence");
    let path = dir.join("nested").join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    let mut host = DawThemeHost::new(ThemeKind::Dark, &path);
    let _ = host
        .apply_preset(DawThemePreset::FloatingGlass)
        .expect("apply floating glass preset");
    assert!(host.persistence().has_pending_save());

    let report = host.save_now().expect("atomic theme save should succeed");
    assert!(report.bytes_written > 0);
    assert!(!host.persistence().has_pending_save());

    let parent = path.parent().expect("parent dir");
    let has_tmp = fs::read_dir(parent)
        .expect("read parent")
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().contains(".tmp."));
    assert!(!has_tmp);

    let reloaded = DawThemeHost::new(ThemeKind::Dark, &path);
    let load_outcome = reloaded.last_load_outcome().expect("should have loaded");
    assert_eq!(load_outcome.status, ThemeLoadStatus::Loaded);
    assert!(!load_outcome.write_protected);
    let loaded_file = reloaded.store().current_file().expect("current file");
    assert_eq!(loaded_file.meta.id, DawThemePreset::FloatingGlass.slug());
    assert_eq!(loaded_file.overlays.blur_radius, Some(30.0));

    write_theme_json_atomic(
        &path,
        r#"{"schema_version": 1, "meta": {"id": "wild", "name": "极端测试"}, "overlays": {"blur_radius": 999.0}}"#,
    )
    .expect("write clamped fixture");
    let mut clamp_host = DawThemeHost::new(ThemeKind::Dark, &path);
    let clamp_outcome = clamp_host.reload_from_disk();
    assert_eq!(clamp_outcome.status, ThemeLoadStatus::Loaded);
    assert!(clamp_outcome.was_clamped);
    assert_eq!(
        clamp_host
            .store()
            .current_file()
            .expect("clamped file")
            .overlays
            .blur_radius,
        Some(FLOATING_BLUR_MAX)
    );

    write_theme_json_atomic(&path, "{ invalid json !!!").expect("write corrupt");
    let corrupt_outcome = clamp_host.reload_from_disk();
    assert!(matches!(
        corrupt_outcome.status,
        ThemeLoadStatus::FallbackCorrupt { .. }
    ));
    assert!(clamp_host.persistence().corrupt_backup_path().exists());

    let future_version = CURRENT_THEME_SCHEMA_VERSION + 5;
    let future_json = format!(
        r#"{{"schema_version": {future_version}, "meta": {{"id": "future", "name": "未来主题"}}}}"#
    );
    write_theme_json_atomic(&path, &future_json).expect("write future theme");
    let mut future_host = DawThemeHost::new(ThemeKind::Dark, &path);
    let future_outcome = future_host.reload_from_disk();
    assert!(future_outcome.write_protected);
    assert!(matches!(
        future_outcome.status,
        ThemeLoadStatus::FallbackFutureVersion { found, .. } if found == future_version
    ));
    let save_err = future_host
        .save_now()
        .expect_err("future schema version must block overwrite");
    assert!(matches!(
        save_err,
        ThemePersistenceError::FutureVersionWriteProtected { found, .. } if found == future_version
    ));
    assert_eq!(
        fs::read_to_string(&path).expect("future json preserved"),
        future_json
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn high_contrast_and_transparency_off_l2_hard_degradation_guard() {
    let dir = unique_test_dir("a11y_l2");
    let path = dir.join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(parse_theme_value("dark"), Ok(ThemeKind::Dark));
    assert_eq!(parse_theme_value("light"), Ok(ThemeKind::Light));
    assert_eq!(
        parse_theme_value("high-contrast"),
        Ok(ThemeKind::HighContrast)
    );
    assert_eq!(
        parse_theme_value("high_contrast"),
        Ok(ThemeKind::HighContrast)
    );
    assert_eq!(theme_label(ThemeKind::Dark), "dark");
    assert_eq!(theme_label(ThemeKind::Light), "light");
    assert_eq!(theme_label(ThemeKind::HighContrast), "high-contrast");

    let cfg_env = parse_launch_config(["unbound-daw"], Some("high-contrast"))
        .expect("parse env high-contrast");
    assert_eq!(cfg_env.theme, ThemeKind::HighContrast);
    let cfg_cli = parse_launch_config(["unbound-daw", "--theme", "high-contrast"], Some("dark"))
        .expect("parse cli high-contrast");
    assert_eq!(cfg_cli.theme, ThemeKind::HighContrast);

    let app = DawApp::new(cfg_cli).expect("init high-contrast daw app");
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut host = DawThemeHost::new(ThemeKind::HighContrast, &path);
    let _ = runtime.set_theme(ThemeKind::HighContrast);
    let _ = host.sync_runtime(&mut runtime);

    assert_eq!(runtime.context().theme(), ThemeKind::HighContrast);
    assert_eq!(runtime.context().surface_style(), SurfaceStyle::Solid);
    assert_eq!(
        runtime.context().floating_surface().effective_style,
        SurfaceStyle::Solid
    );

    let inv_ctx = InvocationContext::new(InvocationActor::Agent, "req-hc-acrylic-attempt");
    let patch_resp = host
        .invoke_theme_capability(
            CAPABILITY_THEME_PATCH,
            &inv_ctx,
            json!({
                "intents": { "surface_style": "Acrylic" },
                "overlays": { "surface_opacity": 0.45, "blur_radius": 32.0 }
            }),
        )
        .expect("patch succeeds with l2 degradation");
    assert_eq!(patch_resp["accessibility"]["l2_hard_degraded"], json!(true));
    assert_eq!(
        patch_resp["resolved"]["surface"]["effective_style"],
        json!("Solid")
    );
    let _ = host.sync_runtime(&mut runtime);
    assert_eq!(runtime.context().surface_style(), SurfaceStyle::Solid);
    assert_eq!(
        runtime.context().floating_surface().effective_style,
        SurfaceStyle::Solid
    );

    let _ = host.set_theme_kind(ThemeKind::Dark, false);
    runtime.context_mut().set_theme(ThemeKind::Dark);
    runtime.context_mut().set_transparency_enabled(false);
    runtime.application_and_state_mut().1.theme = ThemeKind::Dark;
    let _ = host.sync_runtime(&mut runtime);
    assert_eq!(runtime.context().surface_style(), SurfaceStyle::Solid);
    assert_eq!(
        runtime.context().floating_surface().effective_style,
        SurfaceStyle::Solid
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_editor_safe_theme_isolation_singleton_force_active_and_300ms_undo_coalesce() {
    let dir = unique_test_dir("editor_owned");
    let path = dir.join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    let mut host = DawThemeHost::new(ThemeKind::Dark, &path);
    let owner = WindowId(1001);

    let (editor_cfg_1, created_1) = host.open_theme_editor(Some(owner));
    assert!(created_1);
    assert_eq!(editor_cfg_1.owner, Some(owner));
    assert!(editor_cfg_1.title.contains("主题编辑器"));
    assert!(host.is_theme_editor_open());

    let (editor_cfg_2, created_2) = host.open_theme_editor(Some(owner));
    assert!(!created_2);
    assert_eq!(editor_cfg_2.owner, Some(owner));

    assert!(host.force_active_preview());
    host.set_force_active_preview(false);
    assert!(!host.force_active_preview());
    host.set_force_active_preview(true);
    assert!(host.force_active_preview());

    let mixer_spec = OwnedFloatingWindowSpec::detached_mixer();
    let (mixer_cfg, mixer_created) = host
        .owned_windows_mut()
        .request_open(&mixer_spec, Some(owner));
    assert!(mixer_created);
    assert_eq!(mixer_cfg.owner, Some(owner));
    assert!(mixer_cfg.title.contains("独立混音台"));

    let piano_spec = OwnedFloatingWindowSpec::detached_piano_roll();
    let (piano_cfg, piano_created) = host
        .owned_windows_mut()
        .request_open(&piano_spec, Some(owner));
    assert!(piano_created);
    assert_eq!(piano_cfg.owner, Some(owner));
    assert!(piano_cfg.title.contains("独立钢琴卷帘"));
    assert_eq!(host.owned_windows().open_count(), 3);

    let bridge = host.editor_bridge();
    let mut editor_rt =
        AppRuntime::new(ThemeEditorApp::new(bridge.clone()), Vec2::new(460.0, 760.0));
    DawThemeHost::prepare_safe_editor_context(editor_rt.context_mut(), ThemeKind::Dark);
    let editor_report = editor_rt.frame(1.0 / 60.0);
    assert!(editor_report.primitives > 0);
    assert!(editor_rt.context().custom_palettes().is_none());
    assert!(editor_rt.context().resolved_theme().is_none());

    let mut controller = ThemeEditorController::new(bridge);
    for i in 0..20_u64 {
        let value = SLIDER_BLUR_RADIUS_MIN
            + (SLIDER_BLUR_RADIUS_MAX - SLIDER_BLUR_RADIUS_MIN) * ((i + 1) as f32 / 20.0);
        assert!(
            controller.handle_action_at(ThemeEditorAction::SetBlurRadius(value), 1_000 + i * 5)
        );
    }
    assert_eq!(controller.undo_len(), 1);
    assert!(controller.handle_action_at(
        ThemeEditorAction::SetBlurRadius(18.0),
        1_000 + 20 * 5 + DEFAULT_SLIDER_COALESCE_WINDOW_MS + 10
    ));
    assert_eq!(controller.undo_len(), 2);

    assert!(
        controller.handle_action(ThemeEditorAction::ApplyPaletteOverrideHex {
            slot: PaletteOverrideSlot::TextPrimary,
            hex: "#181A1E".to_owned(),
        })
    );
    assert!(
        controller
            .diagnostics()
            .items
            .iter()
            .any(|d| d.code == DIAG_L1_TEXT_CONTRAST)
    );
    let _ = controller.handle_action(ThemeEditorAction::ApplyAllSafeFixes);
    assert!(
        !controller
            .diagnostics()
            .items
            .iter()
            .any(|d| d.code == DIAG_L1_TEXT_CONTRAST)
    );

    assert!(host.close_theme_editor());
    assert!(
        !host
            .owned_windows()
            .is_open(OwnedFloatingWindowKind::ThemeEditor)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn theme_capabilities_registered_and_end_to_end_control_plane_roundtrip() {
    let dir = unique_test_dir("capabilities");
    let path = dir.join("studio-theme.json");
    let _ = fs::remove_dir_all(&dir);

    let registry = daw_capability_registry();
    assert_eq!(
        registry.get(CAPABILITY_THEME_GET).expect("theme.get").risk,
        CommandRisk::ReadOnly
    );
    assert_eq!(
        registry
            .get(CAPABILITY_THEME_PATCH)
            .expect("theme.patch")
            .risk,
        CommandRisk::Mutating
    );
    assert_eq!(
        registry
            .get(CAPABILITY_THEME_DIAGNOSTICS)
            .expect("theme.diagnostics")
            .risk,
        CommandRisk::ReadOnly
    );
    assert_eq!(
        registry
            .get(CAPABILITY_THEME_RESET)
            .expect("theme.reset")
            .risk,
        CommandRisk::Mutating
    );
    assert!(is_theme_capability(CAPABILITY_THEME_GET));
    assert!(is_theme_capability(CAPABILITY_THEME_PATCH));
    assert!(is_theme_capability(CAPABILITY_THEME_DIAGNOSTICS));
    assert!(is_theme_capability(CAPABILITY_THEME_RESET));
    assert!(!is_theme_capability("daw.inspect"));

    let mut host = DawThemeHost::new(ThemeKind::Dark, &path);
    let ctx = InvocationContext::new(InvocationActor::Agent, "req-theme-get");
    let get_resp = host
        .invoke_theme_capability(CAPABILITY_THEME_GET, &ctx, json!({}))
        .expect("theme.get should succeed");
    let rev0 = get_resp["revision"].as_u64().expect("revision u64");
    assert_eq!(get_resp["visibility_floor"]["compliant"], json!(true));

    let dry_run_resp = host
        .invoke_theme_capability(
            CAPABILITY_THEME_PATCH,
            &ctx,
            json!({
                "expected_revision": rev0,
                "dry_run": true,
                "intents": { "accent_srgb": [0.18, 0.68, 0.96, 1.0] }
            }),
        )
        .expect("dry_run patch should succeed");
    assert_eq!(dry_run_resp["applied"], json!(false));
    assert_eq!(dry_run_resp["dry_run"], json!(true));
    assert_eq!(dry_run_resp["dirty_flags"]["visual_uniform"], json!(true));
    assert_eq!(dry_run_resp["dirty_flags"]["layout_metrics"], json!(false));

    let patch_resp = host
        .invoke_theme_capability(
            CAPABILITY_THEME_PATCH,
            &ctx,
            json!({
                "expected_revision": rev0,
                "force_instant": true,
                "intents": { "accent_srgb": [0.18, 0.68, 0.96, 1.0] }
            }),
        )
        .expect("theme.patch should succeed");
    let rev1 = patch_resp["revision"].as_u64().expect("rev1");
    assert!(rev1 > rev0);
    assert_eq!(patch_resp["applied"], json!(true));
    assert_eq!(patch_resp["dirty_flags"]["layout_metrics"], json!(false));

    let stale_err = host
        .invoke_theme_capability(
            CAPABILITY_THEME_PATCH,
            &ctx,
            json!({
                "expected_revision": rev0,
                "intents": { "accent_srgb": [0.9, 0.3, 0.2, 1.0] }
            }),
        )
        .expect_err("stale expected_revision must fail");
    assert_eq!(stale_err.code(), "revision_conflict");

    let diag_resp = host
        .invoke_theme_capability(CAPABILITY_THEME_DIAGNOSTICS, &ctx, json!({}))
        .expect("theme.diagnostics should succeed");
    assert_eq!(diag_resp["revision"], json!(rev1));
    assert_eq!(diag_resp["has_blocking"], json!(false));

    let reset_resp = host
        .invoke_theme_capability(
            CAPABILITY_THEME_RESET,
            &ctx,
            json!({ "expected_revision": rev1, "force_instant": true }),
        )
        .expect("theme.reset should succeed");
    let rev2 = reset_resp["revision"].as_u64().expect("rev2");
    assert!(rev2 > rev1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn headless_visual_render_dark_light_high_contrast_and_chinese_copy_guard() {
    let dir = unique_test_dir("visual_copy");
    let _ = fs::remove_dir_all(&dir);

    for preset in DawThemePreset::ALL {
        let name = preset.display_name();
        assert!(
            name.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!name.contains("ADR"));
        assert!(!name.contains("Issue"));
        assert!(!name.contains("LUT"));

        let theme_kind = preset.theme_kind();
        let cfg = LaunchConfig {
            theme: theme_kind,
            ..LaunchConfig::default()
        };
        let app = DawApp::new(cfg).expect("init daw app");
        let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
        let mut host = DawThemeHost::new(theme_kind, dir.join(format!("{}.json", preset.slug())));
        let _ = host.apply_preset(preset).expect("apply preset");
        let _ = runtime.set_theme(theme_kind);
        let _ = host.sync_runtime(&mut runtime);
        runtime.enable_debug_sanitizers(true);
        let report = runtime.frame(0.0);
        assert!(
            report.primitives > 0,
            "preset {} must render primitives",
            preset.slug()
        );
    }

    for kind in [
        OwnedFloatingWindowKind::ThemeEditor,
        OwnedFloatingWindowKind::DetachedMixer,
        OwnedFloatingWindowKind::DetachedPianoRoll,
    ] {
        let title = kind.default_chinese_title();
        assert!(
            title
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!title.contains("Owned"));
        assert!(!title.contains("WindowConfig"));
    }

    let _ = fs::remove_dir_all(&dir);
}
