use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::audio_slicing::{
    AudioSlicingError, AutoCrossfadeConfig, AutoCrossfadeCurve, BeatGridDivision, SliceMode,
    SliceToDrumPadSpec, StripSilenceConfig, validate_slice_markers, validate_sliced_audio_regions,
};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::sampler_mastering::{ChokeGroupId, validate_sampler_matrix};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::audio_slicing::{
    AudioSlicingDspError, CompiledSliceSequence, build_audio_slice_plan,
    find_nearest_zero_crossing, render_strip_silence_regions_block,
    render_strip_silence_regions_offline, slice_audio_buffer, slice_to_drum_pad, strip_silence,
};
use unbound_daw_dsp::stretch::FadeCurveKind;

const SAMPLE_RATE: u32 = 48_000;

fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    )
}

fn synth_drum_loop(
    total_frames: usize,
    hit_frames: &[usize],
    decay_frames: f64,
    freq_hz: f64,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    for (hit_idx, &hit) in hit_frames.iter().enumerate() {
        let hit_freq = freq_hz * (1.0 + 0.15 * ((hit_idx % 4) as f64));
        let end = (hit + (decay_frames * 5.0) as usize).min(total_frames);
        for i in hit..end {
            let rel = (i - hit) as f64;
            let env = (-rel / decay_frames).exp();
            let phase = TAU * hit_freq * (rel / f64::from(SAMPLE_RATE));
            let val = (env * 0.85 * phase.sin()) as f32;
            left[i] += val;
            right[i] += val * 0.95;
        }
    }
    (left, right)
}

#[test]
fn transient_beat_grid_and_equal_divisions_slicing_with_zero_crossing_snap() {
    let tb = default_timebase();
    let total_frames = SAMPLE_RATE as usize * 2;
    let hits = [0, 12_000, 24_000, 36_000, 48_000, 60_000, 72_000, 84_000];
    let (left, right) = synth_drum_loop(total_frames, &hits, 1_200.0, 220.0);
    let xfade = AutoCrossfadeConfig {
        overlap_ms: 4.0,
        curve: AutoCrossfadeCurve::EqualPower,
        snap_to_zero_crossing_frames: 128,
    };

    let transient_slices = slice_audio_buffer(
        &left,
        &right,
        SAMPLE_RATE,
        tb,
        &SliceMode::Transient {
            sensitivity: 1.5,
            min_gap_ms: 80.0,
            max_slices: 32,
        },
        &xfade,
    )
    .unwrap();
    assert!(transient_slices.len() >= 6);
    validate_slice_markers(AudioClipId::new(1), &transient_slices, total_frames as u64).unwrap();
    for marker in &transient_slices {
        if marker.start_frame > 0 {
            let idx = marker.start_frame as usize;
            let prev = 0.5 * (f64::from(left[idx - 1]) + f64::from(right[idx - 1]));
            let cur = 0.5 * (f64::from(left[idx]) + f64::from(right[idx]));
            assert!(
                !marker.snapped_zero_crossing || prev * cur <= 0.0 || cur.abs() <= 1e-6,
                "snapped boundary at {idx} must be a zero crossing"
            );
        }
    }

    let beat_slices = slice_audio_buffer(
        &left,
        &right,
        SAMPLE_RATE,
        tb,
        &SliceMode::BeatGrid {
            division: BeatGridDivision::Eighth,
        },
        &xfade,
    )
    .unwrap();
    assert_eq!(beat_slices.len(), 8);
    validate_slice_markers(AudioClipId::new(1), &beat_slices, total_frames as u64).unwrap();

    let equal_slices = slice_audio_buffer(
        &left,
        &right,
        SAMPLE_RATE,
        tb,
        &SliceMode::EqualDivisions { divisions: 16 },
        &xfade,
    )
    .unwrap();
    assert_eq!(equal_slices.len(), 16);
    validate_slice_markers(AudioClipId::new(1), &equal_slices, total_frames as u64).unwrap();

    let (snapped, found) = find_nearest_zero_crossing(&left, &right, 12_050, 128);
    assert!(found);
    assert!(snapped.abs_diff(12_050) <= 128);
}

#[test]
fn slice_to_drum_pad_generates_valid_sampler_matrix_and_rhythm_midi_clip() {
    let tb = default_timebase();
    let total_frames = SAMPLE_RATE as usize * 2;
    let hits = [0, 24_000, 48_000, 72_000];
    let (left, right) = synth_drum_loop(total_frames, &hits, 2_000.0, 180.0);

    let plan = build_audio_slice_plan(
        AudioClipId::new(10),
        AudioAssetId::new(20),
        &left,
        &right,
        SAMPLE_RATE,
        tb,
        SliceMode::BeatGrid {
            division: BeatGridDivision::Quarter,
        },
        AutoCrossfadeConfig::default(),
    )
    .unwrap();
    assert_eq!(plan.markers.len(), 4);

    let mut spec = SliceToDrumPadSpec::with_defaults(
        TrackId::new(7),
        NonEmptyString::new("Breakbeat Kit".to_string()).unwrap(),
    );
    spec.choke_group = Some(ChokeGroupId::new(1).unwrap());

    let output = slice_to_drum_pad(
        &plan,
        &spec,
        SAMPLE_RATE,
        tb,
        ClipId::new(300),
        Tick::new(0),
        NonEmptyString::new("Breakbeat Groove".to_string()).unwrap(),
    )
    .unwrap();

    validate_sampler_matrix(&output.matrix, None).unwrap();
    assert_eq!(output.matrix.zones.len(), 4);
    assert_eq!(output.midi_clip.notes.len(), 4);

    for (idx, zone) in output.matrix.zones.iter().enumerate() {
        let expected_key = 36 + idx as u8;
        assert_eq!(zone.root_key, expected_key);
        assert_eq!(zone.key_range.low, expected_key);
        assert_eq!(zone.key_range.high, expected_key);
        assert_eq!(zone.choke_group, Some(ChokeGroupId::new(1).unwrap()));
        assert_eq!(zone.start_frame, plan.markers[idx].start_frame);
        assert_eq!(zone.end_frame, plan.markers[idx].end_frame);
    }

    let mut note_starts: Vec<u64> = output
        .midi_clip
        .notes
        .values()
        .map(|n| n.start_offset.get())
        .collect();
    note_starts.sort_unstable();
    assert_eq!(note_starts[0], 0);
    for w in note_starts.windows(2) {
        assert!(w[1] > w[0]);
    }
}

#[test]
fn strip_silence_dual_threshold_hysteresis_and_fail_fast_rejection() {
    let total_frames = SAMPLE_RATE as usize * 2;
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];

    for i in 12_000..30_000 {
        let s = (0.5 * (TAU * 440.0 * (i as f64 / f64::from(SAMPLE_RATE))).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }
    for i in 54_000..78_000 {
        let s = (0.6 * (TAU * 330.0 * (i as f64 / f64::from(SAMPLE_RATE))).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }

    let inverted = StripSilenceConfig {
        open_threshold_db: -42.0,
        close_threshold_db: -30.0,
        ..StripSilenceConfig::default()
    };
    let err = strip_silence(&left, &right, SAMPLE_RATE, &inverted).unwrap_err();
    assert!(matches!(
        err,
        AudioSlicingDspError::Core(AudioSlicingError::InvertedStripThresholds { .. })
    ));

    let cfg = StripSilenceConfig {
        open_threshold_db: -24.0,
        close_threshold_db: -40.0,
        min_active_ms: 40.0,
        min_silence_ms: 100.0,
        pre_pad_ms: 5.0,
        post_pad_ms: 10.0,
        edge_fade_ms: 4.0,
    };
    let regions = strip_silence(&left, &right, SAMPLE_RATE, &cfg).unwrap();
    assert_eq!(regions.len(), 2);
    validate_sliced_audio_regions(&regions, total_frames as u64).unwrap();
    assert!(regions[0].start_frame <= 12_000 && regions[0].end_frame >= 30_000);
    assert!(regions[1].start_frame <= 54_000 && regions[1].end_frame >= 78_000);
    assert!(regions[0].fade_in_frames > 0 && regions[0].fade_out_frames > 0);
    assert!(regions[0].peak_db > -10.0);
}

#[test]
fn empty_and_silent_audio_handled_cleanly_without_panic() {
    let tb = default_timebase();
    let xfade = AutoCrossfadeConfig::default();

    let empty_slices = slice_audio_buffer(
        &[],
        &[],
        SAMPLE_RATE,
        tb,
        &SliceMode::Transient {
            sensitivity: 1.5,
            min_gap_ms: 20.0,
            max_slices: 16,
        },
        &xfade,
    )
    .unwrap();
    assert!(empty_slices.is_empty());

    let silent = vec![0.0_f32; SAMPLE_RATE as usize];
    let silent_transients = slice_audio_buffer(
        &silent,
        &silent,
        SAMPLE_RATE,
        tb,
        &SliceMode::Transient {
            sensitivity: 1.5,
            min_gap_ms: 20.0,
            max_slices: 16,
        },
        &xfade,
    )
    .unwrap();
    assert!(silent_transients.is_empty());

    let silent_regions =
        strip_silence(&silent, &silent, SAMPLE_RATE, &StripSilenceConfig::default()).unwrap();
    assert!(silent_regions.is_empty());

    let empty_regions =
        strip_silence(&[], &[], SAMPLE_RATE, &StripSilenceConfig::default()).unwrap();
    assert!(empty_regions.is_empty());
}

#[test]
fn high_density_drum_loop_caps_slices_and_respects_max_pads() {
    let tb = default_timebase();
    let total_frames = SAMPLE_RATE as usize * 3;
    let hits: Vec<usize> = (0..48).map(|i| i * 3_000).collect();
    let (left, right) = synth_drum_loop(total_frames, &hits, 400.0, 320.0);

    let plan = build_audio_slice_plan(
        AudioClipId::new(22),
        AudioAssetId::new(33),
        &left,
        &right,
        SAMPLE_RATE,
        tb,
        SliceMode::Transient {
            sensitivity: 1.2,
            min_gap_ms: 30.0,
            max_slices: 24,
        },
        AutoCrossfadeConfig::default(),
    )
    .unwrap();
    assert!(!plan.markers.is_empty());
    assert!(plan.markers.len() <= 24);
    validate_slice_markers(plan.clip_id, &plan.markers, total_frames as u64).unwrap();

    let mut spec = SliceToDrumPadSpec::with_defaults(
        TrackId::new(9),
        NonEmptyString::new("Dense Kit".to_string()).unwrap(),
    );
    spec.max_pads = 16;
    let out = slice_to_drum_pad(
        &plan,
        &spec,
        SAMPLE_RATE,
        tb,
        ClipId::new(400),
        Tick::new(0),
        NonEmptyString::new("Dense Groove".to_string()).unwrap(),
    )
    .unwrap();
    assert!(out.matrix.zones.len() <= 16);
    validate_sampler_matrix(&out.matrix, None).unwrap();
}

#[test]
fn realtime_128_frame_vs_offline_parity_zero_alloc_and_click_free_boundaries() {
    let tb = default_timebase();
    let total_frames = SAMPLE_RATE as usize;
    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = i as f64 / f64::from(SAMPLE_RATE);
        left[i] = (0.6 * (TAU * 220.0 * t).sin()) as f32;
        right[i] = (0.6 * (TAU * 330.0 * t).sin()) as f32;
    }

    for curve in [
        AutoCrossfadeCurve::Linear,
        AutoCrossfadeCurve::EqualPower,
        AutoCrossfadeCurve::Logarithmic,
    ] {
        let xfade = AutoCrossfadeConfig {
            overlap_ms: 6.0,
            curve,
            snap_to_zero_crossing_frames: 128,
        };
        let markers = slice_audio_buffer(
            &left,
            &right,
            SAMPLE_RATE,
            tb,
            &SliceMode::EqualDivisions { divisions: 8 },
            &xfade,
        )
        .unwrap();

        let reordered = vec![
            markers[0],
            markers[3],
            markers[1],
            markers[5],
            markers[2],
            markers[7],
        ];
        let seq =
            CompiledSliceSequence::from_markers(&reordered, total_frames, SAMPLE_RATE, &xfade)
                .unwrap();
        let (offline_l, offline_r) = seq.render_offline(&left, &right).unwrap();
        assert_eq!(offline_l.len(), seq.total_frames());

        let mut rt_l = vec![0.0_f32; seq.total_frames()];
        let mut rt_r = vec![0.0_f32; seq.total_frames()];
        let mut block_l = [0.0_f32; BLOCK_FRAMES];
        let mut block_r = [0.0_f32; BLOCK_FRAMES];

        assert_no_alloc(|| {
            let mut offset = 0_usize;
            while offset < seq.total_frames() {
                let n = (seq.total_frames() - offset).min(BLOCK_FRAMES);
                seq.render_block(&left, &right, offset, &mut block_l[..n], &mut block_r[..n]);
                rt_l[offset..offset + n].copy_from_slice(&block_l[..n]);
                rt_r[offset..offset + n].copy_from_slice(&block_r[..n]);
                offset += n;
            }
        });

        let mut max_err = 0.0_f32;
        for i in 0..seq.total_frames() {
            let err_l = (rt_l[i] - offline_l[i]).abs();
            let err_r = (rt_r[i] - offline_r[i]).abs();
            max_err = max_err.max(err_l).max(err_r);
        }
        assert!(max_err <= 1e-6, "max_err {max_err} exceeded 1e-6");

        let mut max_step = 0.0_f32;
        for i in 1..offline_l.len() {
            let step_l = (offline_l[i] - offline_l[i - 1]).abs();
            let step_r = (offline_r[i] - offline_r[i - 1]).abs();
            max_step = max_step.max(step_l).max(step_r);
        }
        assert!(max_step < 0.25, "boundary step {max_step} indicates pop");
    }

    let mut gapped_l = vec![0.0_f32; total_frames];
    let mut gapped_r = vec![0.0_f32; total_frames];
    for i in 6_000..18_000 {
        let t = i as f64 / f64::from(SAMPLE_RATE);
        gapped_l[i] = (0.5 * (TAU * 260.0 * t).sin()) as f32;
        gapped_r[i] = (0.5 * (TAU * 390.0 * t).sin()) as f32;
    }
    for i in 28_000..42_000 {
        let t = i as f64 / f64::from(SAMPLE_RATE);
        gapped_l[i] = (0.5 * (TAU * 300.0 * t).sin()) as f32;
        gapped_r[i] = (0.5 * (TAU * 450.0 * t).sin()) as f32;
    }

    let regions = strip_silence(
        &gapped_l,
        &gapped_r,
        SAMPLE_RATE,
        &StripSilenceConfig::default(),
    )
    .unwrap();
    assert_eq!(regions.len(), 2);

    let (off_strip_l, off_strip_r) = render_strip_silence_regions_offline(
        &gapped_l,
        &gapped_r,
        SAMPLE_RATE,
        &regions,
        FadeCurveKind::EqualPower,
    )
    .unwrap();

    let mut rt_strip_l = vec![0.0_f32; total_frames];
    let mut rt_strip_r = vec![0.0_f32; total_frames];
    let mut blk_l = [0.0_f32; BLOCK_FRAMES];
    let mut blk_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        let mut offset = 0_usize;
        while offset < total_frames {
            let n = (total_frames - offset).min(BLOCK_FRAMES);
            render_strip_silence_regions_block(
                &gapped_l,
                &gapped_r,
                &regions,
                offset,
                FadeCurveKind::EqualPower,
                &mut blk_l[..n],
                &mut blk_r[..n],
            );
            rt_strip_l[offset..offset + n].copy_from_slice(&blk_l[..n]);
            rt_strip_r[offset..offset + n].copy_from_slice(&blk_r[..n]);
            offset += n;
        }
    });

    let mut strip_max_err = 0.0_f32;
    for i in 0..total_frames {
        strip_max_err = strip_max_err
            .max((rt_strip_l[i] - off_strip_l[i]).abs())
            .max((rt_strip_r[i] - off_strip_r[i]).abs());
    }
    assert!(strip_max_err <= 1e-6);

    let concat = CompiledSliceSequence::from_regions_concatenated(
        &regions,
        total_frames,
        128,
        FadeCurveKind::EqualPower,
    )
    .unwrap();
    let (concat_off_l, concat_off_r) = concat.render_offline(&gapped_l, &gapped_r).unwrap();
    assert_eq!(concat_off_l.len(), concat.total_frames());
    assert_eq!(concat_off_r.len(), concat.total_frames());
}
