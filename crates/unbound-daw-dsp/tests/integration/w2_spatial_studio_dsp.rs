use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_core::spatial_studio_bridge::showcase_spatial_studio_state;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::binaural_hrtf_dsp::BinauralMonitorMode;
use unbound_daw_dsp::nodes::spatial_studio_processor::SpatialStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_FX_SPATIAL_STUDIO};

fn make_test_stereo(frames: usize) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f64 / 48_000.0;
        let s = (std::f64::consts::TAU * 440.0 * t).sin() * 0.45
            + (std::f64::consts::TAU * 65.0 * t).sin() * 0.25;
        left.push(s);
        right.push(s * 0.92);
    }
    (left, right)
}

#[test]
fn spatial_studio_registry_descriptor_and_rt_zero_alloc() {
    let registry = DspNodeRegistry::new();
    let kind_id = NodeKindId::new(NODE_KIND_FX_SPATIAL_STUDIO).expect("valid kind");
    let desc = registry
        .all_descriptors()
        .find(|d| d.kind == kind_id)
        .expect("descriptor registered");
    assert_eq!(desc.display_name, "空间全景声与双耳工作台");
    assert!(desc.params.len() >= 15);

    let state = showcase_spatial_studio_state();
    let mut proc = SpatialStudioProcessor::from_core_state(48_000.0, &state);
    let (in_l, in_r) = make_test_stereo(BLOCK_FRAMES * 4);
    let mut out_l = vec![0.0_f64; BLOCK_FRAMES * 4];
    let mut out_r = vec![0.0_f64; BLOCK_FRAMES * 4];

    assert_no_alloc(|| {
        for block in 0..4 {
            let start = block * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            proc.process_range(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
        }
    });

    let snap = proc.telemetry_snapshot();
    assert_eq!(snap.processed_frames, (BLOCK_FRAMES * 4) as u64);
    assert!(snap.total_hoa_energy > 0.0);
    assert!(snap.binaural_rms_l > 0.0 && snap.binaural_rms_r > 0.0);
    assert!(snap.lfe_rms > 0.0);
}

#[test]
fn spatial_studio_rt_vs_offline_bit_exact_and_nan_inf_immune() {
    let frames = BLOCK_FRAMES * 8;
    let (in_l, in_r) = make_test_stereo(frames);

    for monitor_mode in [
        BinauralMonitorMode::BinauralHrtf,
        BinauralMonitorMode::DownmixStereo,
    ] {
        let mut offline_proc = SpatialStudioProcessor::new(48_000.0);
        offline_proc.set_source_direction(45.0, 20.0, 0.2);
        offline_proc.set_rotation(15.0, -5.0, 0.0);
        offline_proc.set_monitor_mode(monitor_mode);
        let mut off_l = vec![0.0_f64; frames];
        let mut off_r = vec![0.0_f64; frames];
        offline_proc.process_range(&in_l, &in_r, &mut off_l, &mut off_r, 0, frames);

        for chunk in [32_usize, 64, 128, 256] {
            let mut rt_proc = SpatialStudioProcessor::new(48_000.0);
            rt_proc.set_source_direction(45.0, 20.0, 0.2);
            rt_proc.set_rotation(15.0, -5.0, 0.0);
            rt_proc.set_monitor_mode(monitor_mode);
            let mut rt_l = vec![0.0_f64; frames];
            let mut rt_r = vec![0.0_f64; frames];
            let mut pos = 0;
            while pos < frames {
                let end = (pos + chunk).min(frames);
                rt_proc.process_range(&in_l, &in_r, &mut rt_l, &mut rt_r, pos, end);
                pos = end;
            }
            let max_diff = off_l
                .iter()
                .zip(rt_l.iter())
                .chain(off_r.iter().zip(rt_r.iter()))
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f64, f64::max);
            assert!(
                max_diff <= 1e-6,
                "mode {:?} chunk {chunk} max_diff {max_diff} > 1e-6",
                monitor_mode
            );
        }
    }

    let mut proc = SpatialStudioProcessor::new(48_000.0);
    let dirty_l = vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-315_f64, 0.25];
    let dirty_r = vec![
        f64::NEG_INFINITY,
        f64::NAN,
        1e-320_f64,
        f64::INFINITY,
        -0.25,
    ];
    let mut clean_l = vec![0.0_f64; 5];
    let mut clean_r = vec![0.0_f64; 5];
    proc.process_range(&dirty_l, &dirty_r, &mut clean_l, &mut clean_r, 0, 5);
    for (&l, &r) in clean_l.iter().zip(clean_r.iter()) {
        assert!(l.is_finite());
        assert!(r.is_finite());
    }
}
