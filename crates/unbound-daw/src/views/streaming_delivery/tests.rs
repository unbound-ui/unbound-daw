use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::streaming_delivery::copy::{
    COPY_STATUS_EMPTY_STEMS, COPY_STATUS_INVALID_CEILING, UI_COPY_CATALOG,
};
use crate::views::streaming_delivery::state::{
    StreamingDeliveryWizardState, apply_streaming_delivery_action, default_stem_items,
};
use crate::views::streaming_delivery::types::{
    CertificateFilePreview, ComplianceBadgePreview, ComplianceCertificatePreview, DeliveryNavKey,
    DeliveryProgressState, DitherModeOption, KEY_DELIVERY_LIMITER_BTN, StemExportScopeOption,
    StreamingDeliveryAction, StreamingDeliveryError, StreamingDeliveryEvent,
    StreamingDeliveryViewportMetrics, StreamingFormatOption, StreamingPresetOption,
};
use crate::views::streaming_delivery::wizard_view::{
    build_delivery_progress_commands, build_streaming_delivery_wizard,
};

struct StreamingDeliveryHarnessApp {
    state: StreamingDeliveryWizardState,
    metrics: StreamingDeliveryViewportMetrics,
}

impl StreamingDeliveryHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: StreamingDeliveryWizardState::new(theme, default_stem_items()),
            metrics: StreamingDeliveryViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for StreamingDeliveryHarnessApp {
    type State = StreamingDeliveryWizardState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<StreamingDeliveryAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_streaming_delivery_wizard(state, self.metrics, builder);
    }
}

#[test]
fn wizard_preset_dither_stems_and_validation_transitions() {
    let mut state = StreamingDeliveryWizardState::default();

    state
        .apply_action(StreamingDeliveryAction::SelectPreset(
            StreamingPresetOption::ClubHighLoudness,
        ))
        .expect("select club preset");
    assert!((state.config.target_lufs - (-8.0)).abs() < 1e-6);
    assert!((state.config.true_peak_ceiling_dbtp - (-0.5)).abs() < 1e-6);

    state
        .apply_action(StreamingDeliveryAction::SelectFormat(
            StreamingFormatOption::OggVorbis,
        ))
        .expect("select ogg");
    state
        .apply_action(StreamingDeliveryAction::SelectDitherMode(
            DitherModeOption::TpdfNoiseShaped,
        ))
        .expect("select shaped dither");
    state
        .apply_action(StreamingDeliveryAction::ToggleTruePeakLimiter)
        .expect("toggle limiter off");
    assert!(!state.config.enable_true_peak_limiter);

    let bad_ceiling = state
        .apply_action(StreamingDeliveryAction::SetTruePeakCeiling(0.5))
        .expect_err("ceiling above 0 must fail");
    assert!(matches!(
        bad_ceiling,
        StreamingDeliveryError::InvalidTruePeakCeiling(_)
    ));
    assert_eq!(state.status_message, COPY_STATUS_INVALID_CEILING);

    state
        .apply_action(StreamingDeliveryAction::SelectScope(
            StemExportScopeOption::SelectedStems,
        ))
        .expect("select selected stems");
    for id in [1u64, 2, 3] {
        state
            .apply_action(StreamingDeliveryAction::ToggleStemTrack(id))
            .expect("unselect stem");
    }
    let err = state
        .apply_action(StreamingDeliveryAction::StartExport)
        .expect_err("empty stems must fail");
    assert_eq!(err, StreamingDeliveryError::EmptyStemSelection);
    assert_eq!(state.status_message, COPY_STATUS_EMPTY_STEMS);

    state
        .apply_action(StreamingDeliveryAction::SelectAllStems)
        .expect("select all stems");
    state
        .apply_action(StreamingDeliveryAction::StartExport)
        .expect("start export");
    let events = state.drain_events();
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0],
        StreamingDeliveryEvent::ExportRequested(_)
    ));

    state
        .apply_action(StreamingDeliveryAction::RecordCertificatePreview(
            ComplianceCertificatePreview {
                project_name: "示范工程".to_string(),
                integrated_lufs: -14.1,
                short_term_max_lufs: -11.8,
                loudness_range_lu: 4.2,
                true_peak_dbtp: -1.1,
                all_passed: true,
                badges: vec![ComplianceBadgePreview {
                    platform_label: "主流流媒体均衡".to_string(),
                    target_lufs: -14.0,
                    ceiling_dbtp: -1.0,
                    loudness_delta_lu: -0.1,
                    true_peak_margin_db: 0.1,
                    compliant: true,
                }],
                files: vec![CertificateFilePreview {
                    file_name: "demo_master.flac".to_string(),
                    kind_label: "母带".to_string(),
                    byte_size: 4096,
                    post_lufs: -14.1,
                    post_true_peak_dbtp: -1.1,
                    sha256_prefix: "abcdef12".to_string(),
                    passed: true,
                }],
            },
        ))
        .expect("record cert preview");
    assert_eq!(state.progress, DeliveryProgressState::Completed);
    assert!(state.certificate_preview.is_some());
}

#[test]
fn offscreen_wizard_renders_dark_light_and_keyboard_navigation() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (820.0, 640.0, 1.0)];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (w, h, scale) in viewports {
            let app = StreamingDeliveryHarnessApp::new(theme, w, h, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(w, h));
            let metrics = StreamingDeliveryViewportMetrics::from_viewport(w, h, scale);
            let mut state = StreamingDeliveryWizardState::new(theme, default_stem_items());

            let cmds = build_delivery_progress_commands(
                &state,
                metrics.progress_bar_size.x,
                metrics.progress_bar_size.y,
            );
            assert!(!cmds.is_empty());

            let rev_before = state.revision;
            assert!(
                apply_streaming_delivery_action(
                    &mut state,
                    &mut runtime,
                    StreamingDeliveryAction::NavigateFocus(DeliveryNavKey::Tab),
                )
                .expect("tab navigation")
            );
            assert!(state.revision > rev_before);

            assert!(
                apply_streaming_delivery_action(
                    &mut state,
                    &mut runtime,
                    StreamingDeliveryAction::FocusWidget(KEY_DELIVERY_LIMITER_BTN),
                )
                .expect("focus limiter")
            );
            assert!(
                apply_streaming_delivery_action(
                    &mut state,
                    &mut runtime,
                    StreamingDeliveryAction::NavigateFocus(DeliveryNavKey::Space),
                )
                .expect("space toggles limiter")
            );
            assert!(!state.config.enable_true_peak_limiter);
        }
    }
}

#[test]
fn streaming_delivery_ui_copy_is_pure_natural_chinese() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        "LUFS",
        "dBTP",
        "TPDF",
        "FLAC",
        "OGG",
        "MP3",
        "WAV",
        "SHA",
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected forbidden token {token} in copy: {entry}"
            );
        }
    }
}
