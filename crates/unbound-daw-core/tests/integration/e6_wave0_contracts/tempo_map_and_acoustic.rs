use std::collections::BTreeMap;

use unbound_daw_core::acoustic::{
    AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict, ExportAcousticSummary,
    GateVerdictStatus, SILENCE_DBFS,
};
use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioAssetId, AudioClipId};
use unbound_daw_core::model::{GainDb, ModelError, Project};
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::tempo_map::{
    AudioStretchMode, DEFAULT_AUDIO_STRETCH_RATIO_MILLI, MAX_AUDIO_STRETCH_RATIO,
    MAX_AUDIO_STRETCH_RATIO_MILLI, MIN_AUDIO_STRETCH_RATIO, MIN_AUDIO_STRETCH_RATIO_MILLI,
    StretchRatioMilli, TempoCurve, TempoMap, TempoMapError, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, PPQ, RoundingMode, SampleFrame, SampleRate, Tick,
    TickDuration, TimeSignature, Timebase,
};

use super::sample_detailed_report;

#[test]
fn tempo_map_validation_bar_beat_and_tick_seconds_sample_conversions() {
    assert_eq!(MIN_AUDIO_STRETCH_RATIO, 0.5);
    assert_eq!(MAX_AUDIO_STRETCH_RATIO, 2.0);
    assert_eq!(DEFAULT_AUDIO_STRETCH_RATIO_MILLI, 1_000);
    assert_eq!(MIN_AUDIO_STRETCH_RATIO_MILLI, 500);
    assert_eq!(MAX_AUDIO_STRETCH_RATIO_MILLI, 2_000);

    assert_eq!(StretchRatioMilli::default(), StretchRatioMilli::UNITY);
    assert_eq!(StretchRatioMilli::UNITY.get(), 1_000);
    assert!((StretchRatioMilli::new(1_250).unwrap().as_ratio_f64() - 1.25).abs() < 1e-12);
    assert_eq!(
        StretchRatioMilli::new(499).unwrap_err(),
        TempoMapError::InvalidStretchRatioMilli(499)
    );
    assert_eq!(
        StretchRatioMilli::new(2_001).unwrap_err(),
        TempoMapError::InvalidStretchRatioMilli(2_001)
    );
    assert!(serde_json::from_str::<StretchRatioMilli>("499").is_err());

    let tb = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let constant_map = TempoMap::constant(tb);
    assert!(constant_map.is_constant());
    let sr = SampleRate::new(48_000).unwrap();
    for tick_val in [0_u64, 480, 960, 3_840, 15_360] {
        let tick = Tick::new(tick_val);
        assert_eq!(
            constant_map
                .tick_to_sample(tick, sr, RoundingMode::Nearest)
                .unwrap(),
            tb.tick_to_sample(tick, sr, RoundingMode::Nearest).unwrap()
        );
    }

    let ts_4_4 = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    let ts_3_4 = TimeSignature::new(3, BeatUnit::Quarter).unwrap();
    let ts_6_8 = TimeSignature::new(6, BeatUnit::Eighth).unwrap();
    let ts_5_4 = TimeSignature::new(5, BeatUnit::Quarter).unwrap();

    let unaligned = TempoMap::new(
        vec![TempoPoint {
            tick: Tick::ZERO,
            bpm_milli: BpmMilli::new(120_000).unwrap(),
            curve: TempoCurve::Step,
        }],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ),
                time_signature: ts_3_4,
            },
        ],
    );
    assert_eq!(
        unaligned.unwrap_err(),
        TempoMapError::UnalignedTimeSignatureChange(Tick::new(PPQ))
    );

    let bar2_tick = ts_4_4.ticks_per_bar();
    let bar3_tick = bar2_tick + ts_3_4.ticks_per_bar();
    let bar4_tick = bar3_tick + ts_6_8.ticks_per_bar();
    let multi_map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: BpmMilli::new(120_000).unwrap(),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(bar2_tick),
                bpm_milli: BpmMilli::new(180_000).unwrap(),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(bar3_tick),
                bpm_milli: BpmMilli::new(90_000).unwrap(),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: ts_4_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar2_tick),
                time_signature: ts_3_4,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar3_tick),
                time_signature: ts_6_8,
            },
            TimeSignaturePoint {
                tick: Tick::new(bar4_tick),
                time_signature: ts_5_4,
            },
        ],
    )
    .unwrap();
    assert!(!multi_map.is_constant());
    assert!((multi_map.bpm_at(Tick::new(bar2_tick / 2)) - 150.0).abs() < 1e-9);
    assert!((multi_map.bpm_at(Tick::new(bar2_tick)) - 180.0).abs() < 1e-9);
    assert_eq!(multi_map.time_signature_at(Tick::new(bar3_tick)), ts_6_8);

    for tick_val in [
        0,
        PPQ,
        bar2_tick,
        bar2_tick + PPQ * 2,
        bar3_tick,
        bar3_tick + 480 * 5,
        bar4_tick,
        bar4_tick + PPQ * 4 + 123,
    ] {
        let tick = Tick::new(tick_val);
        let bbt = multi_map.tick_to_bar_beat_tick(tick);
        let roundtrip = multi_map.bar_beat_tick_to_tick(bbt).unwrap();
        assert_eq!(roundtrip, tick);
    }
    assert_eq!(
        multi_map.tick_to_bar_beat_tick(Tick::new(bar4_tick)),
        BarBeatTick {
            bar: 4,
            beat: 1,
            tick: 0
        }
    );

    let mut prev_secs = -1.0_f64;
    let mut prev_frame = SampleFrame::ZERO;
    for step in 0..=20 {
        let tick = Tick::new(step * 720);
        let secs = multi_map.tick_to_seconds(tick);
        assert!(secs > prev_secs);
        prev_secs = secs;

        let back_tick = multi_map
            .seconds_to_tick(secs, RoundingMode::Nearest)
            .unwrap();
        assert!(back_tick.get().abs_diff(tick.get()) <= 1);

        let frame = multi_map
            .tick_to_sample(tick, sr, RoundingMode::Nearest)
            .unwrap();
        if step > 0 {
            assert!(frame > prev_frame);
        }
        prev_frame = frame;

        let frame_back_tick = multi_map
            .sample_to_tick(frame, sr, RoundingMode::Nearest)
            .unwrap();
        assert!(frame_back_tick.get().abs_diff(tick.get()) <= 1);
    }
}

#[test]
fn export_acoustic_summary_and_schema_v1_compat() {
    let report = sample_detailed_report(-14.23, true, -1.04);
    let policy = AcousticGatePolicy::clean_mix();
    let verdict = policy.evaluate(&report);
    let summary = ExportAcousticSummary::from_detailed_report(&report, &verdict);
    let summary_from_policy =
        ExportAcousticSummary::from_detailed_report_with_policy(&report, &policy);
    assert_eq!(summary, summary_from_policy);
    assert_eq!(summary.sample_rate_hz, 48_000);
    assert_eq!(summary.frame_count, 48_000);
    assert_eq!(summary.gate_status, GateVerdictStatus::Pass);
    assert_eq!(summary.format_compact_loudness(), "-14.2 LUFS · -1.0 dBTP");

    let silent_report = sample_detailed_report(SILENCE_DBFS, false, -144.0);
    let silent_verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Fail,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let silent_summary =
        ExportAcousticSummary::from_detailed_report(&silent_report, &silent_verdict);
    assert_eq!(
        silent_summary.format_compact_loudness(),
        "-∞ LUFS · -144.0 dBTP"
    );

    let json = serde_json::to_string(&summary).unwrap();
    let decoded: ExportAcousticSummary = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, summary);

    let registry = StaticNodeRegistry::new();
    let mut project = Project::new(
        NonEmptyString::new("Compat Check").unwrap(),
        Timebase::new(
            BpmMilli::new(125_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    assert!(project.tempo_map.is_none());
    assert_eq!(
        project.effective_tempo_map(),
        TempoMap::constant(project.timebase)
    );

    let encoded = encode_json(&project).unwrap();
    let mut val: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    val["project"].as_object_mut().unwrap().remove("tempo_map");
    let decoded_proj = decode_json(&serde_json::to_string(&val).unwrap(), &registry).unwrap();
    assert!(decoded_proj.project.tempo_map.is_none());

    project.tempo_map = Some(TempoMap {
        tempo_points: Vec::new(),
        time_signature_points: Vec::new(),
    });
    assert!(matches!(
        project.validate(&registry),
        Err(ModelError::TempoMap(
            TempoMapError::MissingInitialTempoPoint
        ))
    ));

    let legacy_clip_json = serde_json::json!({
        "id": 11,
        "asset_id": 10,
        "name": "Legacy Clip",
        "start": 0,
        "duration": 1920,
        "source_offset_frames": 0,
        "gain_db": 0.0,
        "fade_in_ticks": 0,
        "fade_out_ticks": 0,
        "fade_curve": "linear",
        "muted": false
    });
    let clip: AudioClip = serde_json::from_value(legacy_clip_json).unwrap();
    assert_eq!(clip.stretch_mode, AudioStretchMode::Off);
    assert_eq!(clip.stretch_ratio_milli, StretchRatioMilli::UNITY);
    assert_eq!(clip.source_bpm_milli, None);

    let explicit_clip = AudioClip {
        id: AudioClipId::new(12),
        asset_id: AudioAssetId::new(10),
        name: NonEmptyString::new("Stretched").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: AudioStretchMode::Wsola,
        stretch_ratio_milli: StretchRatioMilli::new(1_200).unwrap(),
        source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
        extra_fields: BTreeMap::new(),
    };
    let clip_json = serde_json::to_string(&explicit_clip).unwrap();
    let clip_rt: AudioClip = serde_json::from_str(&clip_json).unwrap();
    assert_eq!(clip_rt, explicit_clip);
}
