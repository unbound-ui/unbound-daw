use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc,
    ui_key,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::sampler_matrix::canvas::{
    build_key_velocity_matrix_commands, choke_group_color, compute_zone_rect, hit_test_matrix_zone,
    matrix_background_color, overlap_warning_stroke_color, round_robin_group_color,
    zone_selected_stroke_color,
};
use crate::views::sampler_matrix::copy::{
    UI_COPY_CATALOG, format_choke_badge, format_filter_envelope, format_frame_range,
    format_key_range, format_loop_range, format_overlap_warning, format_pad_caption,
    format_pitch_tune, format_round_robin_badge, format_trigger_status, format_velocity_range,
};
use crate::views::sampler_matrix::state::{MockSamplerMatrixAdapter, SamplerMatrixViewState};
use crate::views::sampler_matrix::types::{
    ChokeGroupId, FilterAdsrParams, KEY_SAMPLER_ADSR_ATTACK_INC_BTN, KEY_SAMPLER_CHOKE_CYCLE_BTN,
    KEY_SAMPLER_KEY_MAX_INC_BTN, KEY_SAMPLER_LOOP_TOGGLE_BTN, KEY_SAMPLER_MODE_DRUM_BTN,
    KEY_SAMPLER_MODE_MULTI_BTN, KEY_SAMPLER_PITCH_SEMI_INC_BTN, KEY_SAMPLER_REDO_BTN,
    KEY_SAMPLER_RR_CYCLE_BTN, KEY_SAMPLER_UNDO_BTN, KEY_SAMPLER_VEL_MAX_DEC_BTN, LoopRange,
    PitchTuneParams, RoundRobinConfig, SamplerMatrixAction, SamplerMatrixMode,
    SamplerZoneValidationError, sampler_pad_key,
};
use crate::views::sampler_matrix::view::{SamplerMatrixViewProps, build_sampler_matrix_panel};
use crate::views::viewmodel::FrameInvalidationTracker;

struct SamplerHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    scale_factor: f32,
}

struct SamplerHarnessState {
    matrix: SamplerMatrixViewState,
    adapter: MockSamplerMatrixAdapter,
    invalidation: FrameInvalidationTracker,
    received_actions: Vec<SamplerMatrixAction>,
}

impl Application for SamplerHarnessApp {
    type State = SamplerHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let adapter = MockSamplerMatrixAdapter;
        let matrix = SamplerMatrixViewState::with_adapter(
            &adapter,
            self.viewport_width,
            self.scale_factor,
            self.initial_theme,
        );
        SamplerHarnessState {
            matrix,
            adapter,
            invalidation: FrameInvalidationTracker::default(),
            received_actions: Vec::new(),
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.matrix.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<SamplerMatrixAction>(ctx) {
            state.received_actions.push(action);
            if let Ok(changed) =
                state
                    .matrix
                    .apply_action(action, &state.adapter, &mut state.invalidation)
                && changed
            {
                return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
            }
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let props = SamplerMatrixViewProps {
            canvas_size: Vec2::new((self.viewport_width - 24.0).max(240.0), 150.0),
        };
        let root_desc = RawNodeDesc::container()
            .width(Dim::px(self.viewport_width))
            .height(Dim::px(800.0))
            .gap(6.0);
        view.container(ui_key!("daw_sampler_harness_root"), root_desc, |col| {
            build_sampler_matrix_panel(&state.matrix, &props, col);
        });
    }
}

#[test]
fn key_and_velocity_bounds_validation_and_overlap_warning() {
    let adapter = MockSamplerMatrixAdapter;
    let mut state = SamplerMatrixViewState::with_adapter(&adapter, 1280.0, 1.5, ThemeKind::Dark);
    let mut inv = FrameInvalidationTracker::default();
    assert!(state.validation_warning.is_none());

    let err = state
        .apply_action(
            SamplerMatrixAction::SetKeyRange {
                zone_id: 1,
                key_min: 70,
                key_max: 60,
            },
            &adapter,
            &mut inv,
        )
        .expect_err("inverted key range must be rejected");
    assert_eq!(err, SamplerZoneValidationError::KeyRangeInverted);
    assert!(
        state
            .validation_warning
            .as_deref()
            .is_some_and(|w| w.contains("起始音高"))
    );

    let err_vel = state
        .apply_action(
            SamplerMatrixAction::SetVelocityRange {
                zone_id: 1,
                vel_min: 0,
                vel_max: 127,
            },
            &adapter,
            &mut inv,
        )
        .expect_err("zero velocity must be rejected");
    assert_eq!(err_vel, SamplerZoneValidationError::VelocityOutOfBounds);

    let gen_before = inv.layout_generation();
    let changed = state
        .apply_action(
            SamplerMatrixAction::SetVelocityRange {
                zone_id: 1,
                vel_min: 1,
                vel_max: 100,
            },
            &adapter,
            &mut inv,
        )
        .expect("overlapping velocity layer should succeed with warning");
    assert!(changed);
    assert!(inv.layout_generation() > gen_before);
    assert!(!state.detect_overlaps().is_empty());
    assert!(
        state
            .validation_warning
            .as_deref()
            .is_some_and(|w| w.contains("重叠"))
    );

    let undone = state
        .apply_action(SamplerMatrixAction::Undo, &adapter, &mut inv)
        .expect("undo overlap edit");
    assert!(undone);
    assert!(state.detect_overlaps().is_empty());
    assert!(state.validation_warning.is_none());
}

#[test]
fn round_robin_rotation_and_choke_group_cutoff() {
    let adapter = MockSamplerMatrixAdapter;
    let mut state = SamplerMatrixViewState::with_adapter(&adapter, 1280.0, 1.5, ThemeKind::Dark);
    let mut inv = FrameInvalidationTracker::default();

    state
        .apply_action(SamplerMatrixAction::TriggerPad(2), &adapter, &mut inv)
        .expect("first snare trigger");
    let first = state.last_triggered_zone_id;
    state
        .apply_action(SamplerMatrixAction::TriggerPad(2), &adapter, &mut inv)
        .expect("second snare trigger");
    let second = state.last_triggered_zone_id;
    assert_eq!(first, Some(3));
    assert_eq!(second, Some(4));

    state
        .apply_action(SamplerMatrixAction::TriggerPad(4), &adapter, &mut inv)
        .expect("closed hihat chokes open hihat");
    assert_eq!(state.last_triggered_zone_id, Some(5));
    assert_eq!(state.choked_zone_ids, vec![6]);
    assert!(state.status_notice.contains("互斥静音组"));

    state
        .apply_action(
            SamplerMatrixAction::SetChokeGroup {
                zone_id: 1,
                choke_group: Some(ChokeGroupId(2)),
            },
            &adapter,
            &mut inv,
        )
        .expect("assign choke group 2");
    assert_eq!(state.zones[0].choke_group, Some(ChokeGroupId(2)));
}

#[test]
fn slice_frames_loop_pitch_adsr_and_matrix_hit_test() {
    let adapter = MockSamplerMatrixAdapter;
    let mut state = SamplerMatrixViewState::with_adapter(&adapter, 1280.0, 1.5, ThemeKind::Dark);
    let mut inv = FrameInvalidationTracker::default();

    state
        .apply_action(SamplerMatrixAction::SelectZone(16), &adapter, &mut inv)
        .expect("select bass zone");
    assert_eq!(state.selected_zone_id, Some(16));

    let canvas_size = Vec2::new(760.0, 150.0);
    let bass = state.selected_zone().expect("selected bass").clone();
    let rect = compute_zone_rect(&bass, canvas_size);
    let center = Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    );
    assert_eq!(
        hit_test_matrix_zone(&state.zones, canvas_size, center),
        Some(16)
    );

    state
        .apply_action(
            SamplerMatrixAction::StepPitchSemitones(2),
            &adapter,
            &mut inv,
        )
        .expect("pitch semitone up");
    state
        .apply_action(SamplerMatrixAction::StepPitchCents(-10), &adapter, &mut inv)
        .expect("pitch cents down");
    state
        .apply_action(
            SamplerMatrixAction::StepFilterAttackMs(10.0),
            &adapter,
            &mut inv,
        )
        .expect("filter attack up");
    state
        .apply_action(SamplerMatrixAction::ToggleLoop, &adapter, &mut inv)
        .expect("toggle loop off");

    let updated = state.selected_zone().expect("updated bass");
    assert_eq!(updated.pitch_tune.semitones, 2);
    assert_eq!(updated.pitch_tune.cents, -10);
    assert!((updated.filter_adsr.attack_ms - 14.0).abs() < 0.01);
    assert!(!updated.loop_range.enabled);

    let cmds = build_key_velocity_matrix_commands(&state, canvas_size);
    assert!(cmds.len() > state.zones.len());
}

#[test]
fn offline_render_dark_light_hidpi_and_interactive_clicks() {
    let mut runtime = AppRuntime::new(
        SamplerHarnessApp {
            initial_theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.5,
        },
        Vec2::new(1280.0, 800.0),
    );
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert!(runtime.state().matrix.is_compact_viewport());

    runtime.set_theme(ThemeKind::Light);
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);

    let multi_clicks = [
        KEY_SAMPLER_KEY_MAX_INC_BTN,
        KEY_SAMPLER_VEL_MAX_DEC_BTN,
        KEY_SAMPLER_PITCH_SEMI_INC_BTN,
        KEY_SAMPLER_LOOP_TOGGLE_BTN,
        KEY_SAMPLER_ADSR_ATTACK_INC_BTN,
        KEY_SAMPLER_RR_CYCLE_BTN,
        KEY_SAMPLER_CHOKE_CYCLE_BTN,
        KEY_SAMPLER_UNDO_BTN,
        KEY_SAMPLER_REDO_BTN,
        KEY_SAMPLER_MODE_DRUM_BTN,
    ];
    for key in multi_clicks {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        runtime.invalidate();
        assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    }

    assert_eq!(runtime.state().matrix.mode, SamplerMatrixMode::DrumPad16);

    runtime.dispatch(AppEvent::Click {
        node: sampler_pad_key(4),
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert_eq!(runtime.state().matrix.last_triggered_zone_id, Some(5));
    assert_eq!(runtime.state().matrix.choked_zone_ids, vec![1, 6]);

    runtime.dispatch(AppEvent::Click {
        node: KEY_SAMPLER_MODE_MULTI_BTN,
        pos: Vec2::ZERO,
        count: 1,
    });
    runtime.invalidate();
    assert!(runtime.frame(1.0 / 60.0).primitives > 0);
    assert_eq!(runtime.state().matrix.mode, SamplerMatrixMode::MultiSampler);
    assert!(runtime.state().invalidation.layout_generation() >= multi_clicks.len() as u64);

    assert_ne!(
        matrix_background_color(true),
        matrix_background_color(false)
    );
    assert_ne!(
        round_robin_group_color(1, true),
        round_robin_group_color(1, false)
    );
    assert_ne!(
        choke_group_color(ChokeGroupId(1), true),
        choke_group_color(ChokeGroupId(1), false)
    );
    assert_ne!(
        zone_selected_stroke_color(true),
        zone_selected_stroke_color(false)
    );
    assert_ne!(
        overlap_warning_stroke_color(true),
        overlap_warning_stroke_color(false)
    );
}

#[test]
fn ui_copy_catalog_has_zero_engineering_jargon() {
    let banned = [
        ["AD", "R"].concat(),
        ["M", "CP"].concat(),
        ["R", "PC"].concat(),
        ["DS", "P"].concat(),
        ["Iss", "ue"].concat(),
        ["P", "R"].concat(),
        ["DT", "O"].concat(),
        ["PP", "Q"].concat(),
        ["Vul", "kan"].concat(),
        ["FF", "I"].concat(),
        ["unbound", "-ui"].concat(),
        ["MI", "DI"].concat(),
        ["AD", "SR"].concat(),
        ["Cho", "ke"].concat(),
        ["Round-", "Robin"].concat(),
        ["View", "Builder"].concat(),
        ["cra", "tes/"].concat(),
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    let dynamic_samples = [
        format_key_range(36, 48),
        format_velocity_range(1, 127),
        format_frame_range(0, 48_000),
        format_loop_range(LoopRange {
            enabled: true,
            start_frame: 12_000,
            end_frame: 36_000,
        }),
        format_pitch_tune(PitchTuneParams {
            semitones: 2,
            cents: -5,
        }),
        format_filter_envelope(FilterAdsrParams {
            attack_ms: 4.0,
            decay_ms: 140.0,
            sustain_level: 0.65,
            release_ms: 180.0,
            cutoff_hz: 12_000.0,
            resonance: 0.2,
        }),
        format_round_robin_badge(Some(RoundRobinConfig {
            group_id: 1,
            slot_index: 0,
        })),
        format_choke_badge(Some(ChokeGroupId(1))),
        format_overlap_warning("底鼓轻击", "底鼓重击"),
        format_trigger_status("闭镲紧凑", 1),
        format_pad_caption(4, "闭镲紧凑"),
    ];
    for entry in UI_COPY_CATALOG
        .iter()
        .copied()
        .chain(dynamic_samples.iter().map(String::as_str))
    {
        assert!(!entry.trim().is_empty());
        for term in &banned {
            assert!(
                !entry.contains(term.as_str()),
                "unexpected internal term `{term}` in UI copy `{entry}`"
            );
        }
    }
}
