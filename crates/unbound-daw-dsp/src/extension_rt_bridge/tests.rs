use super::{
    BridgeConfig, BridgeError, BridgeFaultCode, BridgeState, ExtensionRtBridge,
    MAX_BRIDGE_BLOCK_FRAMES, MonoExtensionProcessor, StereoExtensionKernel, TransportSnapshot,
    WhiteboxToSandboxAdapter, run_deterministic_cert,
};

struct GainMonoExt {
    gain: f32,
}

impl GainMonoExt {
    fn new(gain: f32) -> Self {
        Self { gain }
    }
}

impl MonoExtensionProcessor for GainMonoExt {
    fn reset(&mut self, _sample_rate_hz: f32) {}

    fn set_param_normalized(&mut self, param_index: usize, value: f32) {
        if param_index == 0 {
            self.gain = value;
        }
    }

    fn process_mono_block(&mut self, input: &[f32], output: &mut [f32]) {
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = *src * self.gain;
        }
    }
}

struct FaultInjectKernel {
    mode: u8,
    reset_count: u32,
}

impl FaultInjectKernel {
    fn new(mode: u8) -> Self {
        Self {
            mode,
            reset_count: 0,
        }
    }
}

impl StereoExtensionKernel for FaultInjectKernel {
    fn reset(&mut self, _sample_rate_hz: f32) {
        self.reset_count = self.reset_count.saturating_add(1);
    }

    fn set_param_normalized(&mut self, _param_index: usize, _value: f32) {}

    fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        _smoothed_params: &[f32; super::MAX_BRIDGE_PARAMS],
        _transport: &TransportSnapshot,
    ) -> BridgeFaultCode {
        for idx in 0..in_l.len() {
            match self.mode {
                1 => {
                    out_l[idx] = f32::NAN;
                    out_r[idx] = f32::INFINITY;
                }
                2 => {
                    out_l[idx] = 1e-40_f32;
                    out_r[idx] = -1e-40_f32;
                }
                _ => {
                    out_l[idx] = in_l[idx] * 0.5;
                    out_r[idx] = in_r[idx] * 0.5;
                }
            }
        }
        BridgeFaultCode::None
    }
}

#[test]
fn state_transitions_active_bypass_fault_isolated_and_recover() -> Result<(), BridgeError> {
    let config = BridgeConfig {
        sample_rate_hz: 48_000.0,
        smoothing_coeff: 1.0,
        max_output_abs: 4.0,
        budget_limit_units: 500,
        max_consecutive_faults: 2,
        bypass_fade_frames: 4,
    };
    let mut bridge = ExtensionRtBridge::new(config)?;
    let mut kernel = FaultInjectKernel::new(0);
    let transport = TransportSnapshot::with_sample_rate(48_000.0);

    let in_l = [0.8_f32; 8];
    let in_r = [-0.6_f32; 8];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];

    assert_eq!(bridge.state(), BridgeState::Active);
    bridge.process_stereo_block(
        &mut kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        100,
    )?;
    assert!((out_l[0] - 0.4).abs() < 1e-6);
    assert!((out_r[0] + 0.3).abs() < 1e-6);

    bridge.set_safe_bypass(true);
    assert_eq!(bridge.state(), BridgeState::SafeBypass);
    bridge.process_stereo_block(
        &mut kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        100,
    )?;
    assert!((out_l[7] - 0.8).abs() < 1e-6);
    assert!((out_r[7] + 0.6).abs() < 1e-6);

    bridge.set_safe_bypass(false);
    assert_eq!(bridge.state(), BridgeState::Active);

    bridge.process_stereo_block(
        &mut kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        900,
    )?;
    assert_eq!(bridge.state(), BridgeState::Active);
    assert_eq!(bridge.telemetry().timeout_count, 1);

    bridge.process_stereo_block(
        &mut kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        900,
    )?;
    assert_eq!(bridge.state(), BridgeState::FaultIsolated);
    assert_eq!(bridge.telemetry().timeout_count, 2);
    assert_eq!(
        bridge.telemetry().last_fault,
        BridgeFaultCode::TimeoutExceeded
    );
    assert_eq!(kernel.reset_count, 1);

    bridge.set_safe_bypass(false);
    assert_eq!(bridge.state(), BridgeState::FaultIsolated);

    let isolated_res = bridge.process_stereo_block(
        &mut kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        100,
    );
    assert_eq!(isolated_res, Err(BridgeError::FaultIsolated));
    assert!((out_l[7] - 0.8).abs() < 1e-6);

    bridge.acknowledge_fault_and_recover(&mut kernel);
    assert_eq!(bridge.state(), BridgeState::Active);
    assert_eq!(bridge.telemetry().last_fault, BridgeFaultCode::None);
    assert_eq!(kernel.reset_count, 2);
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_denormals_at_block_level() -> Result<(), BridgeError> {
    let config = BridgeConfig {
        sample_rate_hz: 48_000.0,
        smoothing_coeff: 1.0,
        max_output_abs: 2.0,
        budget_limit_units: 1000,
        max_consecutive_faults: 3,
        bypass_fade_frames: 4,
    };
    let transport = TransportSnapshot::with_sample_rate(48_000.0);
    let in_l = [0.5_f32; 8];
    let in_r = [0.5_f32; 8];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];

    let mut nf_bridge = ExtensionRtBridge::new(config)?;
    let mut nf_kernel = FaultInjectKernel::new(1);
    nf_bridge.process_stereo_block(
        &mut nf_kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        100,
    )?;
    for idx in 0..8 {
        assert_eq!(out_l[idx], 0.0);
        assert_eq!(out_r[idx], 0.0);
    }
    let nf_tel = nf_bridge.telemetry();
    assert_eq!(nf_tel.non_finite_count, 16);
    assert_eq!(nf_tel.last_fault, BridgeFaultCode::NonFiniteOutput);

    let mut dn_bridge = ExtensionRtBridge::new(config)?;
    let mut dn_kernel = FaultInjectKernel::new(2);
    dn_bridge.process_stereo_block(
        &mut dn_kernel,
        &in_l,
        &in_r,
        &mut out_l,
        &mut out_r,
        &transport,
        100,
    )?;
    for idx in 0..8 {
        assert_eq!(out_l[idx], 0.0);
        assert_eq!(out_r[idx], 0.0);
        assert!(!out_l[idx].is_subnormal());
        assert!(!out_r[idx].is_subnormal());
    }
    let dn_tel = dn_bridge.telemetry();
    assert_eq!(dn_tel.denormal_count, 16);
    assert_eq!(dn_tel.last_fault, BridgeFaultCode::DenormalBurst);
    Ok(())
}

#[test]
fn deterministic_bypass_fade_is_smooth_and_repeatable() -> Result<(), BridgeError> {
    let config = BridgeConfig {
        sample_rate_hz: 48_000.0,
        smoothing_coeff: 1.0,
        max_output_abs: 4.0,
        budget_limit_units: 1000,
        max_consecutive_faults: 3,
        bypass_fade_frames: 4,
    };
    let transport = TransportSnapshot::with_sample_rate(48_000.0);
    let in_l = [1.0_f32; 8];
    let in_r = [1.0_f32; 8];
    let mut run1_l = [0.0_f32; 8];
    let mut run1_r = [0.0_f32; 8];
    let mut run2_l = [0.0_f32; 8];
    let mut run2_r = [0.0_f32; 8];

    let mut bridge1 = ExtensionRtBridge::new(config)?;
    let mut kernel1 = FaultInjectKernel::new(0);
    bridge1.set_safe_bypass(true);
    bridge1.process_stereo_block(
        &mut kernel1,
        &in_l,
        &in_r,
        &mut run1_l,
        &mut run1_r,
        &transport,
        100,
    )?;

    let mut bridge2 = ExtensionRtBridge::new(config)?;
    let mut kernel2 = FaultInjectKernel::new(0);
    bridge2.set_safe_bypass(true);
    bridge2.process_stereo_block(
        &mut kernel2,
        &in_l,
        &in_r,
        &mut run2_l,
        &mut run2_r,
        &transport,
        100,
    )?;

    for idx in 0..8 {
        assert_eq!(run1_l[idx].to_bits(), run2_l[idx].to_bits());
        assert_eq!(run1_r[idx].to_bits(), run2_r[idx].to_bits());
    }
    assert!((run1_l[0] - 1.0).abs() < 1e-6);

    bridge1.set_safe_bypass(false);
    bridge1.process_stereo_block(
        &mut kernel1,
        &in_l,
        &in_r,
        &mut run1_l,
        &mut run1_r,
        &transport,
        100,
    )?;
    assert!((run1_l[0] - 0.875).abs() < 1e-6);
    assert!((run1_l[1] - 0.75).abs() < 1e-6);
    assert!((run1_l[2] - 0.625).abs() < 1e-6);
    assert!((run1_l[3] - 0.5).abs() < 1e-6);
    assert!((run1_l[7] - 0.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn whitebox_adapter_and_multirate_cert_pass() -> Result<(), BridgeError> {
    let rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32];
    for sr in rates {
        let mut adapter =
            WhiteboxToSandboxAdapter::new(GainMonoExt::new(0.75), GainMonoExt::new(0.75));
        let report = run_deterministic_cert(&mut adapter, sr, 64, 256)?;
        assert!(report.passed);
        assert!(report.zero_nan_inf);
        assert!(report.denormal_safe);
        assert!(report.offline_bit_exact);
        assert!(report.timeout_isolation_verified);
        assert_eq!(report.cert_score, 100);
    }
    Ok(())
}

#[test]
fn rejects_invalid_config_and_block_limits() -> Result<(), BridgeError> {
    let bad_cfg = BridgeConfig {
        sample_rate_hz: -1.0,
        ..BridgeConfig::default()
    };
    assert_eq!(
        ExtensionRtBridge::new(bad_cfg).err(),
        Some(BridgeError::InvalidSampleRate)
    );

    let mut bridge = ExtensionRtBridge::new(BridgeConfig::default())?;
    assert_eq!(
        bridge.set_target_param(64, 0.5),
        Err(BridgeError::ParamIndexOutOfBounds)
    );
    assert_eq!(
        bridge.current_param(64),
        Err(BridgeError::ParamIndexOutOfBounds)
    );

    let mut kernel = FaultInjectKernel::new(0);
    let too_big_in = [0.0_f32; MAX_BRIDGE_BLOCK_FRAMES + 1];
    let mut too_big_out_l = [0.0_f32; MAX_BRIDGE_BLOCK_FRAMES + 1];
    let mut too_big_out_r = [0.0_f32; MAX_BRIDGE_BLOCK_FRAMES + 1];
    let transport = TransportSnapshot::default();
    assert_eq!(
        bridge.process_stereo_block(
            &mut kernel,
            &too_big_in,
            &too_big_in,
            &mut too_big_out_l,
            &mut too_big_out_r,
            &transport,
            10,
        ),
        Err(BridgeError::BlockTooLarge)
    );
    Ok(())
}

#[test]
fn error_messages_are_pure_simplified_chinese() {
    let errors = [
        BridgeError::InvalidSampleRate,
        BridgeError::BlockTooLarge,
        BridgeError::ParamIndexOutOfBounds,
        BridgeError::InvalidTransport,
        BridgeError::FaultIsolated,
        BridgeError::InvalidBlockSize,
        BridgeError::InvalidTotalFrames,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.bytes().any(|b| b.is_ascii_alphabetic()));
    }
}

#[test]
fn static_redline_audit() {
    let sources = [include_str!("mod.rs"), include_str!("tests.rs")];
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let bad_u = ["un", "safe"].concat();
    let bad_e = ["ext", "ern"].concat();
    let bad_t = ["trans", "mute"].concat();
    let hash_map = ["Hash", "Map"].concat();
    let hash_set = ["Hash", "Set"].concat();
    let unwrap_kw = [".un", "wrap("].concat();
    let expect_kw = [".ex", "pect("].concat();
    let panic_kw = ["pan", "ic!"].concat();
    let todo_kw = ["to", "do!"].concat();
    let unimpl_kw = ["unimple", "mented!"].concat();
    let unreach_kw = ["unreach", "able!"].concat();
    let forbidden = [
        slash_slash,
        slash_star,
        bad_u,
        bad_e,
        bad_t,
        hash_map,
        hash_set,
        unwrap_kw,
        expect_kw,
        panic_kw,
        todo_kw,
        unimpl_kw,
        unreach_kw,
    ];
    for src in sources {
        for pat in &forbidden {
            assert!(!src.contains(pat.as_str()));
        }
    }
}
