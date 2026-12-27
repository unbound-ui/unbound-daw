use std::sync::Arc;

use unbound_daw_core::acoustic::{AcousticGatePolicy, GateVerdictStatus, SILENCE_DBFS};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::demo::{DEMO_TOTAL_TICKS, build_demo_project};
use unbound_daw_dsp::offline::{OfflineRenderConfig, OfflineRenderer, WavFormat};
use unbound_daw_dsp::plan::CompiledRenderPlan;
use unbound_daw_dsp::registry::DspNodeRegistry;
use unbound_daw_dsp::telemetry::{ExportAcousticSummary, analyze_stereo_slices_detailed};
use unbound_daw_dsp::{RenderSeed, TempoIntegrator};

#[test]
fn constant_tempo_map_explicit_vs_default_is_byte_identical() {
    let registry = DspNodeRegistry::new();
    let sample_rate = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(42);

    let base_project = build_demo_project().unwrap();
    assert!(base_project.tempo_map.is_none());

    let mut explicit_project = (*base_project).clone();
    explicit_project.tempo_map = Some(TempoMap::constant(explicit_project.timebase));
    let explicit_project = Arc::new(explicit_project);

    let end_frame = SampleFrame::new(48_000);
    let buf_a = OfflineRenderer::render_buffer(
        &base_project,
        sample_rate,
        seed,
        SampleFrame::new(0),
        end_frame,
        &registry,
    )
    .unwrap();
    let buf_b = OfflineRenderer::render_buffer(
        &explicit_project,
        sample_rate,
        seed,
        SampleFrame::new(0),
        end_frame,
        &registry,
    )
    .unwrap();

    assert_eq!(buf_a.left.len(), buf_b.left.len());
    for (a, b) in buf_a.left.iter().zip(buf_b.left.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for (a, b) in buf_a.right.iter().zip(buf_b.right.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }

    let tmp_dir = std::env::temp_dir().join("unbound_daw_e6_modular_parity");
    let wav_a = tmp_dir.join("const_none.wav");
    let wav_b = tmp_dir.join("const_explicit.wav");
    let cfg = OfflineRenderConfig {
        sample_rate,
        seed,
        start: SampleFrame::new(0),
        end: SampleFrame::new(12_000),
        format: WavFormat::Float32,
    };
    let _ = OfflineRenderer::render_to_wav(&base_project, cfg, &wav_a, &registry).unwrap();
    let _ = OfflineRenderer::render_to_wav(&explicit_project, cfg, &wav_b, &registry).unwrap();
    assert_eq!(
        std::fs::read(&wav_a).unwrap(),
        std::fs::read(&wav_b).unwrap()
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn dsp_telemetry_reexports_authoritative_export_acoustic_summary() {
    let registry = DspNodeRegistry::new();
    let sample_rate = SampleRate::new(48_000).unwrap();
    let project = build_demo_project().unwrap();
    let plan =
        CompiledRenderPlan::compile(&project, sample_rate, RenderSeed::new(7), &registry).unwrap();
    assert!(plan.tempo_integrator().is_constant());
    const { assert!(DEMO_TOTAL_TICKS > 0) };

    let integrator = TempoIntegrator::from_project(&project, sample_rate).unwrap();
    assert!(integrator.is_constant());

    let rendered = OfflineRenderer::render_buffer_detailed(
        &project,
        sample_rate,
        RenderSeed::new(7),
        SampleFrame::new(0),
        SampleFrame::new(48_000),
        &registry,
    )
    .unwrap();
    let policy = AcousticGatePolicy::clean_mix();
    let summary =
        ExportAcousticSummary::from_detailed_report_with_policy(&rendered.report, &policy);
    assert_eq!(summary.sample_rate_hz, sample_rate.get());
    assert_eq!(summary.frame_count, 48_000);
    assert_eq!(summary.integrated_lufs, rendered.report.integrated_lufs);
    assert_eq!(summary.true_peak_dbtp, rendered.report.true_peak_dbtp);
    assert_eq!(summary.gate_status, GateVerdictStatus::Pass);
    let compact = summary.format_compact_loudness();
    assert!(compact.contains("LUFS"));
    assert!(compact.contains("dBTP"));
    assert!(!compact.ends_with(" dB"));

    let silence = vec![0.0_f32; 4_800];
    let silent_report = analyze_stereo_slices_detailed(&silence, &silence, sample_rate);
    let silent_summary = ExportAcousticSummary::from_detailed_report_with_policy(
        &silent_report,
        &AcousticGatePolicy::clean_mix(),
    );
    assert!(silent_summary.integrated_lufs <= SILENCE_DBFS + 0.5);
    assert!(
        silent_summary
            .format_compact_loudness()
            .starts_with("-∞ LUFS")
    );
}
