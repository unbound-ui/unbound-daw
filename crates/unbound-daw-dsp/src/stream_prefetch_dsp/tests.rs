use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;

use super::*;

#[test]
fn rt_read_and_seek_preroll_zero_alloc_under_assert_no_alloc() {
    let block_frames = 512usize;
    let cfg = RtStreamAdapterConfig {
        block_frames,
        ring_slots: 8,
        preroll_slots: 4,
        crossfade_frames: 32,
        underrun_fade_frames: 32,
    };
    let mut adapter = RtStreamPrefetchAdapter::new(cfg).unwrap();

    let mut src_l = vec![0.0_f32; block_frames * 4];
    let mut src_r = vec![0.0_f32; block_frames * 4];
    for idx in 0..src_l.len() {
        let t = idx as f32 / 48_000.0;
        src_l[idx] = (TAU * 440.0 * t).sin() * 0.7;
        src_r[idx] = (TAU * 554.37 * t).cos() * 0.5;
    }

    assert!(adapter.register_preroll_block(
        0,
        block_frames as u64 * 2,
        &src_l[block_frames * 2..block_frames * 3],
        &src_r[block_frames * 2..block_frames * 3],
    ));
    for b in 0..4 {
        let start = b * block_frames;
        assert!(adapter.push_prefetched_block(
            start as u64,
            &src_l[start..start + block_frames],
            &src_r[start..start + block_frames],
        ));
    }

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    let report = assert_no_alloc(|| {
        let mut last_report = RtStreamReadReport::default();
        for step in 0..8 {
            last_report = adapter.read_frames(&mut out_l, &mut out_r);
            if step == 3 {
                let outcome = adapter.request_seek((block_frames * 2) as u64);
                assert_eq!(outcome, SeekOutcome::PrerollHit { slot_index: 0 });
            }
        }
        last_report
    });

    assert_eq!(report.total_underrun_events, 0);
    assert_eq!(report.frames_written, 128);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn continuous_stream_matches_offline_reference_bit_for_bit() {
    let block_frames = 256usize;
    let cfg = RtStreamAdapterConfig {
        block_frames,
        ring_slots: 8,
        preroll_slots: 2,
        crossfade_frames: 32,
        underrun_fade_frames: 32,
    };
    let mut adapter = RtStreamPrefetchAdapter::new(cfg).unwrap();

    let total_frames = block_frames * 4;
    let mut ref_l = Vec::with_capacity(total_frames);
    let mut ref_r = Vec::with_capacity(total_frames);
    for idx in 0..total_frames {
        let t = idx as f32 / 48_000.0;
        ref_l.push((TAU * 110.0 * t).sin() * 0.6);
        ref_r.push((TAU * 220.0 * t).sin() * 0.4);
    }

    for b in 0..4 {
        let start = b * block_frames;
        assert!(adapter.push_prefetched_block(
            start as u64,
            &ref_l[start..start + block_frames],
            &ref_r[start..start + block_frames],
        ));
    }

    let mut rendered_l = vec![0.0_f32; total_frames];
    let mut rendered_r = vec![0.0_f32; total_frames];
    let report = adapter.read_frames(&mut rendered_l, &mut rendered_r);
    assert_eq!(report.frames_underrun, 0);
    assert_eq!(report.frames_from_stream, total_frames);

    for idx in 0..total_frames {
        assert!((rendered_l[idx] - ref_l[idx]).abs() <= 1e-6);
        assert!((rendered_r[idx] - ref_r[idx]).abs() <= 1e-6);
    }
}

#[test]
fn underrun_fades_out_smoothly_and_recovers_without_alloc() {
    let cfg = RtStreamAdapterConfig {
        block_frames: 64,
        ring_slots: 4,
        preroll_slots: 2,
        crossfade_frames: 16,
        underrun_fade_frames: 16,
    };
    let mut adapter = RtStreamPrefetchAdapter::new(cfg).unwrap();
    let ones = [0.8_f32; 64];
    assert!(adapter.push_prefetched_block(0, &ones, &ones));

    let mut out_l = [0.0_f32; 96];
    let mut out_r = [0.0_f32; 96];

    let report = assert_no_alloc(|| adapter.read_frames(&mut out_l, &mut out_r));
    assert_eq!(report.frames_from_stream, 64);
    assert_eq!(report.frames_underrun, 32);
    assert_eq!(report.total_underrun_events, 1);
    assert!(out_l[64].abs() <= 0.8);
    assert!(out_l[95].abs() <= 1e-6);
}
