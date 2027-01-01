use super::*;

fn make_default_comp() -> Result<OpticalOptoCompressor, OpticalOptoError> {
    OpticalOptoCompressor::new(OpticalOptoConfig::default())
}

#[test]
fn config_validation_rejects_out_of_range_and_uses_zh_messages() -> Result<(), OpticalOptoError> {
    let mut cfg = OpticalOptoConfig::default();
    cfg.sample_rate = 1000.0;
    let err = match OpticalOptoCompressor::new(cfg) {
        Ok(_) => return Err(OpticalOptoError::InvalidSampleRate),
        Err(e) => e,
    };
    assert_eq!(err, OpticalOptoError::InvalidSampleRate);
    assert!(err.message_zh().contains("采样率"));

    let mut cfg_order = OpticalOptoConfig::default();
    cfg_order.fast_release_ms = 300.0;
    cfg_order.slow_release_ms = 150.0;
    let err_order = match OpticalOptoCompressor::new(cfg_order) {
        Ok(_) => return Err(OpticalOptoError::InvalidReleaseOrder),
        Err(e) => e,
    };
    assert_eq!(err_order, OpticalOptoError::InvalidReleaseOrder);
    assert!(err_order.message_zh().contains("慢释放"));

    let mut cfg_hpf = OpticalOptoConfig::default();
    cfg_hpf.sample_rate = 8000.0;
    cfg_hpf.sidechain_hpf_hz = 650.0;
    assert_eq!(
        OpticalOptoCompressor::new(cfg_hpf).err(),
        Some(OpticalOptoError::InvalidSidechainHpfHz)
    );
    Ok(())
}

#[test]
fn soft_knee_compression_and_limit_mode_behave_monotonically() -> Result<(), OpticalOptoError> {
    let mut cfg_comp = OpticalOptoConfig::default();
    cfg_comp.peak_reduction = 50.0;
    cfg_comp.threshold_db = -18.0;
    cfg_comp.knee_db = 12.0;
    cfg_comp.mode = OpticalOptoMode::Compress;
    let comp = OpticalOptoCompressor::new(cfg_comp)?;

    let mut cfg_lim = cfg_comp;
    cfg_lim.mode = OpticalOptoMode::Limit;
    let lim = OpticalOptoCompressor::new(cfg_lim)?;

    let gr_quiet = comp.compute_static_gain_reduction_db(-60.0);
    let gr_knee = comp.compute_static_gain_reduction_db(-30.0);
    let gr_loud = comp.compute_static_gain_reduction_db(-6.0);
    let gr_loud_lim = lim.compute_static_gain_reduction_db(-6.0);

    assert_eq!(gr_quiet, 0.0);
    assert!(gr_knee > 0.0);
    assert!(gr_loud > gr_knee);
    assert!(gr_loud_lim > gr_loud);
    Ok(())
}

#[test]
fn photocell_memory_dual_stage_release_holds_longer_after_sustained_load()
-> Result<(), OpticalOptoError> {
    let mut cfg = OpticalOptoConfig::default();
    cfg.sample_rate = 48000.0;
    cfg.peak_reduction = 75.0;
    cfg.attack_ms = 5.0;
    cfg.fast_release_ms = 40.0;
    cfg.slow_release_ms = 1800.0;
    cfg.memory_amount = 0.85;
    cfg.memory_charge_ms = 120.0;
    cfg.sidechain_hpf_enabled = false;

    let mut short_comp = OpticalOptoCompressor::new(cfg)?;
    let mut long_comp = OpticalOptoCompressor::new(cfg)?;

    for _ in 0..480 {
        let _ = short_comp.process_frame(0.9, 0.9);
    }
    let short_mem = short_comp.telemetry().memory_charge;

    for _ in 0..24000 {
        let _ = long_comp.process_frame(0.9, 0.9);
    }
    let long_mem = long_comp.telemetry().memory_charge;
    assert!(long_mem > short_mem + 0.1);

    for _ in 0..9600 {
        let _ = short_comp.process_frame(0.0, 0.0);
        let _ = long_comp.process_frame(0.0, 0.0);
    }
    assert!(long_comp.telemetry().current_gr_db > short_comp.telemetry().current_gr_db);
    Ok(())
}

#[test]
fn sidechain_hpf_reduces_low_frequency_pumping() -> Result<(), OpticalOptoError> {
    let mut cfg_on = OpticalOptoConfig::default();
    cfg_on.sample_rate = 48000.0;
    cfg_on.peak_reduction = 65.0;
    cfg_on.sidechain_hpf_enabled = true;
    cfg_on.sidechain_hpf_hz = 220.0;

    let mut cfg_off = cfg_on;
    cfg_off.sidechain_hpf_enabled = false;

    let mut comp_on = OpticalOptoCompressor::new(cfg_on)?;
    let mut comp_off = OpticalOptoCompressor::new(cfg_off)?;

    let omega = TAU * 40.0 / 48000.0;
    for i in 0..4800 {
        let (s, _) = sin_cos_approx(omega * (i as f32));
        let x = s * 0.85;
        let _ = comp_on.process_frame(x, x);
        let _ = comp_off.process_frame(x, x);
    }
    assert!(comp_on.telemetry().peak_gr_db + 0.5 < comp_off.telemetry().peak_gr_db);
    Ok(())
}

#[test]
fn stereo_link_and_independent_modes_differ_on_asymmetric_signal() -> Result<(), OpticalOptoError> {
    let mut cfg_link = OpticalOptoConfig::default();
    cfg_link.peak_reduction = 70.0;
    cfg_link.stereo_link = 1.0;
    let mut comp_link = OpticalOptoCompressor::new(cfg_link)?;

    let mut cfg_dual = cfg_link;
    cfg_dual.stereo_link = 0.0;
    let mut comp_dual = OpticalOptoCompressor::new(cfg_dual)?;

    let mut out_r_link = 0.0;
    let mut out_r_dual = 0.0;
    for _ in 0..2400 {
        let (_, rl) = comp_link.process_frame(0.95, 0.05);
        let (_, rd) = comp_dual.process_frame(0.95, 0.05);
        out_r_link = rl;
        out_r_dual = rd;
    }
    assert!(out_r_dual > out_r_link * 1.15);
    Ok(())
}

#[test]
fn denormal_and_non_finite_inputs_are_guarded() -> Result<(), OpticalOptoError> {
    let mut comp = make_default_comp()?;
    let tiny = f32::from_bits(1);
    let (l1, r1) = comp.process_frame(tiny, -tiny);
    assert!(l1.is_finite() && r1.is_finite());
    assert_eq!(l1, 0.0);
    assert_eq!(r1, 0.0);
    assert!(comp.telemetry().denormals_flushed >= 2);

    let (l2, r2) = comp.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(l2, 0.0);
    assert_eq!(r2, 0.0);
    assert!(comp.telemetry().non_finite_guarded >= 2);

    assert_eq!(
        comp.process_frame_checked(f32::NEG_INFINITY, 0.0).err(),
        Some(OpticalOptoError::NonFiniteSample)
    );
    Ok(())
}

#[test]
fn makeup_gain_bypass_and_block_length_mismatch_work() -> Result<(), OpticalOptoError> {
    let mut cfg = OpticalOptoConfig::default();
    cfg.peak_reduction = 0.0;
    cfg.makeup_gain_db = 6.0;
    let mut comp = OpticalOptoCompressor::new(cfg)?;
    let (l, r) = comp.process_frame(0.25, -0.25);
    assert!((l - 0.5).abs() < 0.02);
    assert!((r + 0.5).abs() < 0.02);

    cfg.bypass = true;
    comp.update_config(cfg)?;
    let (bl, br) = comp.process_frame(0.25, -0.25);
    assert_eq!(bl, 0.25);
    assert_eq!(br, -0.25);

    let mut left = [0.1_f32, 0.2_f32];
    let mut right = [0.1_f32];
    assert_eq!(
        comp.process_stereo_block(&mut left, &mut right).err(),
        Some(OpticalOptoError::InvalidBlockLength)
    );
    Ok(())
}

#[test]
fn math_helpers_roundtrip_db_and_exp_ln() {
    for db in [-60.0_f32, -24.0, -6.0, 0.0, 6.0, 18.0] {
        let lin = db_to_lin(db);
        let back = lin_to_db(lin);
        assert!((back - db).abs() < 0.05);
    }
    let (s, c) = sin_cos_approx(0.0);
    assert!(s.abs() < 1.0e-5);
    assert!((c - 1.0).abs() < 1.0e-5);
}
