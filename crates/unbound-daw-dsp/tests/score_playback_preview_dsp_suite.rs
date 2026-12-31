#[path = "../src/score_playback_preview_dsp/mod.rs"]
mod score_playback_preview_dsp;

use assert_no_alloc::assert_no_alloc;
use score_playback_preview_dsp::{
    MAX_PREVIEW_VOICES, ScoreAuditionNote, ScorePlaybackPreviewEngine, ScorePreviewDspError,
};

fn build_engine(
    sample_rate_hz: f32,
    bpm: f32,
    beats_per_measure: u8,
) -> Result<ScorePlaybackPreviewEngine, ScorePreviewDspError> {
    ScorePlaybackPreviewEngine::new(sample_rate_hz, bpm, beats_per_measure)
}

fn peak_abs_stereo(left: &[f32], right: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    for sample in left.iter().chain(right.iter()) {
        let magnitude = sample.abs();
        if magnitude > peak {
            peak = magnitude;
        }
    }
    peak
}

fn stereo_is_finite(left: &[f32], right: &[f32]) -> bool {
    left.iter()
        .chain(right.iter())
        .all(|sample| sample.is_finite())
}

fn energy_sum(samples: &[f32]) -> f32 {
    let mut total = 0.0_f32;
    for sample in samples {
        total += sample * sample;
    }
    total
}

#[test]
fn zh_cn_error_messages_match_contract() {
    assert_eq!(
        ScorePreviewDspError::InvalidSampleRate.to_string(),
        "采样率必须大于零"
    );
    assert_eq!(
        ScorePreviewDspError::InvalidBpm.to_string(),
        "预览曲速必须位于 20 至 320 BPM 之间"
    );
    assert_eq!(
        ScorePreviewDspError::InvalidBufferSize.to_string(),
        "音频缓冲长度无效"
    );

    assert_eq!(
        build_engine(0.0, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );
    assert_eq!(
        build_engine(-48_000.0, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );
    assert_eq!(
        build_engine(f32::NAN, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );
    assert_eq!(
        build_engine(f32::INFINITY, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );

    assert_eq!(
        build_engine(48_000.0, 19.99, 4).err(),
        Some(ScorePreviewDspError::InvalidBpm)
    );
    assert_eq!(
        build_engine(48_000.0, 320.01, 4).err(),
        Some(ScorePreviewDspError::InvalidBpm)
    );
    assert_eq!(
        build_engine(48_000.0, f32::NAN, 4).err(),
        Some(ScorePreviewDspError::InvalidBpm)
    );
    assert_eq!(
        build_engine(48_000.0, f32::NEG_INFINITY, 4).err(),
        Some(ScorePreviewDspError::InvalidBpm)
    );
}

#[test]
fn mismatched_buffer_lengths_return_zh_cn_error() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 64];
    let err = engine.process_stereo_no_alloc(&[], &mut left, &mut right);
    assert_eq!(err, Err(ScorePreviewDspError::InvalidBufferSize));
    if let Err(actual) = err {
        assert_eq!(actual.to_string(), "音频缓冲长度无效");
    }
    Ok(())
}

#[test]
fn process_stereo_is_zero_heap_alloc_under_active_polyphony() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.8, 0.4);

    let mut notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 16_000,
        midi_pitch: 60,
        velocity: 0.85,
        measure_number: 1,
    }; 12];
    for (idx, note) in notes.iter_mut().enumerate() {
        note.start_sample = (idx as u64) * 64;
        note.midi_pitch = match u8::try_from(48 + idx * 2) {
            Ok(pitch) => pitch,
            Err(_) => 60,
        };
    }

    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];

    let final_cursor = assert_no_alloc(|| {
        let mut cursor = engine.cursor();
        for _ in 0..16 {
            cursor = match engine.process_stereo_no_alloc(&notes, &mut left, &mut right) {
                Ok(value) => value,
                Err(_) => return None,
            };
        }
        Some(cursor)
    });

    assert_eq!(final_cursor.map(|c| c.sample_position), Some(4_096));
    assert_eq!(final_cursor.map(|c| c.is_playing), Some(true));
    assert!(stereo_is_finite(&left, &right));
    assert!(peak_abs_stereo(&left, &right) <= 1.0);
    Ok(())
}

#[test]
fn forty_voice_overload_peak_stays_within_unit_bound() -> Result<(), ScorePreviewDspError> {
    assert_eq!(MAX_PREVIEW_VOICES, 32);
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(1.0, 1.0);

    let mut notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 12_000,
        midi_pitch: 60,
        velocity: 1.0,
        measure_number: 1,
    }; 40];
    for (idx, note) in notes.iter_mut().enumerate() {
        note.midi_pitch = match u8::try_from(36 + idx) {
            Ok(pitch) => pitch,
            Err(_) => 60,
        };
    }

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut overall_peak = 0.0_f32;

    for _ in 0..8 {
        engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
        assert!(stereo_is_finite(&left, &right));
        let block_peak = peak_abs_stereo(&left, &right);
        assert!(block_peak <= 1.0);
        if block_peak > overall_peak {
            overall_peak = block_peak;
        }
    }

    assert!(overall_peak > 0.5);
    assert!(overall_peak <= 1.0);
    Ok(())
}

#[test]
fn forty_voice_overload_is_deterministic_across_instances() -> Result<(), ScorePreviewDspError> {
    let mut notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 8_000,
        midi_pitch: 60,
        velocity: 0.9,
        measure_number: 1,
    }; 40];
    for (idx, note) in notes.iter_mut().enumerate() {
        note.midi_pitch = match u8::try_from(40 + idx) {
            Ok(pitch) => pitch,
            Err(_) => 60,
        };
    }

    let mut engine_a = build_engine(48_000.0, 120.0, 4)?;
    let mut engine_b = build_engine(48_000.0, 120.0, 4)?;
    engine_a.set_playing(true);
    engine_b.set_playing(true);
    engine_a.set_gains(1.0, 0.5);
    engine_b.set_gains(1.0, 0.5);

    let mut left_a = [0.0_f32; 256];
    let mut right_a = [0.0_f32; 256];
    let mut left_b = [0.0_f32; 256];
    let mut right_b = [0.0_f32; 256];

    engine_a.process_stereo_no_alloc(&notes, &mut left_a, &mut right_a)?;
    engine_b.process_stereo_no_alloc(&notes, &mut left_b, &mut right_b)?;

    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
    assert!(stereo_is_finite(&left_a, &right_a));
    assert!(peak_abs_stereo(&left_a, &right_a) <= 1.0);
    Ok(())
}

#[test]
fn nan_and_inf_inputs_are_sanitized_to_finite_bounded_audio() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(f32::NAN, f32::INFINITY);

    let notes = [
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 4_000,
            midi_pitch: 60,
            velocity: f32::NAN,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 4_000,
            midi_pitch: 64,
            velocity: f32::INFINITY,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 4_000,
            midi_pitch: 67,
            velocity: f32::NEG_INFINITY,
            measure_number: 1,
        },
    ];

    let mut left = [f32::NAN; 256];
    let mut right = [f32::INFINITY; 256];
    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(stereo_is_finite(&left, &right));
    assert_eq!(peak_abs_stereo(&left, &right), 0.0);

    engine.set_gains(f32::NEG_INFINITY, 0.8);
    engine.seek_sample(0);
    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(stereo_is_finite(&left, &right));
    assert!(peak_abs_stereo(&left, &right) <= 1.0);
    Ok(())
}

#[test]
fn cursor_accuracy_within_one_sample_across_meters_and_tempos() -> Result<(), ScorePreviewDspError>
{
    let mut engine_4_4 = build_engine(48_000.0, 120.0, 4)?;
    let spb_4_4 = engine_4_4.samples_per_beat();
    assert_eq!(spb_4_4, 24_000);

    engine_4_4.seek_sample(spb_4_4 - 1);
    let c_before_beat2 = engine_4_4.cursor();
    assert_eq!((c_before_beat2.current_measure, c_before_beat2.beat_in_measure), (1, 1));
    assert!(c_before_beat2.sample_position.abs_diff(spb_4_4 - 1) <= 1);

    engine_4_4.set_playing(true);
    let mut left = [0.0_f32; 1];
    let mut right = [0.0_f32; 1];
    let c_at_beat2 = engine_4_4.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    assert_eq!((c_at_beat2.current_measure, c_at_beat2.beat_in_measure), (1, 2));
    assert!(c_at_beat2.sample_position.abs_diff(spb_4_4) <= 1);

    engine_4_4.seek_sample(spb_4_4 * 4);
    let c_bar2 = engine_4_4.cursor();
    assert_eq!((c_bar2.current_measure, c_bar2.beat_in_measure), (2, 1));
    assert!(c_bar2.sample_position.abs_diff(96_000) <= 1);

    let mut engine_3_4 = build_engine(44_100.0, 100.0, 3)?;
    let spb_3_4 = engine_3_4.samples_per_beat();
    assert!(spb_3_4.abs_diff(26_460) <= 1);
    engine_3_4.seek_sample(spb_3_4 * 3 - 1);
    assert_eq!(
        (
            engine_3_4.cursor().current_measure,
            engine_3_4.cursor().beat_in_measure
        ),
        (1, 3)
    );
    engine_3_4.seek_sample(spb_3_4 * 3);
    assert_eq!(
        (
            engine_3_4.cursor().current_measure,
            engine_3_4.cursor().beat_in_measure
        ),
        (2, 1)
    );

    let mut engine_127 = build_engine(44_100.0, 127.0, 4)?;
    let expected_spb_127 = ((60.0_f64 / 127.0_f64) * 44_100.0_f64) as u64;
    assert!(engine_127.samples_per_beat().abs_diff(expected_spb_127) <= 1);
    engine_127.seek_sample(expected_spb_127 * 5);
    assert!(
        engine_127
            .cursor()
            .sample_position
            .abs_diff(expected_spb_127 * 5)
            <= 1
    );
    assert_eq!(
        (
            engine_127.cursor().current_measure,
            engine_127.cursor().beat_in_measure
        ),
        (2, 2)
    );
    Ok(())
}

#[test]
fn metronome_distinguishes_strong_downbeat_from_weak_upbeats() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.0, 0.7);
    let spb = engine.samples_per_beat();
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];

    engine.seek_sample(0);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let beat1_peak = peak_abs_stereo(&left, &right);
    let beat1_energy = energy_sum(&left);

    engine.seek_sample(spb);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let beat2_peak = peak_abs_stereo(&left, &right);
    let beat2_energy = energy_sum(&left);

    engine.seek_sample(spb * 2);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let beat3_peak = peak_abs_stereo(&left, &right);

    engine.seek_sample(spb * 4);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let next_bar_beat1_peak = peak_abs_stereo(&left, &right);

    assert!(beat1_peak > beat2_peak);
    assert!(beat1_peak > beat3_peak);
    assert!(beat1_energy > beat2_energy);
    assert!((beat1_peak - next_bar_beat1_peak).abs() < 1.0e-5);
    assert!(beat1_peak <= 1.0);
    assert!(stereo_is_finite(&left, &right));
    Ok(())
}

#[test]
fn equal_power_panning_spreads_low_and_high_pitches() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.8, 0.0);

    let low_note = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 2_000,
        midi_pitch: 36,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut low_l = [0.0_f32; 512];
    let mut low_r = [0.0_f32; 512];
    engine.process_stereo_no_alloc(&low_note, &mut low_l, &mut low_r)?;
    assert!(energy_sum(&low_l) > energy_sum(&low_r));

    engine.seek_sample(0);
    let high_note = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 2_000,
        midi_pitch: 84,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut high_l = [0.0_f32; 512];
    let mut high_r = [0.0_f32; 512];
    engine.process_stereo_no_alloc(&high_note, &mut high_l, &mut high_r)?;
    assert!(energy_sum(&high_r) > energy_sum(&high_l));
    Ok(())
}

#[test]
fn seek_mid_note_and_zero_duration_notes_behave_cleanly() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.8, 0.0);

    let zero_dur = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 0,
        midi_pitch: 60,
        velocity: 1.0,
        measure_number: 1,
    }];
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    engine.process_stereo_no_alloc(&zero_dur, &mut left, &mut right)?;
    assert_eq!(peak_abs_stereo(&left, &right), 0.0);

    let sustained = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 4_000,
        midi_pitch: 69,
        velocity: 0.85,
        measure_number: 1,
    }];
    engine.seek_sample(1_000);
    engine.process_stereo_no_alloc(&sustained, &mut left, &mut right)?;
    assert!(peak_abs_stereo(&left, &right) > 0.01);
    assert!(stereo_is_finite(&left, &right));

    engine.reset();
    let reset_cursor = engine.cursor();
    assert_eq!(reset_cursor.sample_position, 0);
    assert_eq!(reset_cursor.current_measure, 1);
    assert_eq!(reset_cursor.beat_in_measure, 1);
    assert!(!reset_cursor.is_playing);
    Ok(())
}

#[test]
fn paused_engine_and_empty_buffers_preserve_state() -> Result<(), ScorePreviewDspError> {
    let mut engine = build_engine(48_000.0, 120.0, 4)?;
    let notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 2_000,
        midi_pitch: 60,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut left = [0.5_f32; 128];
    let mut right = [-0.5_f32; 128];
    let paused_cursor = engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(!paused_cursor.is_playing);
    assert_eq!(paused_cursor.sample_position, 0);
    assert_eq!(peak_abs_stereo(&left, &right), 0.0);

    engine.set_playing(true);
    engine.set_bpm(90.0)?;
    engine.set_beats_per_measure(0);
    assert_eq!(engine.bpm(), 90.0);
    assert_eq!(engine.beats_per_measure(), 1);
    assert_eq!(engine.set_bpm(350.0), Err(ScorePreviewDspError::InvalidBpm));

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    let empty_cursor = engine.process_stereo_no_alloc(&notes, &mut empty_l, &mut empty_r)?;
    assert_eq!(empty_cursor.sample_position, 0);
    assert!(empty_cursor.is_playing);
    Ok(())
}
