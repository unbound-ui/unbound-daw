use std::collections::BTreeMap;

use unbound_daw::views::timeline::{
    TIMELINE_RULER_HEIGHT_PX, build_timeline_draw_commands_full, evaluate_fade_envelope,
    hit_test_timeline_audio_clip, select_waveform_peak_level,
};
use unbound_daw::views::transport::{format_midi_port_label, format_midi_record_mode_label};
use unbound_daw::views::viewmodel::{TimelineViewState, WorkspaceAction, compile_workspace_action};
use unbound_daw_core::acoustic::{AcousticGateProfile, AcousticGateVerdict, GateVerdictStatus};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixProgress, AutoMixSessionSnapshot,
    AutoMixStage, AutoMixTarget, AutoMixTrackAdjustment,
};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{AudioAssetId, AudioClipId, AutoMixSessionId, ProjectRevision};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordMode,
    MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamValue};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::widgets::Draw2dCommand;

use super::helpers::{new_demo_bus, sample_detailed_report, sample_peaks};

#[test]
fn waveform_pyramid_fade_envelope_and_audio_clip_hit_test() {
    let peaks = sample_peaks(48_000, 96_000);
    let coarse = select_waveform_peak_level(&peaks, 800.0).expect("coarse level");
    let fine = select_waveform_peak_level(&peaks, 40.0).expect("fine level");
    assert_eq!(coarse.frames_per_bucket, 512);
    assert_eq!(fine.frames_per_bucket, 64);

    assert!((evaluate_fade_envelope(AudioFadeCurve::Linear, 0.5) - 0.5).abs() < 1e-6);
    assert!(evaluate_fade_envelope(AudioFadeCurve::EqualPower, 0.5) > 0.70);
    assert!(evaluate_fade_envelope(AudioFadeCurve::Exponential, 0.5) < 0.30);

    let mut project = (*build_demo_project().expect("demo")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let asset_id = AudioAssetId::new(1);
    let clip_id = AudioClipId::new(1);
    let clip = AudioClip {
        id: clip_id,
        asset_id,
        name: NonEmptyString::new("人声干声").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 8).expect("dur"),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).expect("gain"),
        fade_in_ticks: PPQ,
        fade_out_ticks: PPQ,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };
    project
        .tracks
        .get_mut(&track_id)
        .expect("track")
        .audio_clips
        .insert(clip_id, clip);

    let mut cache = BTreeMap::new();
    cache.insert(asset_id, peaks);
    let view_state = TimelineViewState::default();

    let cmds = build_timeline_draw_commands_full(
        &project,
        &view_state,
        0,
        960.0,
        420.0,
        None,
        Some(&cache),
        None,
        None,
        true,
    );
    let line_count = cmds
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Line { .. }))
        .count();
    assert!(line_count > 20);

    let hit_mid = hit_test_timeline_audio_clip(
        &project,
        &view_state,
        120.0,
        TIMELINE_RULER_HEIGHT_PX + 24.0,
    );
    assert!(hit_mid.is_some());
    let (hit_track, hit_clip, _) = hit_mid.expect("audio clip hit");
    assert_eq!(hit_track, track_id);
    assert_eq!(hit_clip, clip_id);
}

#[test]
fn midi_recording_and_automix_ghost_overlays_render_and_compile() {
    let mut bus = new_demo_bus();
    let registry = DspNodeRegistry::new();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");

    let arm_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::ToggleTrackRecordArm { track_id },
        Actor::Human,
    )
    .expect("compile arm")
    .expect("arm tx");
    bus.dispatch(arm_tx, &registry).expect("commit arm");
    assert!(bus.snapshot().tracks[&track_id].record_arm.armed);

    let asset_id = AudioAssetId::new(10);
    let reg_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::RegisterAudioAsset {
            asset: AudioAssetRef {
                id: asset_id,
                name: NonEmptyString::new("吉他录音").expect("name"),
                relative_path: "audio/guitar.wav".to_string(),
                sample_rate_hz: 48_000,
                channels: 2,
                frame_count: 96_000,
                content_fnv1a_64: 0xDEAD_BEEF,
                extra_fields: BTreeMap::new(),
            },
        },
        Actor::Human,
    )
    .expect("compile reg")
    .expect("reg tx");
    bus.dispatch(reg_tx, &registry).expect("commit asset");

    let add_clip_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::AddAudioClip {
            track_id,
            asset_id,
            name: "吉他录音".to_string(),
            start_tick: 0,
            duration_ticks: PPQ * 4,
            source_offset_frames: 0,
            gain_db: -1.5,
            fade_in_ticks: 240,
            fade_out_ticks: 240,
            fade_curve: AudioFadeCurve::Linear,
        },
        Actor::Human,
    )
    .expect("compile add clip")
    .expect("add clip tx");
    bus.dispatch(add_clip_tx, &registry)
        .expect("commit audio clip");
    assert_eq!(bus.snapshot().tracks[&track_id].audio_clips.len(), 1);

    let commit_midi_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::CommitRecordedMidiTake {
            track_id,
            start_tick: 0,
            end_tick: PPQ * 4,
            mode: MidiRecordMode::Overdub,
            quantize: MidiQuantizeGrid::Sixteenth,
            notes: vec![RecordedMidiNote {
                pitch: MidiPitch::new(60).expect("pitch"),
                velocity: MidiVelocity::new(100).expect("vel"),
                abs_start_tick: Tick::new(0),
                duration: TickDuration::new(480).expect("dur"),
            }],
            clip_name: "实录片段".to_string(),
        },
        Actor::Human,
    )
    .expect("compile midi")
    .expect("commit midi tx");
    bus.dispatch(commit_midi_tx, &registry)
        .expect("commit midi take");

    let midi_rec = MidiRecordingSnapshot {
        selected_device: MidiInputDeviceSelection::default(),
        active_port: Some(MidiPortDescriptor {
            port_id: NonEmptyString::new("usb-01").expect("id"),
            name: NonEmptyString::new("主控键盘 61").expect("name"),
            is_virtual: false,
            connected: true,
        }),
        available_ports: Vec::new(),
        state: MidiRecordSessionState::Recording {
            start_tick: Tick::new(0),
            active_note_count: 2,
            recorded_note_count: 8,
        },
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        count_in_bars: CountInBars::new(1).expect("bars"),
        count_in_remaining_beats: 0,
        count_in_total_beats: 4,
        input_pulse_counter: 5,
        active_note_count: 2,
        recorded_note_count: 8,
    };
    assert_eq!(format_midi_record_mode_label(midi_rec.mode), "过录");
    assert_eq!(format_midi_port_label(&midi_rec), "主控键盘 61");

    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Pass,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let automix = AutoMixSessionSnapshot {
        session_id: AutoMixSessionId::new(1),
        base_revision: ProjectRevision::new(1),
        stage: AutoMixStage::ReadyForReview,
        target: AutoMixTarget::default(),
        active_slot: None,
        preview_session_id: None,
        progress: AutoMixProgress::default(),
        baseline_report: None,
        baseline_masking_findings: Vec::new(),
        track_stems: Vec::new(),
        best_candidate: Some(AutoMixCandidateView {
            candidate_index: 0,
            iteration: 8,
            loss: 0.12,
            baseline_loss: 0.45,
            improvement_ratio: 0.73,
            confidence: 0.92,
            total_masking_score: 0.08,
            baseline_masking_score: 0.31,
            gate_status: GateVerdictStatus::Pass,
            feasible: true,
            adjustments: vec![AutoMixTrackAdjustment {
                scope: AutoMixAdjustmentScope::TrackGain,
                track_id: Some(track_id),
                bus_id: None,
                send_id: None,
                node_id: None,
                param_key: "gain_db".to_string(),
                before: ParamValue::Float(FiniteF64::new(0.0).expect("f64")),
                after: ParamValue::Float(FiniteF64::new(-2.4).expect("f64")),
                reason_code: "masking_relief".to_string(),
            }],
            masking_findings: Vec::new(),
            report,
            verdict,
        }),
        candidates: Vec::new(),
        diff_overlay: None,
        stop_reason: None,
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };

    let cmds = build_timeline_draw_commands_full(
        &bus.snapshot(),
        &TimelineViewState::default(),
        PPQ * 4,
        960.0,
        420.0,
        None,
        None,
        Some(&midi_rec),
        Some(&automix),
        true,
    );
    assert!(cmds.len() > 25);
}
