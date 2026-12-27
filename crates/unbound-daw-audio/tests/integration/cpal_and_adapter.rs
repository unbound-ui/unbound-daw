use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{BridgeConfig, EngineCommand, VariableBlockAdapter, create_audio_bridge};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    CompiledRenderPlan, DspNodeRegistry, OfflineRenderer, RenderSeed, build_demo_project,
};

#[test]
fn variable_block_adapter_is_zero_alloc_and_bit_exact_with_offline_renderer() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xABCD_1234);

    let callback_sizes: [usize; 7] = [64, 192, 256, 441, 480, 512, 1024];
    let rounds = 6usize;
    let total_frames: usize = callback_sizes.iter().sum::<usize>() * rounds;

    let offline = OfflineRenderer::render_buffer(
        &project,
        sr,
        seed,
        SampleFrame::ZERO,
        SampleFrame::new(total_frames as u64),
        &registry,
    )
    .unwrap();

    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut adapter = VariableBlockAdapter::new();
    let mut scratch = vec![0.0_f32; 1024 * 2];
    let mut collected_l = vec![0.0_f32; total_frames];
    let mut collected_r = vec![0.0_f32; total_frames];

    assert_no_alloc(|| {
        let mut write_pos = 0usize;
        for _ in 0..rounds {
            for &frames in &callback_sizes {
                let slice = &mut scratch[..(frames * 2)];
                adapter.fill_interleaved_stereo(&mut processor, slice);
                for i in 0..frames {
                    collected_l[write_pos + i] = slice[i * 2];
                    collected_r[write_pos + i] = slice[i * 2 + 1];
                }
                write_pos += frames;
            }
        }
    });

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff
            .max((collected_l[i] - offline.left[i]).abs())
            .max((collected_r[i] - offline.right[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    let snap = controller.latest_snapshot();
    assert_eq!(snap.callback_frame_min, 64);
    assert_eq!(snap.callback_frame_max, 1024);
    assert_eq!(snap.last_callback_frames, 1024);
    assert_eq!(snap.cpu_load_ratio, 0.0);
    assert_eq!(snap.xrun_count, 0);
}

#[test]
fn callback_metrics_detects_soft_xrun_on_budget_overrun() {
    let sr = SampleRate::new(48_000).unwrap();
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    processor.record_callback_metrics(128, 0.001);
    let snap_ok = controller.latest_snapshot();
    assert_eq!(snap_ok.xrun_count, 0);
    assert!(snap_ok.cpu_load_ratio > 0.0 && snap_ok.cpu_load_ratio < 1.0);

    processor.record_callback_metrics(128, 0.010);
    let snap_over = controller.latest_snapshot();
    assert_eq!(snap_over.xrun_count, 1);
    assert!(snap_over.cpu_load_peak_ratio > 1.0);
}

#[cfg(feature = "cpal-backend")]
#[test]
fn cpal_backend_reports_explicit_error_without_silent_fallback_when_no_device() {
    use unbound_daw_audio::{AudioBackend, AudioError, CpalBackend};

    let sr = SampleRate::new(48_000).unwrap();
    let (_controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let mut backend = CpalBackend::new(processor);
    match backend.start() {
        Ok(()) => {
            assert!(backend.is_running());
            backend.stop().unwrap();
            assert!(!backend.is_running());
        }
        Err(
            AudioError::NoOutputDevice
            | AudioError::UnsupportedStreamConfig(_)
            | AudioError::StreamBuildFailed(_)
            | AudioError::StreamPlayFailed(_),
        ) => {
            assert!(!backend.is_running());
        }
        Err(other) => panic!("unexpected cpal start error: {other}"),
    }
}
