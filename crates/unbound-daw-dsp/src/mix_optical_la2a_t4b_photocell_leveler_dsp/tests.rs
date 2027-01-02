use super::*;

fn make_leveler(sr: f64) -> OpticalLa2aLeveler {
    match OpticalLa2aLeveler::new(sr) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.as_str());
            loop {}
        }
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f64, sr_hz: f64, amp: f32) {
    let mut i = 0;
    while i < buf.len() {
        let phase = TAU_F64 * freq_hz * (i as f64) / sr_hz;
        buf[i] = (sin_f64(phase) as f32) * amp;
        i += 1;
    }
}

fn calc_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sq = 0.0_f64;
    let mut i = 0;
    while i < buf.len() {
        let v = buf[i] as f64;
        sq += v * v;
        i += 1;
    }
    sqrt_f64(sq / (buf.len() as f64)) as f32
}

#[test]
fn test_math_exp_ln_roundtrip() {
    let values = [-10.0_f64, -3.5, -1.0, 0.0, 0.5, 1.0, 3.2, 8.0];
    let mut i = 0;
    while i < values.len() {
        let x = values[i];
        let y = exp_f64(x);
        let z = ln_f64(y);
        assert!(abs_f64(z - x) < 1.0e-5, "exp/ln 往返误差过大: x={x}, z={z}");
        i += 1;
    }
}

#[test]
fn test_math_db_linear_conversion() {
    assert!(abs_f32(db_to_lin_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_lin_f32(-6.0) - 0.501_187_2) < 1.0e-3);
    assert!(abs_f32(db_to_lin_f32(-20.0) - 0.1) < 1.0e-4);
    assert!(abs_f32(lin_to_db_f32(1.0) - 0.0) < 1.0e-4);
    assert!(abs_f32(lin_to_db_f32(0.1) - (-20.0)) < 1.0e-2);
    assert!(db_to_lin_f32(-160.0) == 0.0);
}

#[test]
fn test_math_sqrt_and_trig() {
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-9);
    assert!(abs_f64(sqrt_f64(4.0) - 2.0) < 1.0e-9);
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-9);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-9);
    assert!(abs_f64(sin_f64(PI_F64 * 0.5) - 1.0) < 1.0e-6);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(cos_f64(PI_F64) + 1.0) < 1.0e-5);
}

#[test]
fn test_math_tanh_bounds() {
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-9);
    assert!(tanh_f64(10.0) == 1.0);
    assert!(tanh_f64(-10.0) == -1.0);
    assert!(abs_f64(tanh_f64(1.0) + tanh_f64(-1.0)) < 1.0e-9);
    assert!(tanh_f64(0.5) > 0.45 && tanh_f64(0.5) < 0.47);
}

#[test]
fn test_denormal_and_nan_protection() {
    assert!(flush_denormal_f32(1.0e-30) == 0.0);
    assert!(flush_denormal_f32(f32::NAN) == 0.0);
    assert!(flush_denormal_f32(f32::INFINITY) == 0.0);
    assert!(flush_denormal_f64(1.0e-35) == 0.0);
    assert!(flush_denormal_f64(f64::NEG_INFINITY) == 0.0);
    assert!(flush_denormal_f32(0.25) == 0.25);
}

#[test]
fn test_new_sample_rate_validation() {
    assert_eq!(
        OpticalLa2aLeveler::new(7_999.0).err(),
        Some(OpticalLa2aError::InvalidSampleRate)
    );
    assert_eq!(
        OpticalLa2aLeveler::new(384_001.0).err(),
        Some(OpticalLa2aError::InvalidSampleRate)
    );
    assert_eq!(
        OpticalLa2aLeveler::new(f64::NAN).err(),
        Some(OpticalLa2aError::InvalidSampleRate)
    );
    assert!(OpticalLa2aLeveler::new(44_100.0).is_ok());
    assert!(OpticalLa2aLeveler::new(96_000.0).is_ok());
    assert!(OpticalLa2aLeveler::new(192_000.0).is_ok());
}

#[test]
fn test_error_messages_chinese() {
    let errors = [
        OpticalLa2aError::InvalidSampleRate,
        OpticalLa2aError::InvalidBlockSize,
        OpticalLa2aError::InvalidParameter,
        OpticalLa2aError::InvalidChannelCount,
        OpticalLa2aError::BufferMismatch,
        OpticalLa2aError::BufferTooLarge,
        OpticalLa2aError::PresetOutOfRange,
        OpticalLa2aError::SnapshotEmpty,
        OpticalLa2aError::InternalStateInvalid,
    ];
    let mut i = 0;
    while i < errors.len() {
        assert!(!errors[i].as_str().is_empty());
        assert!(!errors[i].as_str().is_ascii());
        i += 1;
    }
}

#[test]
fn test_params_validation_and_sanitize() {
    let mut p = OpticalLa2aParams::default();
    assert!(p.validate().is_ok());
    p.peak_reduction = 120.0;
    assert_eq!(p.validate().err(), Some(OpticalLa2aError::InvalidParameter));
    let clean = p.sanitized();
    assert!(clean.validate().is_ok());
    assert_eq!(clean.peak_reduction, MAX_PEAK_REDUCTION);

    p.peak_reduction = f32::NAN;
    assert_eq!(p.validate().err(), Some(OpticalLa2aError::InvalidParameter));
    assert!(p.sanitized().validate().is_ok());
}

#[test]
fn test_parameter_scalar_get_set() {
    let mut leveler = make_leveler(48_000.0);
    assert!(
        leveler
            .set_parameter(ParameterId::PeakReduction, 64.0)
            .is_ok()
    );
    assert_eq!(
        leveler.params().get_scalar(ParameterId::PeakReduction),
        64.0
    );
    assert!(leveler.set_parameter(ParameterId::GainDb, 12.5).is_ok());
    assert_eq!(leveler.params().get_scalar(ParameterId::GainDb), 12.5);
    assert!(leveler.set_parameter(ParameterId::R37Emphasis, 0.8).is_ok());
    assert_eq!(leveler.params().get_scalar(ParameterId::R37Emphasis), 0.8);
    assert!(leveler.set_parameter(ParameterId::ScHpfHz, 120.0).is_ok());
    assert_eq!(leveler.params().get_scalar(ParameterId::ScHpfHz), 120.0);
    assert_eq!(
        leveler.set_parameter(ParameterId::Mix, 1.5).err(),
        Some(OpticalLa2aError::InvalidParameter)
    );
}

#[test]
fn test_bypass_passes_through() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.bypass = true;
    assert!(leveler.set_params(p).is_ok());
    let out_m = leveler.process_sample_mono(0.42);
    assert!(abs_f32(out_m - 0.42) < 1.0e-6);
    let (ol, or) = leveler.process_sample_stereo(-0.31, 0.77);
    assert!(abs_f32(ol + 0.31) < 1.0e-6);
    assert!(abs_f32(or - 0.77) < 1.0e-6);
}

#[test]
fn test_compression_reduces_high_level_signal() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.peak_reduction = 75.0;
    p.gain_db = 0.0;
    p.tube_drive = 0.0;
    p.mix = 1.0;
    assert!(leveler.set_params(p).is_ok());

    let mut buf = [0.0_f32; 2048];
    fill_sine(&mut buf, 440.0, 48_000.0, 0.85);
    let in_rms = calc_rms(&buf);
    let snap = leveler.process_mono_in_place(&mut buf);
    assert!(snap.is_ok());
    if let Ok(m) = snap {
        assert!(
            m.gain_reduction_db > 2.0,
            "应产生明显增益衰减，实际 {}",
            m.gain_reduction_db
        );
        assert!(m.el_luminance > 0.05);
        assert!(m.cds_resistance_ratio < 0.9);
    }
    let out_rms = calc_rms(&buf);
    assert!(out_rms < in_rms * 0.85);
}

#[test]
fn test_limit_mode_stronger_than_compress_mode() {
    let mut comp = make_leveler(48_000.0);
    let mut lim = make_leveler(48_000.0);

    let mut pc = *comp.params();
    pc.peak_reduction = 65.0;
    pc.gain_db = 0.0;
    pc.mode = OpticalMode::Compress;
    assert!(comp.set_params(pc).is_ok());

    let mut pl = *lim.params();
    pl.peak_reduction = 65.0;
    pl.gain_db = 0.0;
    pl.mode = OpticalMode::Limit;
    assert!(lim.set_params(pl).is_ok());

    let mut b1 = [0.0_f32; 2048];
    let mut b2 = [0.0_f32; 2048];
    fill_sine(&mut b1, 1_000.0, 48_000.0, 0.9);
    fill_sine(&mut b2, 1_000.0, 48_000.0, 0.9);
    let _ = comp.process_mono_in_place(&mut b1);
    let _ = lim.process_mono_in_place(&mut b2);
    assert!(
        lim.current_gain_reduction_db() > comp.current_gain_reduction_db(),
        "限幅模式衰减应大于压缩模式"
    );
}

#[test]
fn test_t4b_dual_stage_memory_builds_with_sustained_load() {
    let mut short_leveler = make_leveler(48_000.0);
    let mut long_leveler = make_leveler(48_000.0);
    let mut p = *short_leveler.params();
    p.peak_reduction = 70.0;
    p.gain_db = 0.0;
    p.memory_amount = 0.95;
    assert!(short_leveler.set_params(p).is_ok());
    assert!(long_leveler.set_params(p).is_ok());

    let mut i = 0;
    while i < 1_000 {
        let _ = short_leveler.process_sample_mono(0.8);
        i += 1;
    }
    let mut j = 0;
    while j < 24_000 {
        let _ = long_leveler.process_sample_mono(0.8);
        j += 1;
    }

    assert!(
        long_leveler.current_memory_charge() > short_leveler.current_memory_charge(),
        "长时激励应积累更多 T4B 记忆电荷"
    );
    assert!(
        long_leveler.last_meter().slow_release_weight
            > short_leveler.last_meter().slow_release_weight
    );
}

#[test]
fn test_t4b_memory_release_is_slower_after_long_exposure() {
    let leveler = make_leveler(48_000.0);
    let short_prof = leveler.compute_release_profile(30.0, 800.0);
    let long_prof = leveler.compute_release_profile(1_200.0, 800.0);
    assert!(short_prof.is_ok());
    assert!(long_prof.is_ok());
    if let (Ok(sp), Ok(lp)) = (short_prof, long_prof) {
        let short_end = sp[RELEASE_PROFILE_POINTS - 1].gain_reduction_db;
        let long_end = lp[RELEASE_PROFILE_POINTS - 1].gain_reduction_db;
        assert!(
            long_end >= short_end,
            "长曝光后释放尾音应更持久: long={long_end}, short={short_end}"
        );
        assert!(lp[0].memory_charge > sp[0].memory_charge);
    }
}

#[test]
fn test_zero_peak_reduction_produces_zero_gr() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.peak_reduction = 0.0;
    p.gain_db = 0.0;
    p.tube_drive = 0.0;
    assert!(leveler.set_params(p).is_ok());
    leveler.reset();

    let mut buf = [0.0_f32; 512];
    fill_sine(&mut buf, 440.0, 48_000.0, 0.7);
    let res = leveler.process_mono_in_place(&mut buf);
    assert!(res.is_ok());
    if let Ok(m) = res {
        assert!(m.gain_reduction_db == 0.0);
        assert!(m.cds_resistance_ratio == 1.0);
    }
}

#[test]
fn test_r37_emphasis_increases_hf_sensitivity() {
    let mut low_emp = make_leveler(48_000.0);
    let mut high_emp = make_leveler(48_000.0);
    let mut pl = *low_emp.params();
    pl.peak_reduction = 58.0;
    pl.r37_emphasis = 0.0;
    pl.gain_db = 0.0;
    assert!(low_emp.set_params(pl).is_ok());

    let mut ph = pl;
    ph.r37_emphasis = 1.0;
    assert!(high_emp.set_params(ph).is_ok());

    let mut b1 = [0.0_f32; 2048];
    let mut b2 = [0.0_f32; 2048];
    fill_sine(&mut b1, 6_000.0, 48_000.0, 0.45);
    fill_sine(&mut b2, 6_000.0, 48_000.0, 0.45);
    let _ = low_emp.process_mono_in_place(&mut b1);
    let _ = high_emp.process_mono_in_place(&mut b2);
    assert!(
        high_emp.current_gain_reduction_db() > low_emp.current_gain_reduction_db(),
        "R37 高频强调应提高侧链对高频的灵敏度"
    );
}

#[test]
fn test_stereo_link_modes() {
    let modes = [
        StereoLinkMode::LinkedMax,
        StereoLinkMode::LinkedRms,
        StereoLinkMode::DualMono,
        StereoLinkMode::MidSide,
    ];
    let mut idx = 0;
    while idx < modes.len() {
        let mut leveler = make_leveler(48_000.0);
        let mut p = *leveler.params();
        p.stereo_link = modes[idx];
        p.peak_reduction = 60.0;
        p.gain_db = 0.0;
        assert!(leveler.set_params(p).is_ok());

        let mut left = [0.0_f32; 512];
        let mut right = [0.0_f32; 512];
        fill_sine(&mut left, 440.0, 48_000.0, 0.8);
        fill_sine(&mut right, 440.0, 48_000.0, 0.2);
        let res = leveler.process_stereo_in_place(&mut left, &mut right);
        assert!(res.is_ok());
        if let Ok(m) = res {
            assert!(m.gain_reduction_db > 0.0);
        }
        idx += 1;
    }
}

#[test]
fn test_external_sidechain_drives_reduction() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.peak_reduction = 70.0;
    p.gain_db = 0.0;
    assert!(leveler.set_params(p).is_ok());

    let mut left = [0.05_f32; 1024];
    let mut right = [0.05_f32; 1024];
    let mut sc_l = [0.0_f32; 1024];
    let mut sc_r = [0.0_f32; 1024];
    fill_sine(&mut sc_l, 1_000.0, 48_000.0, 0.9);
    fill_sine(&mut sc_r, 1_000.0, 48_000.0, 0.9);
    let res = leveler.process_stereo_with_sidechain(&mut left, &mut right, &sc_l, &sc_r);
    assert!(res.is_ok());
    if let Ok(m) = res {
        assert!(m.gain_reduction_db > 2.0, "外部侧链应触发衰减");
    }
}

#[test]
fn test_oversampling_modes_stay_finite() {
    let factors = [
        OversamplingFactor::X1,
        OversamplingFactor::X2,
        OversamplingFactor::X4,
    ];
    let mut f = 0;
    while f < factors.len() {
        let mut leveler = make_leveler(48_000.0);
        let mut p = *leveler.params();
        p.oversampling = factors[f];
        p.peak_reduction = 50.0;
        p.tube_drive = 0.5;
        assert!(leveler.set_params(p).is_ok());
        let mut buf = [0.0_f32; 256];
        fill_sine(&mut buf, 1_000.0, 48_000.0, 0.6);
        let res = leveler.process_mono_in_place(&mut buf);
        assert!(res.is_ok());
        let mut i = 0;
        while i < buf.len() {
            assert!(is_finite_f32(buf[i]));
            i += 1;
        }
        f += 1;
    }
}

#[test]
fn test_tube_voicing_modes_and_thd() {
    let voicings = [
        TubeVoicingMode::Classic12Ax7,
        TubeVoicingMode::Warm6Aq5,
        TubeVoicingMode::ModernClean,
        TubeVoicingMode::VintageAged,
    ];
    let mut i = 0;
    while i < voicings.len() {
        let mut leveler = make_leveler(48_000.0);
        let mut p = *leveler.params();
        p.tube_voicing = voicings[i];
        p.tube_drive = 0.7;
        p.peak_reduction = 10.0;
        p.gain_db = 0.0;
        assert!(leveler.set_params(p).is_ok());
        let mut buf = [0.0_f32; 256];
        fill_sine(&mut buf, 220.0, 48_000.0, 0.6);
        let res = leveler.process_mono_in_place(&mut buf);
        assert!(res.is_ok());
        if let Ok(m) = res {
            assert!(is_finite_f32(m.harmonic_thd_estimate));
            assert!(m.harmonic_thd_estimate >= 0.0 && m.harmonic_thd_estimate <= 1.0);
        }
        i += 1;
    }
}

#[test]
fn test_safety_limiter_clamps_excessive_gain() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.peak_reduction = 0.0;
    p.gain_db = 30.0;
    p.tube_drive = 0.0;
    p.safety_limiter = true;
    assert!(leveler.set_params(p).is_ok());
    leveler.reset();
    let mut buf = [0.0_f32; 256];
    fill_sine(&mut buf, 440.0, 48_000.0, 0.8);
    let res = leveler.process_mono_in_place(&mut buf);
    assert!(res.is_ok());
    let mut i = 0;
    while i < buf.len() {
        assert!(abs_f32(buf[i]) <= 1.0);
        i += 1;
    }
    assert!(leveler.last_meter().limiter_active);
}

#[test]
fn test_builtin_presets_all_valid() {
    let mut i = 0;
    while i < PRESET_COUNT {
        let preset = builtin_preset(i);
        assert!(preset.is_ok());
        if let Ok(pr) = preset {
            assert!(pr.params.validate().is_ok());
            assert!(!pr.name_zh.is_empty());
            assert!(!pr.category_zh.is_empty());
        }
        i += 1;
    }
    assert_eq!(
        builtin_preset(PRESET_COUNT).err(),
        Some(OpticalLa2aError::PresetOutOfRange)
    );
}

#[test]
fn test_ab_snapshot_save_recall_and_toggle() {
    let mut leveler = make_leveler(48_000.0);
    assert_eq!(
        leveler.toggle_ab_slot().err(),
        Some(OpticalLa2aError::SnapshotEmpty)
    );
    assert!(
        leveler
            .set_parameter(ParameterId::PeakReduction, 25.0)
            .is_ok()
    );
    leveler.save_snapshot(ActiveSlot::SlotA);
    assert!(
        leveler
            .set_parameter(ParameterId::PeakReduction, 75.0)
            .is_ok()
    );
    leveler.save_snapshot(ActiveSlot::SlotB);
    assert_eq!(leveler.toggle_ab_slot(), Ok(ActiveSlot::SlotB));
    assert_eq!(leveler.params().peak_reduction, 75.0);
    assert_eq!(leveler.toggle_ab_slot(), Ok(ActiveSlot::SlotA));
    assert_eq!(leveler.params().peak_reduction, 25.0);
}

#[test]
fn test_meter_ring_buffer_wrap_and_stats() {
    let mut ring = MeterRingBuffer::new();
    assert!(ring.is_empty());
    assert!(ring.latest().is_none());

    let mut i = 0;
    while i < METER_RING_CAPACITY + 10 {
        let snap = OpticalMeterSnapshot {
            gain_reduction_db: (i % 20) as f32,
            ..OpticalMeterSnapshot::default()
        };
        ring.push(snap);
        i += 1;
    }
    assert_eq!(ring.len(), METER_RING_CAPACITY);
    assert_eq!(ring.peak_gr_hold_db(), 19.0);
    assert!(ring.latest().is_some());
    assert!(ring.get_recent(0).is_some());
    assert!(ring.get_recent(METER_RING_CAPACITY).is_none());
    assert!(ring.average_gain_reduction_db() > 5.0);
    ring.reset_peak_hold();
    assert_eq!(ring.peak_gr_hold_db(), 0.0);
    ring.clear();
    assert!(ring.is_empty());
}

#[test]
fn test_transfer_curve_monotonic_gr() {
    let mut leveler = make_leveler(48_000.0);
    let mut p = *leveler.params();
    p.peak_reduction = 55.0;
    p.gain_db = 0.0;
    assert!(leveler.set_params(p).is_ok());
    let curve = leveler.compute_transfer_curve();
    assert_eq!(curve.len(), TRANSFER_CURVE_POINTS);
    let first = curve[0];
    let last = curve[TRANSFER_CURVE_POINTS - 1];
    assert!(last.gain_reduction_db > first.gain_reduction_db);
    assert!(last.gain_reduction_db > 1.0);
}

#[test]
fn test_buffer_error_handling() {
    let mut leveler = make_leveler(48_000.0);
    let mut empty: [f32; 0] = [];
    assert_eq!(
        leveler.process_mono_in_place(&mut empty).err(),
        Some(OpticalLa2aError::InvalidBlockSize)
    );

    let a = [0.0_f32; 16];
    let mut b = [0.0_f32; 32];
    assert_eq!(
        leveler.process_mono_block(&a, &mut b).err(),
        Some(OpticalLa2aError::BufferMismatch)
    );

    let mut l = [0.0_f32; 16];
    let mut r = [0.0_f32; 8];
    assert_eq!(
        leveler.process_stereo_in_place(&mut l, &mut r).err(),
        Some(OpticalLa2aError::BufferMismatch)
    );
}

#[test]
fn test_nan_input_recovery_and_diagnose() {
    let mut leveler = make_leveler(48_000.0);
    let mut buf = [0.0_f32; 128];
    buf[10] = f32::NAN;
    buf[20] = f32::INFINITY;
    buf[30] = f32::NEG_INFINITY;
    let res = leveler.process_mono_in_place(&mut buf);
    assert!(res.is_ok());
    let mut i = 0;
    while i < buf.len() {
        assert!(is_finite_f32(buf[i]));
        i += 1;
    }
    let diag = leveler.diagnose();
    assert!(diag.healthy);
    assert!(diag.channels_finite);
    assert!(diag.memory_in_bounds);
    assert!(diag.sample_rate_valid);
    assert!(diag.params_valid);
}

#[test]
fn test_cell_revisions_and_reset() {
    let revisions = [
        T4bCellRevision::Standard1965,
        T4bCellRevision::FastBroadcast,
        T4bCellRevision::SlowMastering,
        T4bCellRevision::AgedDualStage,
    ];
    let mut r = 0;
    while r < revisions.len() {
        let mut leveler = make_leveler(48_000.0);
        let mut p = *leveler.params();
        p.cell_revision = revisions[r];
        p.peak_reduction = 50.0;
        assert!(leveler.set_params(p).is_ok());
        assert!(!revisions[r].name_zh().is_empty());
        let mut buf = [0.5_f32; 256];
        assert!(leveler.process_mono_in_place(&mut buf).is_ok());
        assert!(leveler.total_frames_processed() == 256);
        leveler.reset();
        assert!(leveler.total_frames_processed() == 0);
        assert!(leveler.current_memory_charge() == 0.0);
        r += 1;
    }
}

#[test]
fn test_release_profile_validation() {
    let leveler = make_leveler(48_000.0);
    assert_eq!(
        leveler.compute_release_profile(1.0, 500.0).err(),
        Some(OpticalLa2aError::InvalidParameter)
    );
    assert_eq!(
        leveler.compute_release_profile(100.0, 10.0).err(),
        Some(OpticalLa2aError::InvalidParameter)
    );
    assert!(leveler.compute_release_profile(100.0, 500.0).is_ok());
}
