use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ViewBuilder, ui_key,
};
use unbound_daw::bridge::{BounceInPlaceUiRequest, FreezeTrackUiSnapshot, StemTelemetryUiSummary};
use unbound_daw::views::freeze_panel::{
    BOUNCE_TAIL_DEFAULT_SECS, BOUNCE_TAIL_MAX_SECS, BOUNCE_TAIL_MIN_SECS, BounceInPlaceDialogProps,
    COPY_BADGE_IDLE, COPY_BOUNCE_DONE_NEW_TRACK, COPY_BOUNCE_DONE_REPLACE, FreezeBadgeProps,
    FreezePanelAction, FrozenLockBannerProps, KEY_BOUNCE_CANCEL_BTN, KEY_BOUNCE_CONFIRM_BTN,
    KEY_BOUNCE_MODE_NEW_TRACK_BTN, KEY_BOUNCE_NORMALIZE_BTN, KEY_BOUNCE_RANGE_LOOP_BTN,
    KEY_BOUNCE_TAIL_DEC_BTN, KEY_BOUNCE_TAIL_INC_BTN, KEY_FREEZE_LOCK_DISMISS_BTN,
    KEY_FREEZE_LOCK_UNFREEZE_BTN, KEY_STEM_REFRESH_BTN, StemTelemetryDrawerProps,
    StemTelemetryItemProps, UI_COPY_CATALOG, build_bounce_in_place_dialog,
    build_freeze_status_badge, build_frozen_lock_banner, build_frozen_waveform_overlay_commands,
    build_stem_telemetry_badge, build_stem_telemetry_drawer, format_active_effects_label,
    format_bounce_done_toast, format_cpu_saving_badge, format_frozen_duration, format_lufs_label,
    format_tail_seconds_label, format_true_peak_label, frozen_overlay_fill_color,
    frozen_overlay_stroke_color,
};
use unbound_daw_core::id::TrackId;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn sample_track_id(raw: u64) -> TrackId {
    TrackId::new(raw)
}

struct FreezeViewsHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
    compact_badge: bool,
}

struct FreezeViewsHarnessState {
    theme: ThemeKind,
    badge: FreezeBadgeProps,
    banner: FrozenLockBannerProps,
    bounce: BounceInPlaceDialogProps,
    drawer: StemTelemetryDrawerProps,
    received_actions: Vec<FreezePanelAction>,
    bounce_submitted: Option<BounceInPlaceUiRequest>,
}

impl FreezeViewsHarnessApp {
    fn new(theme: ThemeKind, viewport_width: f32, scale_factor: f32) -> Self {
        Self {
            initial_theme: theme,
            viewport_width,
            scale_factor,
            compact_badge: viewport_width < 1100.0,
        }
    }
}

impl Application for FreezeViewsHarnessApp {
    type State = FreezeViewsHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let t1 = sample_track_id(1);
        let t2 = sample_track_id(2);
        let t3 = sample_track_id(3);

        let frozen_snap = FreezeTrackUiSnapshot {
            track_id: t1,
            is_frozen: true,
            frozen_duration_secs: Some(6.5),
            estimated_cpu_saving_pct: 42,
            freeze_recommended: false,
        };
        let heavy_snap = FreezeTrackUiSnapshot {
            track_id: t2,
            is_frozen: false,
            frozen_duration_secs: None,
            estimated_cpu_saving_pct: 58,
            freeze_recommended: true,
        };
        let idle_snap = FreezeTrackUiSnapshot {
            track_id: t3,
            is_frozen: false,
            frozen_duration_secs: None,
            estimated_cpu_saving_pct: 0,
            freeze_recommended: false,
        };

        let mut bounce = BounceInPlaceDialogProps::new(t2, "主合成器", self.initial_theme);
        bounce.loop_range_ticks = Some((0, 15_360));

        let items = vec![
            StemTelemetryItemProps {
                track_id: t1,
                track_name: "节奏鼓组".to_string(),
                summary: StemTelemetryUiSummary {
                    track_id: t1,
                    lufs_integrated: -13.4,
                    true_peak_dbtp: -1.1,
                    active_dsp_nodes: 2,
                },
                freeze_snapshot: Some(frozen_snap.clone()),
            },
            StemTelemetryItemProps {
                track_id: t2,
                track_name: "主合成器".to_string(),
                summary: StemTelemetryUiSummary {
                    track_id: t2,
                    lufs_integrated: -10.8,
                    true_peak_dbtp: 0.3,
                    active_dsp_nodes: 5,
                },
                freeze_snapshot: Some(heavy_snap),
            },
            StemTelemetryItemProps {
                track_id: t3,
                track_name: "环境铺底".to_string(),
                summary: StemTelemetryUiSummary {
                    track_id: t3,
                    lufs_integrated: -96.0,
                    true_peak_dbtp: -96.0,
                    active_dsp_nodes: 0,
                },
                freeze_snapshot: Some(idle_snap),
            },
        ];

        FreezeViewsHarnessState {
            theme: self.initial_theme,
            badge: FreezeBadgeProps {
                track_id: t1,
                track_name: "节奏鼓组".to_string(),
                snapshot: frozen_snap.clone(),
                compact: self.compact_badge,
                theme: self.initial_theme,
            },
            banner: FrozenLockBannerProps {
                track_id: t1,
                track_name: "节奏鼓组".to_string(),
                snapshot: frozen_snap,
                write_guard_active: true,
                theme: self.initial_theme,
            },
            bounce,
            drawer: StemTelemetryDrawerProps {
                items,
                selected_track_id: Some(t2),
                viewport_width: self.viewport_width,
                scale_factor: self.scale_factor,
                theme: self.initial_theme,
            },
            received_actions: Vec::new(),
            bounce_submitted: None,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            state.badge.theme = kind;
            state.banner.theme = kind;
            state.bounce.theme = kind;
            state.drawer.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<FreezePanelAction>(ctx) {
            state.received_actions.push(action.clone());
            if state.bounce.apply_action(&action) {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
            match action {
                FreezePanelAction::FreezeTrack { track_id } => {
                    if state.badge.track_id == track_id {
                        state.badge.snapshot.is_frozen = true;
                        state.badge.snapshot.frozen_duration_secs = Some(4.0);
                    }
                    for item in &mut state.drawer.items {
                        if item.track_id == track_id
                            && let Some(snap) = item.freeze_snapshot.as_mut()
                        {
                            snap.is_frozen = true;
                            snap.frozen_duration_secs = Some(4.0);
                        }
                    }
                }
                FreezePanelAction::UnfreezeTrack { track_id } => {
                    if state.badge.track_id == track_id {
                        state.badge.snapshot.is_frozen = false;
                        state.badge.snapshot.frozen_duration_secs = None;
                    }
                    if state.banner.track_id == track_id {
                        state.banner.snapshot.is_frozen = false;
                        state.banner.write_guard_active = false;
                    }
                }
                FreezePanelAction::ConfirmBounceInPlace => {
                    state.bounce.is_rendering = true;
                    state.bounce_submitted = Some(state.bounce.to_bridge_request());
                }
                FreezePanelAction::CancelBounceInPlace => {
                    state.bounce.is_rendering = false;
                }
                FreezePanelAction::DismissWriteGuard => {
                    state.banner.write_guard_active = false;
                }
                FreezePanelAction::SelectStemTrack { track_id } => {
                    state.drawer.selected_track_id = Some(track_id);
                }
                FreezePanelAction::OpenBounceDialog { track_id } => {
                    state.bounce.track_id = track_id;
                }
                FreezePanelAction::RefreshStemTelemetry => {}
                FreezePanelAction::SetBounceReplaceInPlace(_)
                | FreezePanelAction::AdjustBounceTailSeconds(_)
                | FreezePanelAction::SetBounceUseLoopRange(_)
                | FreezePanelAction::SetBounceNormalize(_) => {}
            }
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(800.0))
            .gap(8.0);
        view.container(ui_key!("daw_e8_test_root"), root_desc, |col| {
            build_freeze_status_badge(&state.badge, col);
            build_frozen_lock_banner(&state.banner, col);
            build_bounce_in_place_dialog(&state.bounce, col);
            build_stem_telemetry_drawer(&state.drawer, col);
            if let Some(first) = state.drawer.items.first() {
                build_stem_telemetry_badge(
                    first,
                    state.drawer.is_narrow_viewport(),
                    !matches!(state.theme, ThemeKind::Light),
                    col,
                );
            }
        });
    }
}

#[test]
fn freeze_views_render_in_dark_and_light_themes_and_narrow_hidpi() {
    let mut runtime = AppRuntime::new(
        FreezeViewsHarnessApp::new(ThemeKind::Dark, 1280.0, 1.0),
        Vec2::new(1280.0, 800.0),
    );
    let dark_report = runtime.frame(1.0 / 60.0);
    assert!(dark_report.primitives > 0);

    runtime.set_theme(ThemeKind::Light);
    let light_report = runtime.frame(1.0 / 60.0);
    assert!(light_report.primitives > 0);

    let mut narrow_runtime = AppRuntime::new(
        FreezeViewsHarnessApp::new(ThemeKind::Light, 1024.0, 1.5),
        Vec2::new(1024.0, 720.0),
    );
    let narrow_report = narrow_runtime.frame(1.0 / 60.0);
    assert!(narrow_report.primitives > 0);
    assert!(narrow_runtime.state().drawer.is_narrow_viewport());

    assert_ne!(
        frozen_overlay_fill_color(true),
        frozen_overlay_fill_color(false)
    );
    assert_ne!(
        frozen_overlay_stroke_color(true),
        frozen_overlay_stroke_color(false)
    );
    let dark_cmds = build_frozen_waveform_overlay_commands(320.0, 48.0, true);
    let light_cmds = build_frozen_waveform_overlay_commands(320.0, 48.0, false);
    assert!(dark_cmds.len() >= 4);
    assert_eq!(dark_cmds.len(), light_cmds.len());
    assert!(
        dark_cmds
            .iter()
            .any(|cmd| matches!(cmd, Draw2dCommand::Line { .. }))
    );
}

#[test]
fn freeze_views_interactive_callbacks_and_state_transitions() {
    let mut runtime = AppRuntime::new(
        FreezeViewsHarnessApp::new(ThemeKind::Dark, 1280.0, 1.0),
        Vec2::new(1280.0, 800.0),
    );
    let _ = runtime.frame(1.0 / 60.0);

    let click_keys = [
        KEY_BOUNCE_MODE_NEW_TRACK_BTN,
        KEY_BOUNCE_TAIL_INC_BTN,
        KEY_BOUNCE_RANGE_LOOP_BTN,
        KEY_BOUNCE_NORMALIZE_BTN,
        KEY_BOUNCE_CONFIRM_BTN,
        KEY_FREEZE_LOCK_DISMISS_BTN,
        KEY_FREEZE_LOCK_UNFREEZE_BTN,
        KEY_STEM_REFRESH_BTN,
        KEY_BOUNCE_CANCEL_BTN,
    ];
    for key in click_keys {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        let _ = runtime.frame(1.0 / 60.0);
    }

    let state = runtime.state();
    assert!(!state.bounce.replace_in_place);
    assert!((state.bounce.tail_seconds - 2.5).abs() < 1e-4);
    assert!(state.bounce.use_loop_range);
    assert!(state.bounce.normalize_enabled);
    assert!(!state.bounce.is_rendering);
    assert!(!state.banner.write_guard_active);
    assert!(!state.banner.snapshot.is_frozen);

    let req = state
        .bounce_submitted
        .as_ref()
        .expect("bounce request should be captured");
    assert!(!req.replace_in_place);
    assert!((req.tail_seconds - 2.5).abs() < 1e-4);
    assert_eq!(req.range_ticks, Some((0, 15_360)));

    runtime.dispatch(AppEvent::Click {
        node: KEY_BOUNCE_TAIL_DEC_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    let _ = runtime.frame(1.0 / 60.0);
    assert!((runtime.state().bounce.tail_seconds - 2.0).abs() < 1e-4);
}

#[test]
fn bounce_dialog_clamping_and_stem_telemetry_predicates() {
    let tid = sample_track_id(7);
    let mut dialog = BounceInPlaceDialogProps::new(tid, "贝斯轨", ThemeKind::Dark);
    assert!((dialog.tail_seconds - BOUNCE_TAIL_DEFAULT_SECS).abs() < 1e-5);
    assert!(!dialog.apply_action(&FreezePanelAction::SetBounceUseLoopRange(true)));
    assert!(!dialog.use_loop_range);

    assert_eq!(
        BounceInPlaceDialogProps::clamp_tail_seconds(-5.0),
        BOUNCE_TAIL_MIN_SECS
    );
    assert_eq!(
        BounceInPlaceDialogProps::clamp_tail_seconds(99.0),
        BOUNCE_TAIL_MAX_SECS
    );
    assert_eq!(
        BounceInPlaceDialogProps::clamp_tail_seconds(f32::NAN),
        BOUNCE_TAIL_DEFAULT_SECS
    );

    dialog.tail_seconds = 10.0;
    assert!(!dialog.apply_action(&FreezePanelAction::AdjustBounceTailSeconds(0.5)));
    assert_eq!(format_tail_seconds_label(dialog.tail_seconds), "10.0 秒");
    assert_eq!(format_cpu_saving_badge(150), "省 100%");
    assert_eq!(format_frozen_duration(4.25), "4.2s");
    assert_eq!(format_lufs_label(-14.2), "-14.2 LUFS");
    assert_eq!(format_lufs_label(-140.0), "-- LUFS");
    assert_eq!(format_true_peak_label(-0.8), "-0.8 dBTP");
    assert_eq!(format_true_peak_label(f32::NEG_INFINITY), "-- dBTP");
    assert_eq!(format_active_effects_label(0), COPY_BADGE_IDLE);
    assert_eq!(format_active_effects_label(3), "3 个效果");
    assert_eq!(format_bounce_done_toast(true), COPY_BOUNCE_DONE_REPLACE);
    assert_eq!(format_bounce_done_toast(false), COPY_BOUNCE_DONE_NEW_TRACK);

    let clipping_item = StemTelemetryItemProps {
        track_id: tid,
        track_name: "主音".to_string(),
        summary: StemTelemetryUiSummary {
            track_id: tid,
            lufs_integrated: -9.5,
            true_peak_dbtp: 0.2,
            active_dsp_nodes: 4,
        },
        freeze_snapshot: Some(FreezeTrackUiSnapshot {
            track_id: tid,
            is_frozen: false,
            frozen_duration_secs: None,
            estimated_cpu_saving_pct: 48,
            freeze_recommended: true,
        }),
    };
    assert!(clipping_item.is_clipping());
    assert!(!clipping_item.is_idle());
    assert!(clipping_item.is_freeze_recommended());
    assert_eq!(clipping_item.estimated_cpu_saving_pct(), 48);
}

#[test]
fn freeze_panel_ui_copy_has_zero_internal_engineering_jargon() {
    let banned_terms = [
        "ADR",
        "MCP",
        "RPC",
        "SHA-256",
        "DSP",
        "Epoch",
        "Wave",
        "Bridge",
        "Issue",
        "PR",
        "DTO",
        "PPQ",
        "Vulkan",
        "FFI",
        "unbound-ui",
        "Revision",
        "TransactionBus",
        "LockFree",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned_terms {
            assert!(
                !entry.contains(term),
                "forbidden engineering term '{term}' found in ui copy '{entry}'"
            );
        }
    }
}
