use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::tape_console_dsp::{
    ConsoleTopology, TapeConsoleDspConfig, TapeConsoleStudioProcessor, TapeFormula, TapeSpeedIps,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_TAPE_CONSOLE_STUDIO, RenderSeed, param_key_hash,
};

#[test]
fn tape_console_studio_node_registered_and_instantiated() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_TAPE_CONSOLE_STUDIO)
        .expect("fx.tape_console_studio descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_TAPE_CONSOLE_STUDIO);
    assert!(desc.params.len() >= 10);

    let cfg = TapeConsoleDspConfig {
        sample_rate_hz: 48_000.0,
        seed: RenderSeed::new(0x7A9E_C050_2026_0717),
        ..TapeConsoleDspConfig::default()
    };
    let inner = TapeConsoleStudioProcessor::new(cfg).expect("create tape console processor");
    let mut processor = NodeProcessor::TapeConsoleStudio(Box::new(inner));
    assert!(processor.is_fx());

    let drive_hash = param_key_hash("input_drive_db");
    let formula_hash = param_key_hash("formula");
    assert!(processor.set_float_param_by_hash(drive_hash, 4.5));
    assert!(processor.set_enum_index_by_hash(formula_hash, 2));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f64 / 48_000.0;
        in_l[i] = 0.35 * (2.0 * std::f64::consts::PI * 440.0 * t).sin();
        in_r[i] = 0.30 * (2.0 * std::f64::consts::PI * 660.0 * t).cos();
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let mut peak = 0.0_f64;
    assert_no_alloc(|| {
        for _ in 0..8 {
            processor.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
            for s in out_l.iter().chain(out_r.iter()) {
                peak = peak.max(s.abs());
            }
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(
        peak > 1e-4,
        "expected non-silent tape console output, got {peak}"
    );
    assert!(processor.tape_console_telemetry().is_some());
}

#[test]
fn realtime_128_frame_vs_offline_parity_and_no_alloc_and_nan_immunity() {
    let cfg = TapeConsoleDspConfig {
        sample_rate_hz: 48_000.0,
        seed: RenderSeed::new(0x7A9E_C050_2026_0717),
        formula: TapeFormula::Formula456,
        speed: TapeSpeedIps::Ips15,
        topology: ConsoleTopology::BritishVca,
        input_drive_db: 5.0,
        console_drive_db: 3.0,
        crosstalk_amount: 0.35,
        ..TapeConsoleDspConfig::default()
    };

    let total_frames = BLOCK_FRAMES * 16;
    let mut src_l = vec![0.0_f32; total_frames];
    let mut src_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        src_l[i] = 0.35 * (2.0 * std::f32::consts::PI * 220.0 * t).sin()
            + 0.15 * (2.0 * std::f32::consts::PI * 1_100.0 * t).cos();
        src_r[i] = 0.30 * (2.0 * std::f32::consts::PI * 330.0 * t).sin()
            + 0.12 * (2.0 * std::f32::consts::PI * 1_760.0 * t).cos();
    }

    let mut rt_proc = TapeConsoleStudioProcessor::new(cfg).expect("create rt processor");
    let mut rt_l = src_l.clone();
    let mut rt_r = src_r.clone();

    assert_no_alloc(|| {
        for chunk in 0..(total_frames / BLOCK_FRAMES) {
            let s = chunk * BLOCK_FRAMES;
            let e = s + BLOCK_FRAMES;
            let _ = rt_proc.process_block_in_place(&mut rt_l[s..e], &mut rt_r[s..e]);
        }
    });

    let mut off_proc = TapeConsoleStudioProcessor::new(cfg).expect("create offline processor");
    let mut off_l = src_l.clone();
    let mut off_r = src_r.clone();
    let _ = off_proc.process_block_in_place(&mut off_l, &mut off_r);

    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_diff = max_diff.max(dl).max(dr);
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline parity exceeded 1e-6: {max_diff}"
    );

    let mut nan_l = [0.1_f32; BLOCK_FRAMES];
    let mut nan_r = [-0.1_f32; BLOCK_FRAMES];
    nan_l[4] = f32::NAN;
    nan_l[17] = f32::INFINITY;
    nan_r[31] = f32::NEG_INFINITY;
    let _ = rt_proc.process_block_in_place(&mut nan_l, &mut nan_r);
    assert!(nan_l.iter().all(|s| s.is_finite()));
    assert!(nan_r.iter().all(|s| s.is_finite()));
}
