use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    AnalogFilterMeterSnapshot, AnalogFilterbankDsp, DSP_FILTER_NODE_COUNT, DSP_RESPONSE_BINS,
    DSP_STEP_COUNT, DspFilterCircuit, DspFilterNodeParams, DspFilterResponse, DspFilterRouting,
    DspFilterbankParams, DspLfoWaveform,
};

const SAMPLE_RATE: f32 = 48_000.0;

fn generate_rich_stereo(frames: usize, sample_rate: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let inv_sr = 1.0 / sample_rate;
    let freqs_l = [120.0_f32, 480.0, 1_400.0, 4_200.0, 9_000.0];
    let freqs_r = [140.0_f32, 520.0, 1_650.0, 4_700.0, 9_600.0];
    for i in 0..frames {
        let t = i as f32 * inv_sr;
        let mut sl = 0.0_f32;
        let mut sr = 0.0_f32;
        for (idx, (&fl, &fr)) in freqs_l.iter().zip(freqs_r.iter()).enumerate() {
            let amp = 0.16 / (1.0 + idx as f32 * 0.2);
            sl += (TAU * fl * t).sin() * amp;
            sr += (TAU * fr * t + 0.37).sin() * amp;
        }
        left.push(sl);
        right.push(sr);
    }
    (left, right)
}

fn generate_bursty_stereo(frames: usize, sample_rate: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let inv_sr = 1.0 / sample_rate;
    for i in 0..frames {
        let t = i as f32 * inv_sr;
        let gate = if (i / 1_024) % 2 == 0 { 0.85 } else { 0.05 };
        let carrier_l = (TAU * 330.0 * t).sin() + 0.45 * (TAU * 1_980.0 * t).sin();
        let carrier_r = (TAU * 440.0 * t).sin() + 0.45 * (TAU * 2_420.0 * t).sin();
        left.push(carrier_l * gate * 0.5);
        right.push(carrier_r * gate * 0.5);
    }
    (left, right)
}

fn rms_diff(a: &[f32], b: &[f32]) -> f32 {
    let len = a.len().min(b.len());
    if len == 0 {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for (&x, &y) in a.iter().zip(b.iter()).take(len) {
        let d = f64::from(x) - f64::from(y);
        acc += d * d;
    }
    (acc / len as f64).sqrt() as f32
}

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    let mut peak = 0.0_f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let d = (x - y).abs();
        if d > peak {
            peak = d;
        }
    }
    peak
}

fn signal_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for &s in buf {
        let v = f64::from(s);
        acc += v * v;
    }
    (acc / buf.len() as f64).sqrt() as f32
}

fn assert_clean_audio(left: &[f32], right: &[f32], max_abs: f32) {
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite(), "left sample is not finite: {l}");
        assert!(r.is_finite(), "right sample is not finite: {r}");
        assert!(!l.is_subnormal(), "left sample is subnormal: {l}");
        assert!(!r.is_subnormal(), "right sample is subnormal: {r}");
        assert!(l.abs() < max_abs, "left sample exceeded bound: {l}");
        assert!(r.abs() < max_abs, "right sample exceeded bound: {r}");
    }
}

fn single_node_params(
    circuit: DspFilterCircuit,
    response: DspFilterResponse,
    cutoff_hz: f32,
    resonance: f32,
    drive_db: f32,
) -> DspFilterbankParams {
    let mut params = DspFilterbankParams {
        routing: DspFilterRouting::Serial,
        dry_wet_mix: 1.0,
        feedback_amount: 0.0,
        env_enabled: false,
        lfo_enabled: false,
        step_enabled: false,
        ..DspFilterbankParams::default()
    };
    for node in &mut params.nodes {
        *node = DspFilterNodeParams {
            enabled: false,
            ..DspFilterNodeParams::default()
        };
    }
    params.nodes[0].enabled = true;
    params.nodes[0].circuit = circuit;
    params.nodes[0].response = response;
    params.nodes[0].cutoff_hz = cutoff_hz;
    params.nodes[0].resonance = resonance;
    params.nodes[0].drive_db = drive_db;
    params.nodes[0].vowel_morph = 1.5;
    params.nodes[0].sem_morph = 0.25;
    params
}

fn four_active_nodes_params() -> DspFilterbankParams {
    let mut params = DspFilterbankParams {
        dry_wet_mix: 1.0,
        feedback_amount: 0.15,
        env_enabled: false,
        lfo_enabled: false,
        step_enabled: false,
        ..DspFilterbankParams::default()
    };
    let specs = [
        (
            DspFilterCircuit::MoogLadder24,
            DspFilterResponse::LowPass,
            650.0_f32,
            0.55_f32,
            4.0_f32,
        ),
        (
            DspFilterCircuit::Ms20SallenKey,
            DspFilterResponse::BandPass,
            1_400.0_f32,
            0.60_f32,
            6.0_f32,
        ),
        (
            DspFilterCircuit::SemStateVariable,
            DspFilterResponse::Notch,
            2_400.0_f32,
            0.50_f32,
            3.0_f32,
        ),
        (
            DspFilterCircuit::DiodeLadder303,
            DspFilterResponse::HighPass,
            260.0_f32,
            0.45_f32,
            5.0_f32,
        ),
    ];
    for (node, (circuit, response, cutoff_hz, resonance, drive_db)) in
        params.nodes.iter_mut().zip(specs)
    {
        node.enabled = true;
        node.circuit = circuit;
        node.response = response;
        node.cutoff_hz = cutoff_hz;
        node.resonance = resonance;
        node.drive_db = drive_db;
        node.vowel_morph = 1.2;
        node.sem_morph = 0.35;
        node.env_mod_depth = 0.5;
        node.lfo_mod_depth = 0.4;
        node.step_mod_depth = 0.4;
    }
    params
}

fn run_single_block(
    params: &DspFilterbankParams,
    in_l: &[f32],
    in_r: &[f32],
) -> (Vec<f32>, Vec<f32>, AnalogFilterMeterSnapshot) {
    let mut dsp = AnalogFilterbankDsp::new(SAMPLE_RATE);
    dsp.set_params(params);
    let mut out_l = vec![0.0_f32; in_l.len()];
    let mut out_r = vec![0.0_f32; in_r.len()];
    dsp.process_stereo_block(in_l, in_r, &mut out_l, &mut out_r);
    let snap = dsp.meter_snapshot();
    (out_l, out_r, snap)
}

#[test]
fn all_five_circuits_produce_distinct_filtered_spectra_and_finite_output() {
    let frames = 2_048;
    let (in_l, in_r) = generate_rich_stereo(frames, SAMPLE_RATE);
    let circuits = [
        DspFilterCircuit::MoogLadder24,
        DspFilterCircuit::Ms20SallenKey,
        DspFilterCircuit::SemStateVariable,
        DspFilterCircuit::DiodeLadder303,
        DspFilterCircuit::TripleFormantVowel,
    ];
    let mut outputs: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(circuits.len());
    for &circuit in &circuits {
        let params = single_node_params(circuit, DspFilterResponse::LowPass, 1_100.0, 0.65, 9.0);
        let (out_l, out_r, _) = run_single_block(&params, &in_l, &in_r);
        assert_clean_audio(&out_l, &out_r, 32.0);
        assert!(
            signal_rms(&out_l) > 1e-3,
            "left output silent for {circuit:?}"
        );
        assert!(
            signal_rms(&out_r) > 1e-3,
            "right output silent for {circuit:?}"
        );
        outputs.push((out_l, out_r));
    }
    for i in 0..outputs.len() {
        for j in (i + 1)..outputs.len() {
            let diff_l = rms_diff(&outputs[i].0, &outputs[j].0);
            let diff_r = rms_diff(&outputs[i].1, &outputs[j].1);
            assert!(
                diff_l > 1e-3 && diff_r > 1e-3,
                "circuits {:?} and {:?} too similar: diff_l={diff_l}, diff_r={diff_r}",
                circuits[i],
                circuits[j]
            );
        }
    }
}

#[test]
fn all_four_routing_topologies_serial_parallel_split_midside_behave_distinctly() {
    let frames = 2_048;
    let (in_l, in_r) = generate_rich_stereo(frames, SAMPLE_RATE);
    let routings = [
        DspFilterRouting::Serial,
        DspFilterRouting::Parallel,
        DspFilterRouting::DualStereoSplit,
        DspFilterRouting::MidSideMatrix,
    ];
    let mut outputs: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(routings.len());
    for &routing in &routings {
        let mut params = four_active_nodes_params();
        params.routing = routing;
        let (out_l, out_r, _) = run_single_block(&params, &in_l, &in_r);
        assert_clean_audio(&out_l, &out_r, 32.0);
        outputs.push((out_l, out_r));
    }
    for i in 0..outputs.len() {
        for j in (i + 1)..outputs.len() {
            let diff = max_abs_diff(&outputs[i].0, &outputs[j].0)
                .max(max_abs_diff(&outputs[i].1, &outputs[j].1));
            assert!(
                diff > 1e-3,
                "routings {:?} and {:?} too similar: max_abs_diff={diff}",
                routings[i],
                routings[j]
            );
        }
    }
}

#[test]
fn extreme_resonance_and_max_feedback_remain_bounded_and_stable() {
    let frames = 8_192;
    let mut in_l = vec![0.0_f32; frames];
    let mut in_r = vec![0.0_f32; frames];
    in_l[0] = 1.0;
    in_r[0] = -1.0;
    for i in 256..2_048 {
        let t = i as f32 / SAMPLE_RATE;
        in_l[i] = 1.5 * (TAU * 880.0 * t).sin();
        in_r[i] = 1.5 * (TAU * 1_120.0 * t).cos();
    }
    let circuits = [
        DspFilterCircuit::MoogLadder24,
        DspFilterCircuit::Ms20SallenKey,
        DspFilterCircuit::SemStateVariable,
        DspFilterCircuit::DiodeLadder303,
        DspFilterCircuit::TripleFormantVowel,
    ];
    for &circuit in &circuits {
        for feedback in [0.85_f32, -0.85_f32] {
            let mut params =
                single_node_params(circuit, DspFilterResponse::LowPass, 900.0, 0.99, 24.0);
            params.feedback_amount = feedback;
            let (out_l, out_r, _) = run_single_block(&params, &in_l, &in_r);
            assert_clean_audio(&out_l, &out_r, 32.0);
        }
    }
}

#[test]
fn envelope_follower_lfo_and_16_step_sequencer_modulate_cutoff_deterministically() {
    let frames = 8_192;
    let (in_l, in_r) = generate_bursty_stereo(frames, SAMPLE_RATE);

    let base_params = single_node_params(
        DspFilterCircuit::MoogLadder24,
        DspFilterResponse::LowPass,
        700.0,
        0.55,
        3.0,
    );
    let (base_l, base_r, base_snap) = run_single_block(&base_params, &in_l, &in_r);
    assert_clean_audio(&base_l, &base_r, 32.0);

    let mut env_params = base_params.clone();
    env_params.env_enabled = true;
    env_params.nodes[0].env_mod_depth = 0.85;
    env_params.env_attack_ms = 5.0;
    env_params.env_release_ms = 80.0;
    env_params.env_sensitivity = 2.0;
    let (env_l_1, env_r_1, env_snap_1) = run_single_block(&env_params, &in_l, &in_r);
    let (env_l_2, env_r_2, _) = run_single_block(&env_params, &in_l, &in_r);
    assert_clean_audio(&env_l_1, &env_r_1, 32.0);
    assert!(rms_diff(&base_l, &env_l_1) > 1e-3);
    assert!(
        (env_snap_1.node_effective_cutoff_hz[0] - base_snap.node_effective_cutoff_hz[0]).abs()
            > 1.0
    );
    for (&a, &b) in env_l_1.iter().zip(env_l_2.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for (&a, &b) in env_r_1.iter().zip(env_r_2.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }

    let waveforms = [
        DspLfoWaveform::Sine,
        DspLfoWaveform::Triangle,
        DspLfoWaveform::Sawtooth,
        DspLfoWaveform::Square,
        DspLfoWaveform::SampleHold,
    ];
    for &wf in &waveforms {
        let mut lfo_params = base_params.clone();
        lfo_params.lfo_enabled = true;
        lfo_params.lfo_waveform = wf;
        lfo_params.lfo_rate_hz = 6.5;
        lfo_params.nodes[0].lfo_mod_depth = 0.85;
        lfo_params.lfo_stereo_phase_deg = 180.0;
        let (lfo_l_1, lfo_r_1, _) = run_single_block(&lfo_params, &in_l, &in_r);
        let (lfo_l_2, lfo_r_2, _) = run_single_block(&lfo_params, &in_l, &in_r);
        assert_clean_audio(&lfo_l_1, &lfo_r_1, 32.0);
        assert!(
            rms_diff(&base_l, &lfo_l_1) > 1e-3,
            "LFO waveform {wf:?} did not modulate output"
        );
        if matches!(wf, DspLfoWaveform::SampleHold) {
            assert!(rms_diff(&lfo_l_1, &lfo_r_1) > 1e-4);
        }
        for (&a, &b) in lfo_l_1.iter().zip(lfo_l_2.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        for (&a, &b) in lfo_r_1.iter().zip(lfo_r_2.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }

    let mut step_params = base_params;
    step_params.step_enabled = true;
    step_params.step_active_count = DSP_STEP_COUNT as u8;
    step_params.step_rate_hz = 12.0;
    step_params.step_swing = 0.35;
    step_params.step_glide_ms = 20.0;
    step_params.nodes[0].step_mod_depth = 0.9;
    for (idx, val) in step_params.steps.iter_mut().enumerate() {
        *val = if idx % 2 == 0 { 1.0 } else { -1.0 };
    }
    let (step_l_1, step_r_1, step_snap_1) = run_single_block(&step_params, &in_l, &in_r);
    let (step_l_2, step_r_2, _) = run_single_block(&step_params, &in_l, &in_r);
    assert_clean_audio(&step_l_1, &step_r_1, 32.0);
    assert!(rms_diff(&base_l, &step_l_1) > 1e-3);
    assert!(usize::from(step_snap_1.active_step) < DSP_STEP_COUNT);
    for (&a, &b) in step_l_1.iter().zip(step_l_2.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for (&a, &b) in step_r_1.iter().zip(step_r_2.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
}

#[test]
fn rt_chunked_vs_offline_single_block_max_abs_diff_le_1e6() {
    let frames = 4_096;
    let (in_l, in_r) = generate_rich_stereo(frames, SAMPLE_RATE);
    let mut params = four_active_nodes_params();
    params.routing = DspFilterRouting::Serial;
    params.feedback_amount = 0.35;
    params.env_enabled = true;
    params.lfo_enabled = true;
    params.lfo_waveform = DspLfoWaveform::Triangle;
    params.lfo_rate_hz = 4.2;
    params.lfo_stereo_phase_deg = 90.0;
    params.step_enabled = true;
    params.step_active_count = DSP_STEP_COUNT as u8;
    params.step_rate_hz = 10.0;
    params.step_swing = 0.2;
    params.step_glide_ms = 12.0;
    for (idx, val) in params.steps.iter_mut().enumerate() {
        *val = ((idx as f32) / (DSP_STEP_COUNT as f32)) * 2.0 - 1.0;
    }

    let (ref_l, ref_r, _) = run_single_block(&params, &in_l, &in_r);

    let mut dsp_chunked = AnalogFilterbankDsp::new(SAMPLE_RATE);
    dsp_chunked.set_params(&params);
    let mut chk_l = vec![0.0_f32; frames];
    let mut chk_r = vec![0.0_f32; frames];
    let chunk_sizes = [17_usize, 64, 128, 257, 31, 95];
    let mut pos = 0_usize;
    let mut size_idx = 0_usize;
    while pos < frames {
        let len = chunk_sizes[size_idx % chunk_sizes.len()].min(frames - pos);
        dsp_chunked.process_stereo_block(
            &in_l[pos..pos + len],
            &in_r[pos..pos + len],
            &mut chk_l[pos..pos + len],
            &mut chk_r[pos..pos + len],
        );
        pos += len;
        size_idx += 1;
    }

    let diff_l = max_abs_diff(&ref_l, &chk_l);
    let diff_r = max_abs_diff(&ref_r, &chk_r);
    assert!(diff_l <= 1e-6, "left chunked mismatch: {diff_l}");
    assert!(diff_r <= 1e-6, "right chunked mismatch: {diff_r}");
}

#[test]
fn nan_inf_and_denormal_inputs_are_100_percent_sanitized() {
    let frames = 2_048;
    let mut in_l = vec![0.0_f32; frames];
    let mut in_r = vec![0.0_f32; frames];
    let hazards = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e-42_f32,
        -1e-40_f32,
        f32::MIN_POSITIVE * 0.5,
    ];
    for (idx, &h) in hazards.iter().enumerate() {
        in_l[idx * 4] = h;
        in_r[idx * 4] = -h;
    }
    for i in 256..1_024 {
        let t = i as f32 / SAMPLE_RATE;
        in_l[i] = 0.4 * (TAU * 440.0 * t).sin();
        in_r[i] = 0.4 * (TAU * 554.37 * t).sin();
    }

    let mut params = single_node_params(
        DspFilterCircuit::Ms20SallenKey,
        DspFilterResponse::LowPass,
        1_000.0,
        0.92,
        12.0,
    );
    params.feedback_amount = 0.75;
    let (out_l, out_r, _) = run_single_block(&params, &in_l, &in_r);
    assert_clean_audio(&out_l, &out_r, 32.0);
    assert!(signal_rms(&out_l[512..1_024]) > 1e-3);
    assert!(signal_rms(&out_r[512..1_024]) > 1e-3);
}

#[test]
fn zero_heap_allocation_in_process_stereo_block() {
    let mut in_l = [0.0_f32; 128];
    let mut in_r = [0.0_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    for i in 0..128 {
        let t = i as f32 / SAMPLE_RATE;
        in_l[i] = 0.5 * (TAU * 360.0 * t).sin();
        in_r[i] = 0.5 * (TAU * 480.0 * t).cos();
    }
    let mut params = four_active_nodes_params();
    params.env_enabled = true;
    params.lfo_enabled = true;
    params.step_enabled = true;
    let mut dsp = AnalogFilterbankDsp::new(SAMPLE_RATE);
    dsp.set_params(&params);

    let mut all_finite = true;
    let mut peak = 0.0_f32;
    assert_no_alloc(|| {
        for _ in 0..64 {
            dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
            let snap = dsp.meter_snapshot();
            if !snap.output_peak_l.is_finite() || !snap.output_peak_r.is_finite() {
                all_finite = false;
            }
            for (&l, &r) in out_l.iter().zip(out_r.iter()) {
                if !l.is_finite() || !r.is_finite() {
                    all_finite = false;
                }
                peak = peak.max(l.abs()).max(r.abs());
            }
        }
    });
    assert!(all_finite, "non-finite sample encountered during RT loop");
    assert!(peak > 1e-4, "expected non-zero output from RT loop");
}

#[test]
fn meter_snapshot_tracks_peaks_active_step_and_response_curve() {
    let mut params = single_node_params(
        DspFilterCircuit::MoogLadder24,
        DspFilterResponse::LowPass,
        600.0,
        0.4,
        0.0,
    );
    params.step_enabled = true;
    params.step_active_count = 8;
    params.step_rate_hz = 16.0;
    let (in_l, in_r) = generate_rich_stereo(512, SAMPLE_RATE);
    let mut out_l = vec![0.0_f32; 512];
    let mut out_r = vec![0.0_f32; 512];
    let mut dsp = AnalogFilterbankDsp::new(SAMPLE_RATE);
    dsp.set_params(&params);

    let mut seen_steps = [false; DSP_STEP_COUNT];
    let mut last_snap = dsp.meter_snapshot();
    for _ in 0..48 {
        dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        last_snap = dsp.meter_snapshot();
        assert!(last_snap.active_step < params.step_active_count);
        seen_steps[usize::from(last_snap.active_step)] = true;
    }

    let unique_steps = seen_steps.iter().filter(|&&s| s).count();
    assert!(
        unique_steps >= 2,
        "expected step sequencer to advance across steps"
    );
    assert!(last_snap.input_peak_l.is_finite() && last_snap.input_peak_l > 0.0);
    assert!(last_snap.input_peak_r.is_finite() && last_snap.input_peak_r > 0.0);
    assert!(last_snap.output_peak_l.is_finite() && last_snap.output_peak_l > 0.0);
    assert!(last_snap.output_peak_r.is_finite() && last_snap.output_peak_r > 0.0);

    assert_eq!(last_snap.response_curve_db.len(), DSP_RESPONSE_BINS);
    for &db in &last_snap.response_curve_db {
        assert!(
            db.is_finite() && (-96.0..=48.0).contains(&db),
            "invalid curve dB: {db}"
        );
    }
    assert!(
        last_snap.response_curve_db[4] > last_snap.response_curve_db[DSP_RESPONSE_BINS - 4],
        "expected low-pass rolloff across response curve"
    );

    assert_eq!(
        last_snap.node_effective_cutoff_hz.len(),
        DSP_FILTER_NODE_COUNT
    );
    assert_eq!(
        last_snap.node_effective_resonance.len(),
        DSP_FILTER_NODE_COUNT
    );
    for (&cut, &res) in last_snap
        .node_effective_cutoff_hz
        .iter()
        .zip(last_snap.node_effective_resonance.iter())
    {
        assert!(cut.is_finite() && cut > 0.0 && cut <= SAMPLE_RATE * 0.5);
        assert!(res.is_finite() && (0.0..=1.0).contains(&res));
    }
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/analog_filterbank_dsp");
    let required = [
        "mod.rs",
        "zdf_circuits.rs",
        "formant_vowel_dsp.rs",
        "modulators.rs",
        "engine.rs",
        "tests.rs",
    ];
    for name in required {
        let p = dir.join(name);
        assert!(p.is_file(), "missing expected source file: {}", p.display());
    }

    let line_comment = concat!("/", "/");
    let block_open = concat!("/", "*");
    let block_close = concat!("*", "/");
    let global_forbidden = [
        line_comment,
        block_open,
        block_close,
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    let entries_res = fs::read_dir(&dir);
    assert!(entries_res.is_ok(), "failed to read dir: {}", dir.display());
    if let Ok(entries) = entries_res {
        for entry_res in entries {
            assert!(entry_res.is_ok(), "failed to read dir entry");
            if let Ok(entry) = entry_res {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let content_res = fs::read_to_string(&path);
                assert!(
                    content_res.is_ok(),
                    "failed to read file: {}",
                    path.display()
                );
                if let Ok(content) = content_res {
                    for token in global_forbidden {
                        assert!(
                            !content.contains(token),
                            "forbidden token `{token}` found in {}",
                            path.display()
                        );
                    }
                    let is_tests = path.file_name().and_then(|n| n.to_str()) == Some("tests.rs");
                    if !is_tests {
                        for token in prod_forbidden {
                            assert!(
                                !content.contains(token),
                                "forbidden production token `{token}` found in {}",
                                path.display()
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn reset_restores_exact_initial_state() {
    let frames = 1_024;
    let (in_l, in_r) = generate_rich_stereo(frames, SAMPLE_RATE);
    let mut params = four_active_nodes_params();
    params.env_enabled = true;
    params.lfo_enabled = true;
    params.step_enabled = true;

    let mut dsp = AnalogFilterbankDsp::new(SAMPLE_RATE);
    dsp.set_params(&params);
    let mut first_l = vec![0.0_f32; frames];
    let mut first_r = vec![0.0_f32; frames];
    dsp.process_stereo_block(&in_l, &in_r, &mut first_l, &mut first_r);

    dsp.reset();
    let mut second_l = vec![0.0_f32; frames];
    let mut second_r = vec![0.0_f32; frames];
    dsp.process_stereo_block(&in_l, &in_r, &mut second_l, &mut second_r);

    assert_clean_audio(&second_l, &second_r, 32.0);
    for (&a, &b) in first_l.iter().zip(second_l.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for (&a, &b) in first_r.iter().zip(second_r.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
}

#[test]
fn sample_rate_change_keeps_filters_stable_and_finite() {
    let frames = 512;
    let (in_l, in_r) = generate_rich_stereo(frames, SAMPLE_RATE);
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    let params = four_active_nodes_params();
    let mut dsp = AnalogFilterbankDsp::new(44_100.0);
    dsp.set_params(&params);

    for sr in [44_100.0_f32, 96_000.0, 48_000.0, 0.0, f32::NAN] {
        dsp.set_sample_rate(sr);
        dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r);
        assert_clean_audio(&out_l, &out_r, 32.0);
    }
}
