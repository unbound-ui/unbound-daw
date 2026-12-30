use core::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;

use crate::BLOCK_FRAMES;

use super::{
    ActiveSnapshotSlot, BypassMode, RouterConfig, SnapshotBank, StudioChainRouterDsp, db_to_linear,
    offline_render_router_reference,
};

fn build_sine(frames: usize, freq_hz: f64, sr: f64, amp: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| ((TAU * freq_hz * (i as f64) / sr).sin() as f32) * amp)
        .collect()
}

#[test]
fn rt_zero_alloc_under_assert_no_alloc() {
    let cfg = RouterConfig::default();
    let mut router = match StudioChainRouterDsp::new(cfg) {
        Ok(r) => r,
        Err(err) => panic!("router init failed: {err}"),
    };
    let dry_l = [0.25_f32; BLOCK_FRAMES];
    let dry_r = [-0.25_f32; BLOCK_FRAMES];
    let wet_a_l = [0.5_f32; BLOCK_FRAMES];
    let wet_a_r = [-0.5_f32; BLOCK_FRAMES];
    let wet_b_l = [0.15_f32; BLOCK_FRAMES];
    let wet_b_r = [-0.15_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        router.set_bypass(BypassMode::Active);
        router.select_slot(ActiveSnapshotSlot::B);
        let _ = router.process_block(
            &dry_l, &dry_r, &wet_a_l, &wet_a_r, &wet_b_l, &wet_b_r, &mut out_l, &mut out_r,
        );
        router.set_bypass(BypassMode::Bypassed);
        let _ = router.process_block(
            &dry_l, &dry_r, &wet_a_l, &wet_a_r, &wet_b_l, &wet_b_r, &mut out_l, &mut out_r,
        );
    });
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}

#[test]
fn rt_crossfade_matches_offline_reference_within_1e6() {
    let total = 1024;
    let sr = 48_000.0;
    let dry_l = build_sine(total, 220.0, sr, 0.35);
    let dry_r = build_sine(total, 220.0, sr, 0.35);
    let wet_a_l = build_sine(total, 440.0, sr, 0.65);
    let wet_a_r = build_sine(total, 440.0, sr, 0.65);
    let wet_b_l = build_sine(total, 660.0, sr, 0.25);
    let wet_b_r = build_sine(total, 660.0, sr, 0.25);

    let cfg = RouterConfig {
        sample_rate_hz: sr,
        crossfade_frames: 128,
        loudness_match_enabled: true,
        ..RouterConfig::default()
    };
    let snapshots = SnapshotBank::default();
    let bypass_events = [(256, BypassMode::Bypassed), (640, BypassMode::Active)];
    let slot_events = [(128, ActiveSnapshotSlot::B), (512, ActiveSnapshotSlot::A)];

    let (ref_l, ref_r) = match offline_render_router_reference(
        cfg,
        snapshots,
        &bypass_events,
        &slot_events,
        &dry_l,
        &dry_r,
        &wet_a_l,
        &wet_a_r,
        &wet_b_l,
        &wet_b_r,
    ) {
        Ok(res) => res,
        Err(err) => panic!("offline reference failed: {err}"),
    };

    for block_size in [16_usize, 64, 128] {
        let mut router = match StudioChainRouterDsp::new(cfg) {
            Ok(r) => r,
            Err(err) => panic!("router init failed: {err}"),
        };
        let mut out_l = vec![0.0_f32; total];
        let mut out_r = vec![0.0_f32; total];

        let mut offset = 0;
        while offset < total {
            for &(ev_frame, mode) in &bypass_events {
                if ev_frame == offset {
                    router.set_bypass(mode);
                }
            }
            for &(ev_frame, slot) in &slot_events {
                if ev_frame == offset {
                    router.select_slot(slot);
                }
            }
            let end = (offset + block_size).min(total);
            router.process_block(
                &dry_l[offset..end],
                &dry_r[offset..end],
                &wet_a_l[offset..end],
                &wet_a_r[offset..end],
                &wet_b_l[offset..end],
                &wet_b_r[offset..end],
                &mut out_l[offset..end],
                &mut out_r[offset..end],
            );
            offset = end;
        }

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total {
            let dl = (out_l[i] - ref_l[i]).abs();
            let dr = (out_r[i] - ref_r[i]).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "block_size={block_size} max_abs_diff={max_abs_diff} exceeded 1e-6"
        );
    }
}

#[test]
fn equal_loudness_gain_alignment_converges_toward_dry_rms() {
    let total = 24_000;
    let sr = 48_000.0;
    let dry_amp = 0.25_f32;
    let wet_amp = dry_amp * (db_to_linear(6.0) as f32);
    let dry = build_sine(total, 440.0, sr, dry_amp);
    let wet = build_sine(total, 440.0, sr, wet_amp);

    let cfg = RouterConfig {
        sample_rate_hz: sr,
        crossfade_frames: 64,
        loudness_match_enabled: true,
        loudness_tau_ms: 30.0,
        ..RouterConfig::default()
    };
    let mut router = match StudioChainRouterDsp::new(cfg) {
        Ok(r) => r,
        Err(err) => panic!("router init failed: {err}"),
    };
    let mut out_l = vec![0.0_f32; total];
    let mut out_r = vec![0.0_f32; total];
    let telemetry =
        router.process_block(&dry, &dry, &wet, &wet, &wet, &wet, &mut out_l, &mut out_r);

    assert!(
        (telemetry.loudness_gain_db - (-6.0)).abs() < 0.35,
        "expected ~-6 dB compensation, got {} dB",
        telemetry.loudness_gain_db
    );
}

#[test]
fn snapshot_bank_operations_and_nan_sanitization() {
    let mut bank = SnapshotBank::default();
    assert!(bank.set_param(ActiveSnapshotSlot::A, 0, 0.75).is_ok());
    assert!(bank.set_param(ActiveSnapshotSlot::A, 1, f32::NAN).is_ok());
    assert_eq!(bank.slot_a.values[1], 0.0);
    bank.copy_a_to_b();
    assert_eq!(bank.slot_b.values[0], 0.75);
    assert!(bank.set_param(ActiveSnapshotSlot::B, 0, 0.25).is_ok());
    bank.swap_ab();
    assert_eq!(bank.slot_a.values[0], 0.25);
    assert_eq!(bank.slot_b.values[0], 0.75);
    assert!(bank.set_param(ActiveSnapshotSlot::A, 99, 0.5).is_err());
}
