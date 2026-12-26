use std::env;
use std::fs;

use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::{
    AcousticGatePolicy, DEMO_TOTAL_TICKS, DspError, DspNodeRegistry, OfflineRenderConfig,
    OfflineRenderer, RenderSeed, WavFormat, analyze_stereo_slices_detailed, build_demo_project,
    read_wav_stereo,
};

#[test]
fn demo_project_passes_headless_acoustic_gate_and_bit_exact_repeatability() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    assert!(project.validate(&registry).is_ok());
    assert_eq!(project.tracks.len(), 5);
    assert_eq!(project.buses.len(), 3);
    assert!(project.master_fx.is_some());

    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x2026_DA00_0001);
    let end_frame = project
        .timebase
        .tick_to_sample(Tick::new(DEMO_TOTAL_TICKS), sr, RoundingMode::Nearest)
        .unwrap();

    let tmp_dir = env::temp_dir().join(format!("unbound_daw_wav_gate_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).unwrap();
    let wav_f32_path = tmp_dir.join("demo_f32.wav");
    let wav_pcm24_path = tmp_dir.join("demo_pcm24.wav");
    let wav_pcm16_path = tmp_dir.join("demo_pcm16.wav");

    let report_a = OfflineRenderer::render_to_wav(
        &project,
        OfflineRenderConfig {
            sample_rate: sr,
            seed,
            start: SampleFrame::ZERO,
            end: end_frame,
            format: WavFormat::Float32,
        },
        &wav_f32_path,
        &registry,
    )
    .unwrap();

    let (read_sr, left_a, right_a) = read_wav_stereo(&wav_f32_path).unwrap();
    assert_eq!(read_sr, sr);
    assert_eq!(left_a.len() as u64, end_frame.get());
    assert_eq!(right_a.len() as u64, end_frame.get());

    let disk_report = analyze_stereo_slices_detailed(&left_a, &right_a, sr);
    let gate_res = AcousticGatePolicy::clean_mix().evaluate(&disk_report);
    assert!(
        gate_res.passed,
        "demo project failed clean_mix acoustic gate: {:?} (report: lufs={}, gated={}, dbtp={}, rms={}, dc_l={}, dc_r={})",
        gate_res.violations,
        disk_report.integrated_lufs,
        disk_report.lufs_gated,
        disk_report.true_peak_dbtp,
        disk_report.core.rms_dbfs,
        disk_report.core.dc_offset_l,
        disk_report.core.dc_offset_r
    );
    assert_eq!(disk_report.core.nan_inf_count, 0);
    assert_eq!(disk_report.core.clip_sample_count, 0);
    assert!(
        (-36.0..=-6.0).contains(&disk_report.core.rms_dbfs),
        "rms_dbfs out of range: {}",
        disk_report.core.rms_dbfs
    );
    assert!(
        disk_report.core.band_energies.low_dbfs > -60.0,
        "low band too quiet: {}",
        disk_report.core.band_energies.low_dbfs
    );
    assert!(
        disk_report.core.band_energies.mid_dbfs > -60.0,
        "mid band too quiet: {}",
        disk_report.core.band_energies.mid_dbfs
    );
    assert!(
        disk_report.core.band_energies.high_dbfs > -60.0,
        "high band too quiet: {}",
        disk_report.core.band_energies.high_dbfs
    );
    assert!(disk_report.core.approx_lufs.is_finite());
    assert!(disk_report.integrated_lufs.is_finite());
    assert!(disk_report.lufs_gated);
    assert!(disk_report.true_peak_dbtp < -0.05);
    assert_eq!(disk_report.core.frame_count, report_a.frame_count);

    let buf_b =
        OfflineRenderer::render_buffer(&project, sr, seed, SampleFrame::ZERO, end_frame, &registry)
            .unwrap();
    let mut max_abs_diff = 0.0_f32;
    for i in 0..left_a.len() {
        max_abs_diff = max_abs_diff
            .max((left_a[i] - buf_b.left[i]).abs())
            .max((right_a[i] - buf_b.right[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    for (fmt, path) in [
        (WavFormat::Pcm24, &wav_pcm24_path),
        (WavFormat::Pcm16, &wav_pcm16_path),
    ] {
        let rep = OfflineRenderer::render_to_wav(
            &project,
            OfflineRenderConfig {
                sample_rate: sr,
                seed,
                start: SampleFrame::ZERO,
                end: SampleFrame::new(48_000),
                format: fmt,
            },
            path,
            &registry,
        )
        .unwrap();
        assert_eq!(rep.nan_inf_count, 0);
        let (r_sr, r_l, r_r) = read_wav_stereo(path).unwrap();
        assert_eq!(r_sr, sr);
        assert_eq!(r_l.len(), 48_000);
        assert_eq!(r_r.len(), 48_000);
    }

    assert!(matches!(
        OfflineRenderer::render_buffer(
            &project,
            sr,
            seed,
            SampleFrame::new(100),
            SampleFrame::new(100),
            &registry,
        ),
        Err(DspError::InvalidRenderRange { .. })
    ));

    let _ = fs::remove_dir_all(&tmp_dir);
}
