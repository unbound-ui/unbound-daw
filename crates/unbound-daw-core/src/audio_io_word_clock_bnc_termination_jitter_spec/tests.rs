use super::*;

#[test]
fn impedance_match_and_parallel_loads() {
    let matched = match evaluate_impedance_match(75.0, 75.0, 5.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(matched.matched_within_tolerance);
    assert!(matched.reflection_magnitude < 1e-12);
    assert!((matched.vswr - 1.0).abs() < 1e-9);
    assert!(matched.return_loss_db >= 200.0);

    let double_term = match parallel_impedance_ohm(&[75.0, 75.0]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((double_term - 37.5).abs() < 1e-9);

    let mismatch = match evaluate_impedance_match(75.0, double_term, 5.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!mismatch.matched_within_tolerance);
    assert!((mismatch.reflection_coeff - (-1.0 / 3.0)).abs() < 1e-9);
    assert!((mismatch.vswr - 2.0).abs() < 1e-9);
    assert!((mismatch.return_loss_db - 9.542_425_094_393_248).abs() < 1e-6);

    let fifty_ohm = match evaluate_impedance_match(75.0, 50.0, 5.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!fifty_ohm.matched_within_tolerance);
    assert!((fifty_ohm.reflection_coeff - (-0.2)).abs() < 1e-9);
}

#[test]
fn coax_delay_attenuation_and_critical_stub() {
    let cable = match CoaxCableSpec::belden_1694a(10.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let delay_ns = match cable.propagation_delay_ns() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(delay_ns > 40.0 && delay_ns < 42.0);

    let cap_pf = match cable.total_capacitance_pf() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!((cap_pf - 530.0).abs() < 1e-6);

    let crit = match cable.critical_stub_length_m(5.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(crit > 0.20 && crit < 0.21);
}

#[test]
fn carrier_frequency_and_pull_modes() {
    let ppm = match PullMode::PullDown01Pct.ppm() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(ppm, -1_000);
    let freq =
        match ClockMultiplier::SuperClock256x.carrier_frequency_hz(WordClockRate::Hz48000, ppm) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误: {e}");
                return;
            }
        };
    assert!((freq - 12_275_712.0).abs() < 1e-3);
    assert!(WordClockRate::Hz44100.is_44k1_family());
    assert!(WordClockRate::Hz96000.is_48k_family());
    assert_eq!(WordClockRate::Hz48000.label_zh(), "48 kHz");
}

#[test]
fn signal_waveform_validation() {
    let good = SignalWaveformMetrics {
        vpp_volts: 3.3,
        dc_offset_volts: 1.65,
        duty_cycle_pct: 50.0,
        rise_time_ns: 4.0,
        fall_time_ns: 4.2,
        overshoot_pct: 5.0,
        undershoot_pct: 4.0,
    };
    let good_res = match validate_bnc_signal_waveform(&good, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(good_res.compliant);
    assert!(good_res.issues.is_empty());

    let bad = SignalWaveformMetrics {
        vpp_volts: 7.2,
        dc_offset_volts: 3.6,
        duty_cycle_pct: 68.0,
        rise_time_ns: 18.0,
        fall_time_ns: 19.0,
        overshoot_pct: 25.0,
        undershoot_pct: 22.0,
    };
    let bad_res = match validate_bnc_signal_waveform(&bad, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!bad_res.compliant);
    assert!(bad_res.issues.len() >= 4);
}

#[test]
fn jitter_grade_and_snr_limit() {
    let master = JitterMeasurement {
        rms_jitter_ps: 50.0,
        peak_to_peak_jitter_ps: 350.0,
        period_jitter_ps: 40.0,
        cycle_to_cycle_jitter_ps: 20.0,
        wander_ns: 0.5,
    };
    let grade = match master.classify() {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(grade, LockQualityGrade::MasteringGrade);
    assert_eq!(grade.label_zh(), "母带级");

    let snr = match master.default_20khz_snr_limit_db() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(snr > 100.0 && snr < 110.0);

    let ui = match master.ui_fraction_pct(WordClockRate::Hz48000, ClockMultiplier::Single1x, 0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(ui > 0.0 && ui < 0.01);

    let bad = JitterMeasurement {
        rms_jitter_ps: 200.0,
        peak_to_peak_jitter_ps: 100.0,
        period_jitter_ps: 10.0,
        cycle_to_cycle_jitter_ps: 10.0,
        wander_ns: 1.0,
    };
    assert!(bad.validate().is_err());
}

#[test]
fn pll_lock_state_machine_lifecycle() {
    let mut cfg = PllLockConfig::studio_default();
    cfg.consecutive_good_for_lock = 3;
    cfg.consecutive_bad_for_holdover = 2;
    cfg.max_holdover_frames = 3;

    let mut mon = match PllLockMonitor::new(cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(mon.state(), PllLockState::FreeRun);

    let good = PllSample {
        signal_present: true,
        freq_offset_ppm: 2.0,
        phase_error_ps: 120.0,
        rms_jitter_ps: 80.0,
    };
    for _ in 0..5 {
        if let Err(e) = mon.update(&good) {
            assert!(false, "意外错误: {e}");
            return;
        }
    }
    assert_eq!(mon.state(), PllLockState::Locked);
    assert_eq!(mon.lock_count(), 1);

    let bad = PllSample {
        signal_present: true,
        freq_offset_ppm: 10.0,
        phase_error_ps: 2_500.0,
        rms_jitter_ps: 900.0,
    };
    for _ in 0..2 {
        if let Err(e) = mon.update(&bad) {
            assert!(false, "意外错误: {e}");
            return;
        }
    }
    assert_eq!(mon.state(), PllLockState::Holdover);
    assert_eq!(mon.unlock_count(), 1);

    for _ in 0..3 {
        if let Err(e) = mon.update(&bad) {
            assert!(false, "意外错误: {e}");
            return;
        }
    }
    assert_eq!(mon.state(), PllLockState::Faulted);

    if let Err(e) = mon.update(&good) {
        assert!(false, "意外错误: {e}");
        return;
    }
    assert_eq!(mon.state(), PllLockState::Acquiring);
    mon.reset();
    assert_eq!(mon.state(), PllLockState::FreeRun);
    assert!(mon.history().len() >= 5);
}

#[test]
fn topology_audit_daisy_chain_and_star() {
    let mut chain = match WordClockTopology::new(
        TopologyKind::DaisyChain,
        "master",
        WordClockRate::Hz48000,
        ClockMultiplier::Single1x,
        PullMode::Nominal,
        5.0,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let cable_short = match CoaxCableSpec::belden_1694a(1.5) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let n1 = BncChainNode {
        id: String::from("adc-1"),
        device_name: String::from("模数转换器 1"),
        termination: TerminationMode::HighZPassThrough,
        cable_from_upstream: cable_short,
        input_capacitance_pf: 20.0,
        upstream_id: Some(String::from("master")),
    };
    let n2 = BncChainNode {
        id: String::from("dac-1"),
        device_name: String::from("数模转换器 1"),
        termination: TerminationMode::Terminated75Ohm,
        cable_from_upstream: cable_short,
        input_capacitance_pf: 22.0,
        upstream_id: Some(String::from("adc-1")),
    };
    assert!(chain.add_node(n1).is_ok());
    assert!(chain.add_node(n2).is_ok());

    let report = match chain.audit() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(report.compliant);
    assert_eq!(report.score_bps, 10_000);
    assert_eq!(report.terminated_count, 1);
    assert_eq!(report.fingerprint_hex.len(), 16);

    if let Some(mid) = chain.nodes.get_mut("adc-1") {
        mid.termination = TerminationMode::Terminated75Ohm;
    }
    let bad_report = match chain.audit() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!bad_report.compliant);
    assert!(bad_report.score_bps < 10_000);

    let mut star = match WordClockTopology::new(
        TopologyKind::StarDistribution,
        "dist-amp",
        WordClockRate::Hz96000,
        ClockMultiplier::Single1x,
        PullMode::Nominal,
        3.0,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let s1 = BncChainNode {
        id: String::from("port-a"),
        device_name: String::from("接口机 A"),
        termination: TerminationMode::Terminated75Ohm,
        cable_from_upstream: cable_short,
        input_capacitance_pf: 18.0,
        upstream_id: Some(String::from("dist-amp")),
    };
    let s2 = BncChainNode {
        id: String::from("port-b"),
        device_name: String::from("接口机 B"),
        termination: TerminationMode::OpenUnterminated,
        cable_from_upstream: cable_short,
        input_capacitance_pf: 18.0,
        upstream_id: Some(String::from("dist-amp")),
    };
    assert!(star.add_node(s1).is_ok());
    assert!(star.add_node(s2).is_ok());
    let star_report = match star.audit() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(!star_report.compliant);
}
