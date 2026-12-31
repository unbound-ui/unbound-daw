use super::{
    OptoCellState, OptoCompConfig, OptoCompError, OptoCompMode, VintageOptoCompressor,
    compute_gain_reduction_db,
};

#[test]
fn 默认配置合法且错误文案为简体中文() {
    let cfg = OptoCompConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(OptoCompMode::Compress.label_zh(), "光学压缩");
    assert_eq!(OptoCompMode::Limit.label_zh(), "光学限幅");

    let errors = [
        OptoCompError::InvalidSampleRate,
        OptoCompError::InvalidPeakReduction,
        OptoCompError::InvalidGainDb,
        OptoCompError::InvalidMix,
        OptoCompError::InvalidHfEmphasis,
        OptoCompError::InvalidStereoLink,
        OptoCompError::InvalidTubeDrive,
        OptoCompError::InvalidSidechainHpfHz,
        OptoCompError::ChannelBufferMismatch,
        OptoCompError::OddInterleavedLength,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn 非法参数校验被正确拦截() {
    assert_eq!(
        VintageOptoCompressor::new(4_000.0, OptoCompConfig::default()).err(),
        Some(OptoCompError::InvalidSampleRate)
    );
    assert_eq!(
        VintageOptoCompressor::new(f64::NAN, OptoCompConfig::default()).err(),
        Some(OptoCompError::InvalidSampleRate)
    );
    let mut cfg = OptoCompConfig::default();
    cfg.peak_reduction = 120.0;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidPeakReduction));
    cfg = OptoCompConfig::default();
    cfg.gain_db = -30.0;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidGainDb));
    cfg = OptoCompConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidMix));
    cfg = OptoCompConfig::default();
    cfg.hf_emphasis = -1.0;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidHfEmphasis));
    cfg = OptoCompConfig::default();
    cfg.sidechain_hpf_hz = 500.0;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidSidechainHpfHz));
    cfg = OptoCompConfig::default();
    cfg.stereo_link = f32::INFINITY;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidStereoLink));
    cfg = OptoCompConfig::default();
    cfg.tube_drive = 2.0;
    assert_eq!(cfg.validate(), Err(OptoCompError::InvalidTubeDrive));
}

#[test]
fn 双阶段释放记忆效应随持续压限增强() {
    let sr = 48_000.0;
    let Ok(mut short_cell) = OptoCellState::new(sr) else {
        assert!(false);
        return;
    };
    let Ok(mut long_cell) = OptoCellState::new(sr) else {
        assert!(false);
        return;
    };

    for _ in 0..960 {
        let _ = short_cell.process_target_gr_db(12.0);
    }
    for _ in 0..72_000 {
        let _ = long_cell.process_target_gr_db(12.0);
    }

    assert!(long_cell.memory_charge() > short_cell.memory_charge() * 2.0);
    assert!(long_cell.effective_release_ms() > short_cell.effective_release_ms() * 2.0);

    let mut short_after = 0.0;
    let mut long_after = 0.0;
    for _ in 0..19_200 {
        short_after = short_cell.process_target_gr_db(0.0);
        long_after = long_cell.process_target_gr_db(0.0);
    }
    assert!(long_after > short_after);
}

#[test]
fn 限幅模式压限深度高于压缩模式() {
    let gr_comp = compute_gain_reduction_db(0.0, -18.0, 3.2, 10.0);
    let gr_lim = compute_gain_reduction_db(0.0, -18.0, 12.0, 4.0);
    assert!(gr_comp > 0.0);
    assert!(gr_lim > gr_comp);
    assert_eq!(compute_gain_reduction_db(-40.0, -18.0, 3.2, 10.0), 0.0);
}

#[test]
fn 旁通与异常输入不会产生非有限值() {
    let cfg = OptoCompConfig {
        bypass: true,
        ..OptoCompConfig::default()
    };
    let Ok(mut comp) = VintageOptoCompressor::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let (l, r) = comp.process_sample(f32::NAN, f32::INFINITY);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    let (l2, r2) = comp.process_sample(0.25, -0.5);
    assert_eq!(l2, 0.25);
    assert_eq!(r2, -0.5);
}

#[test]
fn 立体声与交错缓冲区校验与处理正确() {
    let Ok(mut comp) = VintageOptoCompressor::new(48_000.0, OptoCompConfig::default()) else {
        assert!(false);
        return;
    };
    let mut left = [0.5_f32; 8];
    let mut right = [0.5_f32; 7];
    assert_eq!(
        comp.process_stereo(&mut left, &mut right),
        Err(OptoCompError::ChannelBufferMismatch)
    );
    let mut odd = [0.2_f32; 5];
    assert_eq!(
        comp.process_interleaved_stereo(&mut odd),
        Err(OptoCompError::OddInterleavedLength)
    );

    let mut stereo_l = [0.75_f32; 256];
    let mut stereo_r = [0.75_f32; 256];
    assert_eq!(comp.process_stereo(&mut stereo_l, &mut stereo_r), Ok(()));
    assert!(stereo_l.iter().all(|v| v.is_finite()));
    assert!(stereo_r.iter().all(|v| v.is_finite()));
    let tel = comp.telemetry();
    assert!(tel.gain_reduction_db_max > 0.0);
    assert!(tel.memory_charge_left > 0.0);
    assert!(tel.effective_release_ms_left >= 480.0);
}

#[test]
fn 立体声联动可区分独立与联动包络() {
    let cfg_linked = OptoCompConfig {
        peak_reduction: 65.0,
        stereo_link: 1.0,
        tube_drive: 0.0,
        ..OptoCompConfig::default()
    };
    let cfg_unlinked = OptoCompConfig {
        peak_reduction: 65.0,
        stereo_link: 0.0,
        tube_drive: 0.0,
        ..OptoCompConfig::default()
    };
    let Ok(mut linked) = VintageOptoCompressor::new(48_000.0, cfg_linked) else {
        assert!(false);
        return;
    };
    let Ok(mut unlinked) = VintageOptoCompressor::new(48_000.0, cfg_unlinked) else {
        assert!(false);
        return;
    };
    for _ in 0..2_400 {
        let _ = linked.process_sample(0.9, 0.0);
        let _ = unlinked.process_sample(0.9, 0.0);
    }
    assert!(linked.telemetry().gain_reduction_db_right > 1.0);
    assert!(unlinked.telemetry().gain_reduction_db_right < 0.01);
}

#[test]
fn 重置清空光学记忆与状态() {
    let Ok(mut comp) = VintageOptoCompressor::new(
        48_000.0,
        OptoCompConfig {
            peak_reduction: 70.0,
            ..OptoCompConfig::default()
        },
    ) else {
        assert!(false);
        return;
    };
    for i in 0..12_000_usize {
        let s = if (i / 24).is_multiple_of(2) {
            0.8
        } else {
            -0.8
        };
        let _ = comp.process_sample(s, s);
    }
    assert!(comp.telemetry().gain_reduction_db_max > 0.5);
    assert!(comp.telemetry().memory_charge_left > 0.05);
    comp.reset();
    assert_eq!(comp.telemetry().gain_reduction_db_max, 0.0);
    assert_eq!(comp.telemetry().memory_charge_left, 0.0);
}

#[test]
fn 采样率配置更新与单声道及交错路径正常() {
    let Ok(mut comp) = VintageOptoCompressor::new(44_100.0, OptoCompConfig::default()) else {
        assert!(false);
        return;
    };
    assert_eq!(comp.sample_rate_hz(), 44_100.0);
    assert_eq!(comp.set_sample_rate(96_000.0), Ok(()));
    assert_eq!(comp.sample_rate_hz(), 96_000.0);

    let new_cfg = OptoCompConfig {
        mode: OptoCompMode::Limit,
        peak_reduction: 60.0,
        gain_db: 2.0,
        mix: 0.85,
        hf_emphasis: 50.0,
        sidechain_hpf_hz: 90.0,
        stereo_link: 0.5,
        tube_drive: 0.3,
        bypass: false,
    };
    assert_eq!(comp.set_config(new_cfg), Ok(()));
    assert_eq!(comp.config(), new_cfg);

    let mut mono = [0.6_f32; 128];
    comp.process_mono(&mut mono);
    assert!(mono.iter().all(|v| v.is_finite()));

    let mut interleaved = [0.5_f32; 128];
    assert_eq!(comp.process_interleaved_stereo(&mut interleaved), Ok(()));
    assert!(interleaved.iter().all(|v| v.is_finite()));

    assert!(
        OptoCompError::InvalidSampleRate
            .to_string()
            .contains("采样率")
    );
}
