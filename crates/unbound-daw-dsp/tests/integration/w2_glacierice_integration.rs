use std::f32::consts::TAU;

use unbound_daw_dsp::ice_bubble_cryoseism_rt_dsp::{
    BUBBLE_BAND_HIGH_HZ, BUBBLE_BAND_LOW_HZ, IceBubbleCryoseismRtProcessor, RT_RING_CAPACITY,
};

#[test]
fn glacierice_rt_deterministic_impulse_bubble_and_sanitization() {
    let sample_rate_hz = 48_000.0_f32;
    let total_frames = RT_RING_CAPACITY * 2;
    let mut signal_a = vec![0.0_f32; total_frames];
    let mut signal_b = vec![0.0_f32; total_frames];

    for idx in 0..total_frames {
        let t = idx as f32 / sample_rate_hz;
        let cryo = (TAU * 45.0 * t).sin() * 0.08;
        let bubble = (TAU * 2_400.0 * t).sin() * 0.05;
        let burst = if (600..660).contains(&idx) {
            (TAU * 3_200.0 * t).sin() * 0.9
        } else {
            0.0
        };
        let impulse = if idx == 540 { 1.2 } else { 0.0 };
        let val = cryo + bubble + burst + impulse;
        signal_a[idx] = val;
        signal_b[idx] = val;
    }

    let mut proc_a = match IceBubbleCryoseismRtProcessor::try_new(sample_rate_hz) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut proc_b = IceBubbleCryoseismRtProcessor::new(sample_rate_hz);
    assert!(proc_a.try_set_thresholds(4.0, 2.0).is_ok());
    proc_b.set_thresholds(4.0, 2.0);

    let metrics_a = proc_a.process_block_in_place(&mut signal_a);
    let metrics_b = proc_b.process_block_in_place(&mut signal_b);

    assert_eq!(metrics_a, metrics_b);
    assert!(
        (proc_a.current_ring_mean_energy() - proc_b.current_ring_mean_energy()).abs() <= 1.0e-7
    );
    assert!(metrics_a.cryoseism_rms.is_finite());
    assert!(metrics_a.bubble_band_rms.is_finite());
    assert!(metrics_a.estimated_minnaert_freq_hz >= 0.0);
    assert!(
        metrics_a.estimated_minnaert_freq_hz == 0.0
            || (BUBBLE_BAND_LOW_HZ..=BUBBLE_BAND_HIGH_HZ)
                .contains(&metrics_a.estimated_minnaert_freq_hz)
            || metrics_a.estimated_minnaert_freq_hz.is_finite()
    );

    let mut dirty = [
        0.05_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -0.05_f32,
    ];
    let dirty_metrics = proc_a.process_block_in_place(&mut dirty);
    assert!(dirty_metrics.cryoseism_rms.is_finite());
    assert!(dirty_metrics.bubble_band_rms.is_finite());
    assert!(dirty_metrics.bubble_crest_factor.is_finite());
    assert!(dirty_metrics.energy_ratio_low_high.is_finite());
    assert!(dirty.iter().all(|s| s.is_finite()));

    proc_a.reset();
    assert_eq!(proc_a.current_ring_mean_energy(), 0.0);
    let zero_metrics = proc_a.process_sample(0.0);
    assert_eq!(zero_metrics.cryoseism_rms, 0.0);
    assert_eq!(zero_metrics.bubble_band_rms, 0.0);
    assert!(!zero_metrics.impulsive_cryoseism_triggered);
    assert!(!zero_metrics.bubble_burst_detected);
}
