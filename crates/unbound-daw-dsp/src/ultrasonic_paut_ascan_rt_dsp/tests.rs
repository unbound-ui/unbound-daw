use super::config::{
    MAX_PAUT_RT_CHANNELS, MAX_TCG_NODES, MeasurementGateRt, PautAscanDspConfig, PautDspError,
    TcgGainNodeRt,
};
use super::processor::UltrasonicPautAscanProcessor;
use assert_no_alloc::assert_no_alloc;
use std::fs;
use std::path::Path;

fn base_config(channel_count: usize) -> PautAscanDspConfig {
    let mut weights = [0.0_f32; MAX_PAUT_RT_CHANNELS];
    for w in weights.iter_mut().take(channel_count) {
        *w = 1.0;
    }
    PautAscanDspConfig {
        sample_rate_mhz: 50.0,
        channel_count,
        element_delay_samples: [0; MAX_PAUT_RT_CHANNELS],
        element_weights: weights,
        envelope_smoothing_alpha: 1.0,
        tcg_node_count: 0,
        tcg_nodes: [TcgGainNodeRt {
            sample_index: 0,
            gain_db: 0.0,
        }; MAX_TCG_NODES],
        gate_a_flaw: MeasurementGateRt {
            enabled: false,
            start_sample: 40,
            end_sample: 120,
            threshold_linear: 0.5,
        },
        gate_b_backwall: MeasurementGateRt {
            enabled: false,
            start_sample: 160,
            end_sample: 240,
            threshold_linear: 0.5,
        },
    }
}

#[test]
fn zero_alloc_rt_ascan_block() -> Result<(), PautDspError> {
    let mut cfg = base_config(8);
    cfg.gate_a_flaw.enabled = true;
    cfg.gate_b_backwall.enabled = true;
    cfg.envelope_smoothing_alpha = 0.25;
    cfg.tcg_node_count = 2;
    cfg.tcg_nodes[0] = TcgGainNodeRt {
        sample_index: 0,
        gain_db: 0.0,
    };
    cfg.tcg_nodes[1] = TcgGainNodeRt {
        sample_index: 256,
        gain_db: 12.0,
    };
    let mut proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let ch = [0.2_f32; 256];
    let inputs: [&[f32]; 8] = [&ch, &ch, &ch, &ch, &ch, &ch, &ch, &ch];
    let mut out = [0.0_f32; 256];

    assert_no_alloc(|| -> Result<(), PautDspError> {
        for _ in 0..1000 {
            let _ = proc.process_ascan_block(&inputs, &mut out)?;
        }
        Ok(())
    })?;
    Ok(())
}

#[test]
fn delay_and_sum_coherent_echo_gain() -> Result<(), PautDspError> {
    let n_ch = 4_usize;
    let mut single_cfg = base_config(1);
    single_cfg.envelope_smoothing_alpha = 1.0;
    let mut single_proc = UltrasonicPautAscanProcessor::new(single_cfg)?;

    let mut array_cfg = base_config(n_ch);
    array_cfg.element_delay_samples[0] = 6;
    array_cfg.element_delay_samples[1] = 4;
    array_cfg.element_delay_samples[2] = 2;
    array_cfg.element_delay_samples[3] = 0;
    let mut array_proc = UltrasonicPautAscanProcessor::new(array_cfg)?;

    let mut ch0 = [0.0_f32; 64];
    let mut ch1 = [0.0_f32; 64];
    let mut ch2 = [0.0_f32; 64];
    let mut ch3 = [0.0_f32; 64];
    ch0[20] = 0.5;
    ch1[22] = 0.5;
    ch2[24] = 0.5;
    ch3[26] = 0.5;

    let mut out_single = [0.0_f32; 64];
    let mut out_array = [0.0_f32; 64];
    let tel_single = single_proc.process_ascan_block(&[&ch0], &mut out_single)?;
    let tel_array = array_proc.process_ascan_block(&[&ch0, &ch1, &ch2, &ch3], &mut out_array)?;

    let measured_gain_db =
        20.0 * (tel_array.max_ascan_amplitude / tel_single.max_ascan_amplitude).log10();
    let expected_gain_db = 20.0 * (n_ch as f32).log10();
    assert!((measured_gain_db - expected_gain_db).abs() <= 0.1);
    Ok(())
}

#[test]
fn tcg_gain_curve_compensation() -> Result<(), PautDspError> {
    let mut cfg = base_config(1);
    cfg.tcg_node_count = 3;
    cfg.tcg_nodes[0] = TcgGainNodeRt {
        sample_index: 0,
        gain_db: 0.0,
    };
    cfg.tcg_nodes[1] = TcgGainNodeRt {
        sample_index: 10,
        gain_db: 6.0,
    };
    cfg.tcg_nodes[2] = TcgGainNodeRt {
        sample_index: 20,
        gain_db: 12.0,
    };
    let mut proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let input = [1.0_f32; 21];
    let mut out = [0.0_f32; 21];
    let _ = proc.process_ascan_block(&[&input], &mut out)?;

    assert!((out[0] - 1.0).abs() <= 1.0e-5);
    let expected_10 = 10.0_f32.powf(6.0 * 0.05);
    let expected_15 = 10.0_f32.powf(9.0 * 0.05);
    let expected_20 = 10.0_f32.powf(12.0 * 0.05);
    assert!((out[10] - expected_10).abs() <= 1.0e-4);
    assert!((out[15] - expected_15).abs() <= 1.0e-4);
    assert!((out[20] - expected_20).abs() <= 1.0e-4);
    Ok(())
}

#[test]
fn gate_a_flaw_and_gate_b_coupling_loss() -> Result<(), PautDspError> {
    let mut cfg = base_config(1);
    cfg.sample_rate_mhz = 50.0;
    cfg.gate_a_flaw = MeasurementGateRt {
        enabled: true,
        start_sample: 20,
        end_sample: 60,
        threshold_linear: 0.4,
    };
    cfg.gate_b_backwall = MeasurementGateRt {
        enabled: true,
        start_sample: 80,
        end_sample: 120,
        threshold_linear: 0.5,
    };
    let mut proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let mut input = [0.0_f32; 128];
    input[40] = 0.75;
    input[100] = 0.2;
    let mut out = [0.0_f32; 128];
    let tel = proc.process_ascan_block(&[&input], &mut out)?;

    assert!(tel.gate_a.triggered);
    assert_eq!(tel.gate_a.peak_sample_index, 40);
    assert!((tel.gate_a.peak_amplitude_linear - 0.75).abs() <= 1.0e-6);
    assert!((tel.gate_a.tof_microseconds - 0.8).abs() <= 1.0e-6);
    assert!(!tel.gate_b.triggered);
    assert!(tel.coupling_lost);

    proc.reset();
    input[100] = 0.9;
    let tel2 = proc.process_ascan_block(&[&input], &mut out)?;
    assert!(tel2.gate_b.triggered);
    assert!(!tel2.coupling_lost);
    assert_eq!(tel2.gate_b.peak_sample_index, 100);
    Ok(())
}

#[test]
fn nan_inf_subnormal_sanitize() -> Result<(), PautDspError> {
    let cfg = base_config(1);
    let mut proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let input = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.5];
    let mut out = [0.0_f32; 5];
    let tel = proc.process_ascan_block(&[&input], &mut out)?;

    assert_eq!(tel.sanitized_sample_count, 4);
    for &v in &out[..4] {
        assert_eq!(v, 0.0);
        assert!(v.is_finite());
    }
    assert!((out[4] - 0.5).abs() <= 1.0e-6);
    Ok(())
}

#[test]
fn rt_vs_offline_consistency() -> Result<(), PautDspError> {
    let mut cfg = base_config(4);
    cfg.element_delay_samples[0] = 0;
    cfg.element_delay_samples[1] = 3;
    cfg.element_delay_samples[2] = 7;
    cfg.element_delay_samples[3] = 11;
    cfg.envelope_smoothing_alpha = 0.35;
    cfg.tcg_node_count = 2;
    cfg.tcg_nodes[0] = TcgGainNodeRt {
        sample_index: 0,
        gain_db: 0.0,
    };
    cfg.tcg_nodes[1] = TcgGainNodeRt {
        sample_index: 512,
        gain_db: 10.0,
    };

    let total_len = 512_usize;
    let mut c0 = [0.0_f32; 512];
    let mut c1 = [0.0_f32; 512];
    let mut c2 = [0.0_f32; 512];
    let mut c3 = [0.0_f32; 512];
    for i in 0..total_len {
        let t = i as f32 * 0.17;
        c0[i] = (t).sin() * 0.25;
        c1[i] = (t + 0.4).sin() * 0.22;
        c2[i] = (t + 0.8).sin() * 0.19;
        c3[i] = (t + 1.2).sin() * 0.16;
    }

    let mut offline_proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let mut offline_out = [0.0_f32; 512];
    let _ = offline_proc.process_ascan_block(&[&c0, &c1, &c2, &c3], &mut offline_out)?;

    let mut rt_proc = UltrasonicPautAscanProcessor::new(cfg)?;
    let mut rt_out = [0.0_f32; 512];
    let chunk = 64_usize;
    let mut offset = 0_usize;
    while offset < total_len {
        let end = offset + chunk;
        let _ = rt_proc.process_ascan_block(
            &[
                &c0[offset..end],
                &c1[offset..end],
                &c2[offset..end],
                &c3[offset..end],
            ],
            &mut rt_out[offset..end],
        )?;
        offset = end;
    }

    for i in 0..total_len {
        assert!((offline_out[i] - rt_out[i]).abs() <= 1.0e-6);
    }
    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("ultrasonic_paut_ascan_rt_dsp");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let Ok(read_dir) = entries else {
        return;
    };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let tok_u = concat!("un", "safe");
    let tok_e = concat!("ex", "tern");
    let tok_hm = concat!("Hash", "Map");
    let tok_hs = concat!("Hash", "Set");
    let tok_uw = concat!("un", "wrap(");
    let tok_ep = concat!("ex", "pect(");
    let tok_pn = concat!("pa", "nic!");
    let tok_td = concat!("to", "do!");
    let tok_ui = concat!("unimple", "mented!");
    let forbidden = [
        slash_slash,
        slash_star,
        star_slash,
        tok_u,
        tok_e,
        tok_hm,
        tok_hs,
        tok_uw,
        tok_ep,
        tok_pn,
        tok_td,
        tok_ui,
    ];
    let tok_g = concat!("g", "en");

    let mut checked_count = 0_usize;
    for entry in read_dir {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for needle in forbidden {
            assert!(!content.contains(needle));
        }
        for token in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            assert_ne!(token, tok_g);
        }
        checked_count += 1;
    }
    assert_eq!(checked_count, 7);
}
