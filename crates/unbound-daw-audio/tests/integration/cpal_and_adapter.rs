use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    BridgeConfig, EngineCommand, VariableBlockAdapter, create_audio_bridge, f32_to_f64_sample,
    f32_to_i16_sample, f32_to_i32_sample, f32_to_u16_sample,
};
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

#[test]
fn sample_format_converters_handle_bounds_and_non_finite_values() {
    assert_eq!(f32_to_i16_sample(0.0), 0);
    assert_eq!(f32_to_i16_sample(1.0), i16::MAX);
    assert_eq!(f32_to_i16_sample(2.5), i16::MAX);
    assert_eq!(f32_to_i16_sample(-1.0), i16::MIN);
    assert_eq!(f32_to_i16_sample(-2.5), i16::MIN);
    assert_eq!(f32_to_i16_sample(f32::NAN), 0);
    assert_eq!(f32_to_i16_sample(f32::INFINITY), 0);

    assert_eq!(f32_to_u16_sample(0.0), 32768);
    assert_eq!(f32_to_u16_sample(1.0), u16::MAX);
    assert_eq!(f32_to_u16_sample(-1.0), 0);
    assert_eq!(f32_to_u16_sample(f32::NAN), 32768);

    assert_eq!(f32_to_i32_sample(0.0), 0);
    assert_eq!(f32_to_i32_sample(1.0), i32::MAX);
    assert_eq!(f32_to_i32_sample(-1.0), i32::MIN);
    assert_eq!(f32_to_i32_sample(f32::NEG_INFINITY), 0);

    assert_eq!(f32_to_f64_sample(0.5), 0.5_f64);
    assert_eq!(f32_to_f64_sample(f32::NAN), 0.0_f64);
}

#[test]
fn variable_block_adapter_supports_multi_format_and_channel_layouts_without_alloc() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(44_100).unwrap();
    let seed = RenderSeed::new(0x55AA_1234);

    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut adapter = VariableBlockAdapter::new();
    let mut i16_buf = vec![0_i16; 256 * 4];
    let mut u16_buf = vec![0_u16; 128];
    let mut i32_buf = vec![0_i32; 256 * 2];
    let mut f64_buf = vec![0.0_f64; 128 * 2];

    assert_no_alloc(|| {
        adapter.fill_interleaved_i16_timed(&mut processor, &mut i16_buf, 4);
        adapter.fill_interleaved_u16_timed(&mut processor, &mut u16_buf, 1);
        adapter.fill_interleaved_i32_timed(&mut processor, &mut i32_buf, 2);
        adapter.fill_interleaved_f64_timed(&mut processor, &mut f64_buf, 2);
    });

    for frame in 0..256 {
        assert_eq!(i16_buf[frame * 4 + 2], 0);
        assert_eq!(i16_buf[frame * 4 + 3], 0);
    }
    let has_non_zero_audio = i16_buf.iter().any(|&s| s != 0)
        || i32_buf.iter().any(|&s| s != 0)
        || f64_buf.iter().any(|&s| s.abs() > 1e-6);
    assert!(has_non_zero_audio);
}

#[cfg(feature = "cpal-backend")]
#[test]
fn select_best_output_range_prefers_stereo_f32_and_handles_44100_devices() {
    use unbound_daw_audio::{
        CpalOutputSampleFormat, OutputConfigRangeSpec, select_best_output_range,
    };

    let preferred = SampleRate::new(48_000).unwrap();
    let ranges = [
        OutputConfigRangeSpec {
            channels: 1,
            min_sample_rate: 44_100,
            max_sample_rate: 48_000,
            sample_format: CpalOutputSampleFormat::F32,
        },
        OutputConfigRangeSpec {
            channels: 2,
            min_sample_rate: 44_100,
            max_sample_rate: 44_100,
            sample_format: CpalOutputSampleFormat::I16,
        },
        OutputConfigRangeSpec {
            channels: 2,
            min_sample_rate: 44_100,
            max_sample_rate: 44_100,
            sample_format: CpalOutputSampleFormat::F32,
        },
    ];

    let exact_only = select_best_output_range(&ranges, preferred, true);
    assert_eq!(
        exact_only,
        Some((
            CpalOutputSampleFormat::F32,
            1,
            SampleRate::new(48_000).unwrap()
        ))
    );

    let fallback_44100 = select_best_output_range(&ranges[1..], preferred, false);
    assert_eq!(
        fallback_44100,
        Some((
            CpalOutputSampleFormat::F32,
            2,
            SampleRate::new(44_100).unwrap()
        ))
    );

    let exact_missing = select_best_output_range(&ranges[1..], preferred, true);
    assert_eq!(exact_missing, None);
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
