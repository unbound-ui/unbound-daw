use super::{
    MAX_PREVIEW_VOICES, ScoreAuditionNote, ScorePlaybackPreviewEngine, ScorePreviewDspError,
};
use assert_no_alloc::assert_no_alloc;

fn make_engine(
    sample_rate_hz: f32,
    bpm: f32,
    beats_per_measure: u8,
) -> Result<ScorePlaybackPreviewEngine, ScorePreviewDspError> {
    ScorePlaybackPreviewEngine::new(sample_rate_hz, bpm, beats_per_measure)
}

fn max_abs_pair(left: &[f32], right: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    for sample in left.iter().chain(right.iter()) {
        let abs = sample.abs();
        if abs > peak {
            peak = abs;
        }
    }
    peak
}

fn all_finite(left: &[f32], right: &[f32]) -> bool {
    left.iter()
        .chain(right.iter())
        .all(|sample| sample.is_finite())
}

#[test]
fn new_validates_sample_rate_and_bpm_with_zh_errors() {
    let err_zero_sr = make_engine(0.0, 120.0, 4);
    assert_eq!(err_zero_sr.err(), Some(ScorePreviewDspError::InvalidSampleRate));
    if let Err(err) = make_engine(-44_100.0, 120.0, 4) {
        assert_eq!(err.to_string(), "采样率必须大于零");
    }
    assert_eq!(
        make_engine(f32::NAN, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );
    assert_eq!(
        make_engine(f32::INFINITY, 120.0, 4).err(),
        Some(ScorePreviewDspError::InvalidSampleRate)
    );

    let err_low_bpm = make_engine(48_000.0, 19.9, 4);
    assert_eq!(err_low_bpm.err(), Some(ScorePreviewDspError::InvalidBpm));
    if let Err(err) = make_engine(48_000.0, 320.1, 4) {
        assert_eq!(err.to_string(), "预览曲速必须位于 20 至 320 BPM 之间");
    }
    assert_eq!(
        make_engine(48_000.0, f32::NAN, 4).err(),
        Some(ScorePreviewDspError::InvalidBpm)
    );
}

#[test]
fn process_rejects_mismatched_buffer_lengths() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 32];
    let err = engine.process_stereo_no_alloc(&[], &mut left, &mut right);
    assert_eq!(err, Err(ScorePreviewDspError::InvalidBufferSize));
    if let Err(e) = err {
        assert_eq!(e.to_string(), "音频缓冲长度无效");
    }
    Ok(())
}

#[test]
fn paused_engine_outputs_silence_and_holds_cursor() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    let notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 2_000,
        midi_pitch: 60,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut left = [1.0_f32; 128];
    let mut right = [-1.0_f32; 128];
    let cursor = engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(!cursor.is_playing);
    assert_eq!(cursor.sample_position, 0);
    assert_eq!(cursor.current_measure, 1);
    assert_eq!(cursor.beat_in_measure, 1);
    assert!(max_abs_pair(&left, &right) == 0.0);
    Ok(())
}

#[test]
fn process_stereo_zero_heap_allocation() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.7, 0.4);
    let notes = [
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 12_000,
            midi_pitch: 60,
            velocity: 0.85,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 256,
            duration_samples: 12_000,
            midi_pitch: 64,
            velocity: 0.8,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 512,
            duration_samples: 12_000,
            midi_pitch: 67,
            velocity: 0.75,
            measure_number: 1,
        },
    ];
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];

    let result = assert_no_alloc(|| {
        let mut last_cursor = engine.cursor();
        for _ in 0..8 {
            last_cursor = match engine.process_stereo_no_alloc(&notes, &mut left, &mut right) {
                Ok(c) => c,
                Err(_) => return None,
            };
        }
        Some(last_cursor)
    });

    assert_eq!(result.map(|c| c.sample_position), Some(2048));
    assert!(all_finite(&left, &right));
    assert!(max_abs_pair(&left, &right) <= 1.0);
    Ok(())
}

#[test]
fn output_peak_strictly_within_unit_bound_under_polyphonic_overload()
-> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(1.0, 1.0);

    let mut notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 8_000,
        midi_pitch: 60,
        velocity: 1.0,
        measure_number: 1,
    }; 40];
    for (idx, note) in notes.iter_mut().enumerate() {
        note.midi_pitch = match u8::try_from(36 + (idx % 48)) {
            Ok(pitch) => pitch,
            Err(_) => 60,
        };
    }

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut peak = 0.0_f32;
    for _ in 0..6 {
        engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
        assert!(all_finite(&left, &right));
        let block_peak = max_abs_pair(&left, &right);
        if block_peak > peak {
            peak = block_peak;
        }
    }
    assert!(peak > 0.5);
    assert!(peak <= 1.0);
    Ok(())
}

#[test]
fn non_finite_note_velocity_and_gains_sanitized() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(f32::NAN, f32::INFINITY);

    let notes = [
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 2_000,
            midi_pitch: 60,
            velocity: f32::NAN,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 2_000,
            midi_pitch: 64,
            velocity: f32::INFINITY,
            measure_number: 1,
        },
        ScoreAuditionNote {
            start_sample: 0,
            duration_samples: 2_000,
            midi_pitch: 67,
            velocity: f32::NEG_INFINITY,
            measure_number: 1,
        },
    ];
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(all_finite(&left, &right));
    assert!(max_abs_pair(&left, &right) <= 1.0);
    Ok(())
}

#[test]
fn cursor_measure_and_beat_accuracy_within_one_sample() -> Result<(), ScorePreviewDspError> {
    let mut engine_4_4 = make_engine(48_000.0, 120.0, 4)?;
    let spb = engine_4_4.samples_per_beat();
    assert_eq!(spb, 24_000);

    engine_4_4.seek_sample(spb - 1);
    let c0 = engine_4_4.cursor();
    assert_eq!((c0.current_measure, c0.beat_in_measure), (1, 1));
    assert!(c0.sample_position.abs_diff(spb - 1) <= 1);

    engine_4_4.seek_sample(spb);
    let c1 = engine_4_4.cursor();
    assert_eq!((c1.current_measure, c1.beat_in_measure), (1, 2));

    engine_4_4.seek_sample(spb * 4);
    let c2 = engine_4_4.cursor();
    assert_eq!((c2.current_measure, c2.beat_in_measure), (2, 1));

    let mut engine_3_4 = make_engine(44_100.0, 100.0, 3)?;
    let spb_3 = engine_3_4.samples_per_beat();
    assert!(spb_3.abs_diff(26_460) <= 1);
    engine_3_4.seek_sample(spb_3 * 3);
    let c3 = engine_3_4.cursor();
    assert_eq!((c3.current_measure, c3.beat_in_measure), (2, 1));
    Ok(())
}

#[test]
fn seek_and_reset_resynchronize_cursor_and_clear_voices() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.8, 0.0);
    let notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 20_000,
        midi_pitch: 69,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(max_abs_pair(&left, &right) > 0.0);

    engine.seek_sample(100_000);
    let after_seek = engine.cursor();
    assert_eq!(after_seek.sample_position, 100_000);
    assert_eq!(after_seek.current_measure, 2);
    assert_eq!(after_seek.beat_in_measure, 1);

    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert!(max_abs_pair(&left, &right) == 0.0);

    engine.reset();
    let after_reset = engine.cursor();
    assert_eq!(after_reset.sample_position, 0);
    assert_eq!(after_reset.current_measure, 1);
    assert_eq!(after_reset.beat_in_measure, 1);
    assert!(!after_reset.is_playing);
    Ok(())
}

#[test]
fn metronome_accent_downbeat_louder_than_upbeat() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.0, 0.6);
    let spb = engine.samples_per_beat();
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];

    engine.seek_sample(0);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let downbeat_peak = max_abs_pair(&left, &right);

    engine.seek_sample(spb);
    engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    let upbeat_peak = max_abs_pair(&left, &right);

    assert!(downbeat_peak > upbeat_peak);
    assert!(downbeat_peak <= 1.0);
    assert!(all_finite(&left, &right));
    Ok(())
}

#[test]
fn note_audition_produces_audible_stereo_output_and_ends_cleanly()
-> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    engine.set_gains(0.8, 0.0);
    let notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 512,
        midi_pitch: 72,
        velocity: 0.9,
        measure_number: 1,
    }];
    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];

    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    let active_peak = max_abs_pair(&left, &right);
    assert!(active_peak > 0.01);
    assert!(active_peak <= 1.0);

    engine.process_stereo_no_alloc(&notes, &mut left, &mut right)?;
    assert_eq!(max_abs_pair(&left, &right), 0.0);
    Ok(())
}

#[test]
fn voice_stealing_handles_more_than_max_voices_deterministically()
-> Result<(), ScorePreviewDspError> {
    assert_eq!(MAX_PREVIEW_VOICES, 32);
    let mut notes = [ScoreAuditionNote {
        start_sample: 0,
        duration_samples: 4_000,
        midi_pitch: 60,
        velocity: 0.7,
        measure_number: 1,
    }; 48];
    for (idx, note) in notes.iter_mut().enumerate() {
        note.midi_pitch = match u8::try_from(40 + idx) {
            Ok(pitch) => pitch,
            Err(_) => 60,
        };
    }

    let mut engine_a = make_engine(48_000.0, 120.0, 4)?;
    let mut engine_b = make_engine(48_000.0, 120.0, 4)?;
    engine_a.set_playing(true);
    engine_b.set_playing(true);

    let mut left_a = [0.0_f32; 256];
    let mut right_a = [0.0_f32; 256];
    let mut left_b = [0.0_f32; 256];
    let mut right_b = [0.0_f32; 256];

    engine_a.process_stereo_no_alloc(&notes, &mut left_a, &mut right_a)?;
    engine_b.process_stereo_no_alloc(&notes, &mut left_b, &mut right_b)?;

    assert_eq!(left_a, left_b);
    assert_eq!(right_a, right_b);
    assert!(all_finite(&left_a, &right_a));
    assert!(max_abs_pair(&left_a, &right_a) <= 1.0);
    Ok(())
}

#[test]
fn zero_length_buffers_succeed_without_advancing_cursor() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    engine.set_playing(true);
    let mut left: [f32; 0] = [];
    let mut right: [f32; 0] = [];
    let cursor = engine.process_stereo_no_alloc(&[], &mut left, &mut right)?;
    assert_eq!(cursor.sample_position, 0);
    assert!(cursor.is_playing);
    Ok(())
}

#[test]
fn set_bpm_and_beats_per_measure_update_cursor_scale() -> Result<(), ScorePreviewDspError> {
    let mut engine = make_engine(48_000.0, 120.0, 4)?;
    assert_eq!(engine.bpm(), 120.0);
    assert_eq!(engine.sample_rate_hz(), 48_000.0);
    assert_eq!(engine.beats_per_measure(), 4);
    assert_eq!(engine.set_bpm(10.0), Err(ScorePreviewDspError::InvalidBpm));

    engine.set_bpm(60.0)?;
    engine.set_beats_per_measure(0);
    assert_eq!(engine.beats_per_measure(), 1);
    assert_eq!(engine.samples_per_beat(), 48_000);

    engine.seek_sample(48_000 * 2);
    let cursor = engine.cursor();
    assert_eq!(cursor.current_measure, 3);
    assert_eq!(cursor.beat_in_measure, 1);
    Ok(())
}
