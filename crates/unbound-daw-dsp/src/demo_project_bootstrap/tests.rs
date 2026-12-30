use assert_no_alloc::assert_no_alloc;

use super::presets::{
    ALL_DEMO_PROJECT_IDS, DemoBootstrapError, default_spec_for_demo, demo_preset_metadata,
};
use super::renderer::DemoProjectBootstrapper;
use super::synth_stems::{DEMO_SOFT_LIMITER_CEILING, soft_limit_stereo_pair};
use super::verify::{
    MAX_ALLOWED_PEAK_DBFS, MAX_RT_OFFLINE_ERROR, MAX_TARGET_RMS_DBFS, MIN_TARGET_RMS_DBFS,
    measure_acoustic_envelope, measure_block_invariance,
};
use super::{DEMO_BOOTSTRAP_BLOCK_FRAMES, DemoBootstrapSpec, DemoProjectId};

#[test]
fn rt_process_block_zero_alloc_500_x_128_all_demos() {
    for demo_id in ALL_DEMO_PROJECT_IDS {
        let spec = default_spec_for_demo(demo_id);
        let Ok(mut engine) = DemoProjectBootstrapper::new(spec) else {
            panic!("failed to construct bootstrapper for {:?}", demo_id);
        };
        let mut out_l = [0.0_f32; DEMO_BOOTSTRAP_BLOCK_FRAMES];
        let mut out_r = [0.0_f32; DEMO_BOOTSTRAP_BLOCK_FRAMES];

        assert_no_alloc(|| {
            for _ in 0..500 {
                engine.process_block_rt(&mut out_l, &mut out_r);
            }
        });

        assert_eq!(
            engine.frame_cursor(),
            500 * DEMO_BOOTSTRAP_BLOCK_FRAMES as u64
        );
    }
}

#[test]
fn rt_vs_offline_invariance_across_block_sizes() {
    let total_frames = 48_000 * 2;
    for demo_id in ALL_DEMO_PROJECT_IDS {
        let spec = default_spec_for_demo(demo_id);
        for block_size in [64_usize, 128, 256, 512] {
            let Ok(report) = measure_block_invariance(spec, total_frames, block_size) else {
                panic!(
                    "invariance check failed for {:?} block {}",
                    demo_id, block_size
                );
            };
            assert!(
                report.max_abs_error <= MAX_RT_OFFLINE_ERROR,
                "demo {:?} block {} error {} exceeded {}",
                demo_id,
                block_size,
                report.max_abs_error,
                MAX_RT_OFFLINE_ERROR
            );
        }
    }
}

#[test]
fn acoustic_envelope_meets_peak_rms_and_finiteness_gates() {
    let total_frames = 48_000 * 6;
    for demo_id in ALL_DEMO_PROJECT_IDS {
        let spec = default_spec_for_demo(demo_id);
        let Ok(mut engine) = DemoProjectBootstrapper::new(spec) else {
            panic!("failed to construct bootstrapper");
        };
        let mut out_l = vec![0.0_f32; total_frames];
        let mut out_r = vec![0.0_f32; total_frames];
        engine.render_offline_stereo(total_frames, &mut out_l, &mut out_r);

        let report = measure_acoustic_envelope(&out_l, &out_r);
        assert_eq!(
            report.non_finite_count, 0,
            "demo {:?} produced non-finite",
            demo_id
        );
        assert_eq!(
            report.denormal_count, 0,
            "demo {:?} produced denormal",
            demo_id
        );
        assert!(
            report.peak_dbfs <= MAX_ALLOWED_PEAK_DBFS,
            "demo {:?} peak_dbfs {} > {}",
            demo_id,
            report.peak_dbfs,
            MAX_ALLOWED_PEAK_DBFS
        );
        assert!(
            report.rms_dbfs >= MIN_TARGET_RMS_DBFS && report.rms_dbfs <= MAX_TARGET_RMS_DBFS,
            "demo {:?} rms_dbfs {} outside [{}, {}]",
            demo_id,
            report.rms_dbfs,
            MIN_TARGET_RMS_DBFS,
            MAX_TARGET_RMS_DBFS
        );
    }
}

#[test]
fn golden_checksum_is_deterministic_and_distinct_per_demo() {
    let frames = 16_384;
    let mut checksums = [0_u64; 3];
    for (idx, demo_id) in ALL_DEMO_PROJECT_IDS.iter().copied().enumerate() {
        let spec = default_spec_for_demo(demo_id);
        let Ok(mut engine) = DemoProjectBootstrapper::new(spec) else {
            panic!("failed to construct bootstrapper");
        };
        let c1 = engine.compute_golden_checksum(frames);
        let c2 = engine.compute_golden_checksum(frames);
        assert_eq!(c1, c2, "checksum not deterministic for {:?}", demo_id);
        checksums[idx] = c1;
    }
    assert_ne!(checksums[0], checksums[1]);
    assert_ne!(checksums[1], checksums[2]);
    assert_ne!(checksums[0], checksums[2]);
}

#[test]
fn preset_titles_and_track_counts_match_contract() {
    let synth = demo_preset_metadata(DemoProjectId::SynthwaveCityNight);
    assert_eq!(synth.title_zh, "霓虹合成器之夜");
    assert_eq!(synth.track_count, 8);
    assert_eq!(synth.default_bpm_milli, 118_000);

    let lofi = demo_preset_metadata(DemoProjectId::LoFiStudyGroove);
    assert_eq!(lofi.title_zh, "雨夜松弛节拍");
    assert_eq!(lofi.track_count, 6);
    assert_eq!(lofi.default_bpm_milli, 84_000);

    let pop = demo_preset_metadata(DemoProjectId::AcousticPopSketch);
    assert_eq!(pop.title_zh, "明快流行编曲草图");
    assert_eq!(pop.track_count, 6);
    assert_eq!(pop.default_bpm_milli, 124_000);
}

#[test]
fn track_summaries_report_active_notes_and_finite_levels() {
    let spec = default_spec_for_demo(DemoProjectId::SynthwaveCityNight);
    let Ok(mut engine) = DemoProjectBootstrapper::new(spec) else {
        panic!("failed to construct bootstrapper");
    };
    let frames = 48_000 * 4;
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    engine.render_offline_stereo(frames, &mut out_l, &mut out_r);
    let summaries = engine.track_summaries();
    assert_eq!(summaries[0].title_zh, "底鼓");
    assert!(summaries[0].active_notes >= 4);
    assert!(summaries[0].peak_dbfs.is_finite());
    assert!(summaries[0].rms_dbfs.is_finite());
    assert_eq!(summaries[7].title_zh, "母线柔和限幅");
}

#[test]
fn invalid_specs_return_explicit_errors() {
    let bad_sr = DemoBootstrapSpec {
        demo_id: DemoProjectId::SynthwaveCityNight,
        sample_rate_hz: 1_000,
        bpm_milli: 120_000,
        total_bars: 4,
        seed: 1,
    };
    assert!(matches!(
        DemoProjectBootstrapper::new(bad_sr),
        Err(DemoBootstrapError::InvalidSampleRate(1_000))
    ));

    let bad_bpm = DemoBootstrapSpec {
        demo_id: DemoProjectId::LoFiStudyGroove,
        sample_rate_hz: 48_000,
        bpm_milli: 10_000,
        total_bars: 4,
        seed: 1,
    };
    assert!(matches!(
        DemoProjectBootstrapper::new(bad_bpm),
        Err(DemoBootstrapError::InvalidBpmMilli(10_000))
    ));

    let bad_bars = DemoBootstrapSpec {
        demo_id: DemoProjectId::AcousticPopSketch,
        sample_rate_hz: 48_000,
        bpm_milli: 120_000,
        total_bars: 0,
        seed: 1,
    };
    assert!(matches!(
        DemoProjectBootstrapper::new(bad_bars),
        Err(DemoBootstrapError::InvalidTotalBars(0))
    ));
}

#[test]
fn soft_limiter_sanitizes_non_finite_and_bounds_extremes() {
    let (l, r) = soft_limit_stereo_pair(f32::NAN, f32::INFINITY, DEMO_SOFT_LIMITER_CEILING);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    let (hl, hr) = soft_limit_stereo_pair(100.0, -100.0, DEMO_SOFT_LIMITER_CEILING);
    assert!(hl <= DEMO_SOFT_LIMITER_CEILING);
    assert!(hr >= -DEMO_SOFT_LIMITER_CEILING);
}
