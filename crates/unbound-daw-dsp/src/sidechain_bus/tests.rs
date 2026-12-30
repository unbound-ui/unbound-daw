use std::f64::consts::PI;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::sidechain_routing::{SidechainFilterMode, SidechainFilterSpec};

use super::{
    DuckingTelemetryFrame, ParallelBusMixer, PhaseCoherenceStatus, SidechainBusConfig,
    SidechainBusProcessor, SidechainKeySourceBuffer, TELEMETRY_RING_CAPACITY,
    check_parallel_phase_coherence, db_to_linear, evaluate_sidechain_filter_magnitude_db,
};

#[test]
fn kick_impulse_ducks_bass_by_at_least_6db_and_zero_when_disabled() {
    let sr = 48_000.0;
    let block_size = 1_024;
    let mut cfg = SidechainBusConfig::default();
    cfg.compressor.threshold_db = -26.0;
    cfg.compressor.ratio = 10.0;
    cfg.compressor.attack_ms = 1.0;
    cfg.compressor.release_ms = 80.0;
    cfg.compressor.knee_db = 0.0;
    cfg.filter = SidechainFilterSpec {
        mode: SidechainFilterMode::Off,
        cutoff_hz: 120.0,
        q: 0.707,
    };
    cfg.max_block_size = block_size;
    cfg.telemetry_hop_samples = 32;

    let mut proc = SidechainBusProcessor::new(cfg, sr).expect("create processor");

    let mut bass_l = vec![0.0; block_size];
    let mut bass_r = vec![0.0; block_size];
    let mut kick_l = vec![0.0; block_size];
    let mut kick_r = vec![0.0; block_size];

    for i in 0..block_size {
        let t = i as f64 / sr;
        let bass = 0.5 * (2.0 * PI * 55.0 * t).sin();
        bass_l[i] = bass;
        bass_r[i] = bass;

        let kick = if (128..640).contains(&i) {
            let env = (-((i - 128) as f64) / 280.0).exp();
            0.95 * env * (2.0 * PI * 65.0 * t).sin()
        } else {
            0.0
        };
        kick_l[i] = kick;
        kick_r[i] = kick;
    }

    let mut out_l = vec![0.0; block_size];
    let mut out_r = vec![0.0; block_size];
    let key_sources = [SidechainKeySourceBuffer {
        left: &kick_l,
        right: &kick_r,
        gain_linear: db_to_linear(0.0),
    }];

    assert_no_alloc(|| {
        proc.process_block_rt(&bass_l, &bass_r, &key_sources, &mut out_l, &mut out_r)
            .expect("process block rt");
    });

    assert!(
        proc.compressor().peak_gain_reduction_db() >= 6.0,
        "expected >= 6 dB gain reduction, got {:.2} dB",
        proc.compressor().peak_gain_reduction_db()
    );
    assert!(proc.telemetry().peak_gain_reduction_db() >= 6.0);
    assert!(!proc.telemetry().is_empty());

    let mut ordered = [DuckingTelemetryFrame::default(); TELEMETRY_RING_CAPACITY];
    let count = proc.telemetry().copy_ordered_into(&mut ordered);
    assert!(count > 0);

    proc.set_sidechain_enabled(false);
    proc.telemetry_mut().reset_peak();
    assert_no_alloc(|| {
        proc.process_block_rt(&bass_l, &bass_r, &key_sources, &mut out_l, &mut out_r)
            .expect("process disabled rt");
    });

    assert!((proc.telemetry().peak_gain_reduction_db()).abs() < 1e-6);
    for i in 0..block_size {
        assert!((out_l[i] - bass_l[i]).abs() < 1e-12);
        assert!((out_r[i] - bass_r[i]).abs() < 1e-12);
    }
}

#[test]
fn key_listen_routes_filtered_sidechain_key_to_output_without_alloc() {
    let sr = 48_000.0;
    let block_size = 512;
    let cfg = SidechainBusConfig {
        filter: SidechainFilterSpec {
            mode: SidechainFilterMode::HighPass,
            cutoff_hz: 150.0,
            q: 0.707,
        },
        key_listen: true,
        max_block_size: block_size,
        ..SidechainBusConfig::default()
    };

    let mut proc = SidechainBusProcessor::new(cfg, sr).expect("create processor");
    let main_l = vec![0.0; block_size];
    let main_r = vec![0.0; block_size];
    let mut key_l = vec![0.0; block_size];
    let mut key_r = vec![0.0; block_size];
    for i in 0..block_size {
        let t = i as f64 / sr;
        let tone = 0.7 * (2.0 * PI * 1_000.0 * t).sin();
        key_l[i] = tone;
        key_r[i] = tone;
    }

    let mut out_l = vec![0.0; block_size];
    let mut out_r = vec![0.0; block_size];
    let key_sources = [SidechainKeySourceBuffer {
        left: &key_l,
        right: &key_r,
        gain_linear: 1.0,
    }];

    assert_no_alloc(|| {
        proc.process_block_rt(&main_l, &main_r, &key_sources, &mut out_l, &mut out_r)
            .expect("key listen rt");
    });

    let peak_out = out_l.iter().fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    assert!(peak_out > 0.5, "key listen must output audible key signal");

    let low_mag = evaluate_sidechain_filter_magnitude_db(cfg.filter, 30.0, sr);
    let high_mag = evaluate_sidechain_filter_magnitude_db(cfg.filter, 2_000.0, sr);
    assert!(high_mag - low_mag > 12.0);
}

#[test]
fn parallel_phase_coherence_detects_aligned_and_inverted_phase() {
    let sr = 48_000.0;
    let len = 512;
    let mut dry_l = vec![0.0; len];
    let mut dry_r = vec![0.0; len];
    let mut wet_aligned_l = vec![0.0; len];
    let mut wet_aligned_r = vec![0.0; len];
    let mut wet_inverted_l = vec![0.0; len];
    let mut wet_inverted_r = vec![0.0; len];

    for i in 0..len {
        let s = 0.6 * (2.0 * PI * 220.0 * i as f64 / sr).sin();
        dry_l[i] = s;
        dry_r[i] = s;
        wet_aligned_l[i] = s * 0.8;
        wet_aligned_r[i] = s * 0.8;
        wet_inverted_l[i] = -s * 0.8;
        wet_inverted_r[i] = -s * 0.8;
    }

    let aligned =
        check_parallel_phase_coherence(&dry_l, &dry_r, &wet_aligned_l, &wet_aligned_r, 0, 0);
    assert_eq!(aligned.status, PhaseCoherenceStatus::Aligned);
    assert!(aligned.correlation > 0.99);
    assert!(!aligned.recommend_phase_invert);

    let inverted =
        check_parallel_phase_coherence(&dry_l, &dry_r, &wet_inverted_l, &wet_inverted_r, 0, 0);
    assert_eq!(inverted.status, PhaseCoherenceStatus::InvertedPhase);
    assert!(inverted.correlation < -0.99);
    assert!(inverted.recommend_phase_invert);

    let mixer = ParallelBusMixer::new(0.5, true, true);
    let mut out_l = vec![0.0; len];
    let mut out_r = vec![0.0; len];
    assert_no_alloc(|| {
        mixer.mix_block_rt(
            &dry_l,
            &dry_r,
            &wet_inverted_l,
            &wet_inverted_r,
            &mut out_l,
            &mut out_r,
        );
    });
    let fixed_peak = out_l.iter().fold(0.0_f64, |acc, &v| acc.max(v.abs()));
    assert!(fixed_peak > 0.45);
}
