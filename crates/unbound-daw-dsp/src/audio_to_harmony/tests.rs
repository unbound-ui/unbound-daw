use core::f64::consts::PI;

use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::analyzer::{BeatGridInput, HarmonyAnalyzer, HarmonyRecognitionConfig};
use super::benchmark::{
    BENCHMARK_MIN_ACCURACY, SynthSequenceParams, SynthTimbre, run_whitebox_harmony_benchmark,
    synthesize_chord_sequence,
};
use super::chromagram::{ChromagramConfig, TuningMode, estimate_tuning_cents, extract_chromagram};
use super::cqt::{
    CQT_MAX_MIDI, CQT_MIN_MIDI, CQT_SEMITONE_COUNT, CqtConfig, CqtKernelPlan,
    SUPPORTED_SAMPLE_RATES,
};
use super::hmm_viterbi::{HMM_STATE_COUNT, state_to_chord_label};
use super::{ChordLabel, HarmonyAnalysisError, RecognizedChordQuality};

fn synthesize_sine(
    midi: u8,
    detune_cents: f64,
    sample_rate_hz: u32,
    duration_sec: f64,
) -> Vec<f32> {
    let total = (f64::from(sample_rate_hz) * duration_sec).round() as usize;
    let freq =
        440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0) * 2.0_f64.powf(detune_cents / 1200.0);
    let sr_f64 = f64::from(sample_rate_hz);
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let t = (i as f64) / sr_f64;
        out.push((0.6 * (2.0 * PI * freq * t).sin()) as f32);
    }
    out
}

#[test]
fn cqt_covers_midi_36_to_95_across_all_supported_sample_rates() {
    let probe_notes = [CQT_MIN_MIDI, 48, 60, 69, 81, CQT_MAX_MIDI];

    for &sr in &SUPPORTED_SAMPLE_RATES {
        let cfg = CqtConfig::for_sample_rate(sr).expect("valid sample rate config");
        let plan = CqtKernelPlan::new(cfg).expect("valid cqt plan");

        for &midi in &probe_notes {
            let pcm = synthesize_sine(midi, 0.0, sr, 0.6);
            let spec = plan.analyze_mono(&pcm).expect("cqt analysis");
            assert_eq!(spec.min_midi, CQT_MIN_MIDI);
            assert_eq!(spec.max_midi, CQT_MAX_MIDI);
            assert_eq!(spec.total_bins(), CQT_SEMITONE_COUNT * 3);

            let mid_frame = &spec.frames[spec.frames.len() / 2];
            let mut peak_bin = 0usize;
            let mut peak_val = -1.0_f64;
            for (idx, &mag) in mid_frame.magnitudes.iter().enumerate() {
                if mag > peak_val {
                    peak_val = mag;
                    peak_bin = idx;
                }
            }
            let expected_bin = usize::from(midi - CQT_MIN_MIDI) * 3 + 1;
            assert!(
                peak_bin.abs_diff(expected_bin) <= 1,
                "sr={sr} midi={midi} peak_bin={peak_bin} expected={expected_bin}"
            );
        }
    }
}

#[test]
fn tuning_calibration_handles_plus_minus_50_cents_offset() {
    let sr = 44_100;
    let cqt_cfg = CqtConfig::for_sample_rate(sr).expect("cqt config");
    let plan = CqtKernelPlan::new(cqt_cfg).expect("cqt plan");
    let analyzer_cfg = HarmonyRecognitionConfig::for_sample_rate(sr)
        .expect("cfg")
        .with_include_sevenths(false);
    let analyzer = HarmonyAnalyzer::new(analyzer_cfg).expect("analyzer");

    for &detune in &[-45.0_f64, -25.0, 0.0, 25.0, 42.0] {
        let chord = ChordLabel::chord(2, RecognizedChordQuality::Minor);
        let (pcm, boundaries) = synthesize_chord_sequence(
            &[(chord, 0)],
            SynthSequenceParams {
                beats_per_chord: 4,
                bpm: 120.0,
                sample_rate_hz: sr,
                timbre: SynthTimbre::PianoAdditive,
                detune_cents: detune,
                noise_gain: 0.005,
                seed: 0x7711,
            },
        );
        let spec = plan.analyze_mono(&pcm).expect("spec");
        let est = estimate_tuning_cents(&spec, -55.0);
        assert!(
            (est - detune).abs() <= 12.0,
            "detune={detune} estimated={est}"
        );
        assert!((-50.0..=50.0).contains(&est));

        let res = analyzer
            .analyze_mono(
                &pcm,
                BeatGridInput::ExplicitSamples {
                    boundaries: &boundaries,
                    bpm: 120.0,
                },
            )
            .expect("analysis");
        assert!(
            res.beat_chords.iter().all(|b| b.chord == chord),
            "detune={detune} predictions={:?}",
            res.beat_chords
        );
    }

    let fixed_cfg = ChromagramConfig {
        tuning_mode: TuningMode::FixedCents { cents: 50.0 },
        ..ChromagramConfig::default()
    };
    let pcm = synthesize_sine(69, 50.0, sr, 0.5);
    let spec = plan.analyze_mono(&pcm).expect("spec");
    let chroma = extract_chromagram(&spec, &fixed_cfg).expect("chroma");
    assert_eq!(chroma.estimated_tuning_cents, 50.0);
    let mid = &chroma.frames[chroma.frames.len() / 2];
    let mut best_pc = 0usize;
    let mut best_val = -1.0_f64;
    for (pc, &v) in mid.chroma.iter().enumerate() {
        if v > best_val {
            best_val = v;
            best_pc = pc;
        }
    }
    assert_eq!(best_pc, 9);
}

#[test]
fn viterbi_recognizes_silence_no_chord_and_all_72_chords_with_valid_confidence() {
    assert_eq!(HMM_STATE_COUNT, 73);
    assert_eq!(state_to_chord_label(0), ChordLabel::NoChord);

    let sr = 44_100;
    let analyzer = HarmonyAnalyzer::new(
        HarmonyRecognitionConfig::for_sample_rate(sr)
            .expect("cfg")
            .with_include_sevenths(true),
    )
    .expect("analyzer");

    let silent = vec![0.0_f32; sr as usize * 2];
    let silent_res = analyzer
        .analyze_mono(&silent, BeatGridInput::AutoEstimate)
        .expect("silent analysis");
    assert!(!silent_res.segments.is_empty());
    for seg in &silent_res.segments {
        assert_eq!(seg.chord, ChordLabel::NoChord);
        assert!(seg.confidence.is_finite() && (0.0..=1.0).contains(&seg.confidence));
    }

    let mut recognized = 0usize;
    let mut misses = Vec::new();
    let total_chords = HMM_STATE_COUNT - 1;
    for state in 1..HMM_STATE_COUNT {
        let label = state_to_chord_label(state);
        let (pcm, boundaries) = synthesize_chord_sequence(
            &[(label, 0)],
            SynthSequenceParams {
                beats_per_chord: 2,
                bpm: 120.0,
                sample_rate_hz: sr,
                timbre: SynthTimbre::SoftPad,
                detune_cents: 0.0,
                noise_gain: 0.005,
                seed: 0x9000 + state as u64,
            },
        );
        let res = analyzer
            .analyze_mono(
                &pcm,
                BeatGridInput::ExplicitSamples {
                    boundaries: &boundaries,
                    bpm: 120.0,
                },
            )
            .expect("chord analysis");
        assert!(!res.segments.is_empty());
        for seg in &res.segments {
            assert!(seg.confidence.is_finite() && (0.0..=1.0).contains(&seg.confidence));
        }
        if res.beat_chords.iter().any(|b| b.chord == label) {
            recognized += 1;
        } else {
            let got = res
                .beat_chords
                .first()
                .map(|b| b.chord.symbol())
                .unwrap_or_default();
            misses.push(format!("{}->{}", label.symbol(), got));
        }
    }

    let accuracy = (recognized as f64) / (total_chords as f64);
    assert!(
        accuracy >= 0.95,
        "72-chord recognition accuracy {accuracy:.4} ({recognized}/{total_chords}) below 0.95; misses={misses:?}"
    );
}

#[test]
fn beat_sync_supports_tempo_map_and_auto_estimation() {
    let sr = 48_000;
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
    );
    let tempo_map = TempoMap::constant(timebase);

    let seq = [
        (ChordLabel::chord(0, RecognizedChordQuality::Major), 0),
        (ChordLabel::chord(5, RecognizedChordQuality::Major), 1),
        (ChordLabel::chord(7, RecognizedChordQuality::Major), 0),
        (ChordLabel::chord(0, RecognizedChordQuality::Major), 0),
    ];
    let (pcm, _) = synthesize_chord_sequence(
        &seq,
        SynthSequenceParams {
            beats_per_chord: 4,
            bpm: 120.0,
            sample_rate_hz: sr,
            timbre: SynthTimbre::PianoAdditive,
            detune_cents: 0.0,
            noise_gain: 0.01,
            seed: 0xBEEF,
        },
    );

    let analyzer = HarmonyAnalyzer::new(
        HarmonyRecognitionConfig::for_sample_rate(sr)
            .expect("cfg")
            .with_include_sevenths(false),
    )
    .expect("analyzer");

    let map_res = analyzer
        .analyze_mono(&pcm, BeatGridInput::TempoMap(&tempo_map))
        .expect("tempo map analysis");
    assert_eq!(map_res.beat_chords.len(), 16);
    assert_eq!(map_res.beat_chords[0].chord, seq[0].0);
    assert_eq!(map_res.beat_chords[4].chord, seq[1].0);
    assert_eq!(map_res.beat_chords[8].chord, seq[2].0);
    assert_eq!(map_res.beat_chords[12].chord, seq[3].0);

    let auto_res = analyzer
        .analyze_mono(&pcm, BeatGridInput::AutoEstimate)
        .expect("auto analysis");
    assert!(!auto_res.segments.is_empty());
    assert!(auto_res.estimated_bpm >= 60.0 && auto_res.estimated_bpm <= 180.0);
}

#[test]
fn whitebox_benchmark_meets_92_percent_accuracy_and_is_100_percent_deterministic() {
    let report_a = run_whitebox_harmony_benchmark().expect("benchmark run A");
    let report_b = run_whitebox_harmony_benchmark().expect("benchmark run B");

    assert_eq!(report_a, report_b);
    assert!(
        report_a.overall_accuracy >= BENCHMARK_MIN_ACCURACY,
        "overall accuracy {:.2}% below {:.2}% (triads={:.2}%, progressions={:.2}%, cases={:?})",
        report_a.overall_accuracy * 100.0,
        BENCHMARK_MIN_ACCURACY * 100.0,
        report_a.triad_inversion_accuracy * 100.0,
        report_a.progression_accuracy * 100.0,
        report_a.case_results,
    );
    assert_eq!(report_a.case_results.len(), 9);
    eprintln!(
        "whitebox_benchmark: overall={:.2}% ({}/{}), triads={:.2}%, progressions={:.2}%, cases={:?}",
        report_a.overall_accuracy * 100.0,
        report_a.correct_units,
        report_a.total_evaluated_units,
        report_a.triad_inversion_accuracy * 100.0,
        report_a.progression_accuracy * 100.0,
        report_a.case_results,
    );
}

#[test]
fn deterministic_repeatability_and_defensive_error_handling() {
    let sr = 44_100;
    let analyzer =
        HarmonyAnalyzer::new(HarmonyRecognitionConfig::for_sample_rate(sr).expect("cfg"))
            .expect("analyzer");

    let seq = [
        (ChordLabel::chord(2, RecognizedChordQuality::Minor7), 0),
        (ChordLabel::chord(7, RecognizedChordQuality::Dominant7), 1),
        (ChordLabel::chord(0, RecognizedChordQuality::Major7), 0),
    ];
    let (mut pcm, boundaries) = synthesize_chord_sequence(
        &seq,
        SynthSequenceParams {
            beats_per_chord: 4,
            bpm: 120.0,
            sample_rate_hz: sr,
            timbre: SynthTimbre::PianoAdditive,
            detune_cents: 15.0,
            noise_gain: 0.02,
            seed: 0xCAFE,
        },
    );
    pcm[100] = f32::NAN;
    pcm[200] = f32::INFINITY;
    pcm[300] = f32::NEG_INFINITY;

    let res_1 = analyzer
        .analyze_mono(
            &pcm,
            BeatGridInput::ExplicitSamples {
                boundaries: &boundaries,
                bpm: 120.0,
            },
        )
        .expect("run 1");
    let res_2 = analyzer
        .analyze_mono(
            &pcm,
            BeatGridInput::ExplicitSamples {
                boundaries: &boundaries,
                bpm: 120.0,
            },
        )
        .expect("run 2");

    assert_eq!(res_1, res_2);
    assert_eq!(
        res_1.estimated_tuning_cents.to_bits(),
        res_2.estimated_tuning_cents.to_bits()
    );
    for (s1, s2) in res_1.segments.iter().zip(res_2.segments.iter()) {
        assert_eq!(s1.chord, s2.chord);
        assert_eq!(s1.confidence.to_bits(), s2.confidence.to_bits());
        assert!(s1.confidence.is_finite() && (0.0..=1.0).contains(&s1.confidence));
    }

    assert_eq!(
        CqtConfig::for_sample_rate(22_050),
        Err(HarmonyAnalysisError::UnsupportedSampleRate(22_050))
    );
    assert_eq!(
        analyzer.analyze_mono(&[], BeatGridInput::AutoEstimate),
        Err(HarmonyAnalysisError::EmptyAudio)
    );
    assert_eq!(
        analyzer.analyze_interleaved_stereo(&[0.0, 0.1, 0.2], BeatGridInput::AutoEstimate),
        Err(HarmonyAnalysisError::OddStereoLength(3))
    );
}
