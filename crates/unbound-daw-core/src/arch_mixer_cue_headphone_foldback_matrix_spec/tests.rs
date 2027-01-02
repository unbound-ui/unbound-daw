use super::{
    CueBusConfig, CueBusId, CueError, CueFoldbackMatrix, CueMixMode, CueSendRoute, DelayBypassMode,
    MatrixConfig, SendTapPoint, SourceChannelId, SourceChannelSpec, StereoMode, TalkbackMode,
};
use std::collections::BTreeMap;

fn make_bus(id: u32, port: u16, name: &str) -> CueBusConfig {
    CueBusConfig {
        bus_id: CueBusId(id),
        name: name.to_string(),
        output_port: port,
        stereo_mode: StereoMode::Stereo,
        mix_mode: CueMixMode::Independent,
        bypass_mode: DelayBypassMode::Compensated,
        master_gain_db: 0.0,
        master_pan: 0.0,
        muted: false,
        solo: false,
        talkback_enabled: true,
        talkback_mode: TalkbackMode::Dimmed,
        talkback_duck_db: -12.0,
        safety_ceiling_db: -1.0,
        max_bypass_latency_samples: 256,
    }
}

fn make_channel(id: u32, name: &str, latency: u32, armed: bool) -> SourceChannelSpec {
    SourceChannelSpec {
        channel_id: SourceChannelId(id),
        name: name.to_string(),
        main_gain_db: 0.0,
        main_pan: 0.0,
        insert_latency_samples: latency,
        hardware_input_latency_samples: 32,
        record_armed: armed,
        main_muted: false,
        is_click_or_guide: false,
    }
}

fn make_route(bus_id: u32, channel_id: u32, tap: SendTapPoint) -> CueSendRoute {
    CueSendRoute {
        bus_id: CueBusId(bus_id),
        channel_id: SourceChannelId(channel_id),
        enabled: true,
        gain_db: 0.0,
        pan: 0.0,
        tap_point: tap,
        muted: false,
        invert_phase: false,
        force_low_latency: false,
        bypass_inserts_in_cue: false,
    }
}

#[test]
fn register_bus_and_port_conflict() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    assert_eq!(matrix.register_bus(make_bus(1, 3, "主唱耳机")), Ok(()));
    assert_eq!(
        matrix.register_bus(make_bus(2, 3, "鼓手耳机")),
        Err(CueError::HardwareOutputConflict {
            output_port: 3,
            existing_bus: 1,
        })
    );
    let err_text = CueError::HardwareOutputConflict {
        output_port: 3,
        existing_bus: 1,
    }
    .to_string();
    assert!(err_text.contains("物理输出端口"));
}

#[test]
fn delay_bypass_modes_save_latency() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    let mut bus = make_bus(1, 3, "录音棚耳机");
    bus.bypass_mode = DelayBypassMode::DirectZeroLatency;
    assert_eq!(matrix.register_bus(bus), Ok(()));
    assert_eq!(
        matrix.register_channel(make_channel(10, "人声", 512, true)),
        Ok(())
    );
    assert_eq!(
        matrix.register_channel(make_channel(11, "伴奏", 256, false)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 10, SendTapPoint::PreFader)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 11, SendTapPoint::PreFader)),
        Ok(())
    );

    let eval = match matrix.evaluate_bus(CueBusId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(eval.bypassed_channel_ids.contains(&SourceChannelId(10)));
    assert!(!eval.bypassed_channel_ids.contains(&SourceChannelId(11)));
    assert_eq!(eval.total_saved_latency_samples, 512);
    assert_eq!(eval.max_effective_latency_samples, 288);
}

#[test]
fn low_latency_threshold_and_pre_insert() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    let mut bus = make_bus(1, 5, "吉他耳机");
    bus.bypass_mode = DelayBypassMode::LowLatencyThreshold { max_samples: 200 };
    assert_eq!(matrix.register_bus(bus), Ok(()));
    assert_eq!(
        matrix.register_channel(make_channel(1, "电吉他", 300, false)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 1, SendTapPoint::PreFader)),
        Ok(())
    );
    let eval = match matrix.evaluate_bus(CueBusId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(eval.total_saved_latency_samples, 300);
    assert_eq!(eval.max_effective_latency_samples, 32);

    assert_eq!(
        matrix.set_bus_bypass_mode(CueBusId(1), DelayBypassMode::Compensated),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 1, SendTapPoint::PreInsert)),
        Ok(())
    );
    let eval2 = match matrix.evaluate_bus(CueBusId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(eval2.max_effective_latency_samples, 32);
    assert_eq!(eval2.total_saved_latency_samples, 0);
}

#[test]
fn talkback_dimming_and_safety_limiter() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    let mut bus = make_bus(1, 7, "乐手耳机");
    bus.safety_ceiling_db = -6.0;
    bus.talkback_duck_db = -12.0;
    assert_eq!(matrix.register_bus(bus), Ok(()));
    assert_eq!(
        matrix.register_channel(make_channel(1, "贝斯", 64, false)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 1, SendTapPoint::PreFader)),
        Ok(())
    );

    let mut inputs = BTreeMap::new();
    inputs.insert(SourceChannelId(1), (0.8, 0.8));

    let (no_tb_l, no_tb_r) = match matrix.mix_frame(CueBusId(1), &inputs, 0.4) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(no_tb_l <= 0.502 && no_tb_r <= 0.502);

    matrix.set_talkback_pressed(true);
    let eval = match matrix.evaluate_bus(CueBusId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(eval.talkback_active);
    assert_eq!(eval.active_routes[0].talkback_duck_applied_db, -12.0);
}

#[test]
fn solo_isolation_across_multiple_buses() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    let mut bus_a = make_bus(1, 3, "耳机一");
    bus_a.solo = true;
    let bus_b = make_bus(2, 5, "耳机二");
    assert_eq!(matrix.register_bus(bus_a), Ok(()));
    assert_eq!(matrix.register_bus(bus_b), Ok(()));
    assert_eq!(
        matrix.register_channel(make_channel(1, "键盘", 64, false)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(1, 1, SendTapPoint::PreFader)),
        Ok(())
    );
    assert_eq!(
        matrix.set_route(make_route(2, 1, SendTapPoint::PreFader)),
        Ok(())
    );

    let all = match matrix.evaluate_all() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(all[&CueBusId(1)].active_routes[0].active);
    assert!(!all[&CueBusId(2)].active_routes[0].active);
    assert_eq!(all[&CueBusId(2)].master_gain_linear, 0.0);
}

#[test]
fn copy_main_and_clone_bus_mix() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    assert_eq!(matrix.register_bus(make_bus(1, 3, "耳机甲")), Ok(()));
    assert_eq!(matrix.register_bus(make_bus(2, 5, "耳机乙")), Ok(()));
    let mut ch = make_channel(1, "主唱", 128, true);
    ch.main_gain_db = -3.0;
    ch.main_pan = 0.25;
    assert_eq!(matrix.register_channel(ch), Ok(()));

    let copied = match matrix.copy_main_mix_to_bus(CueBusId(1), SendTapPoint::PreFader) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(copied, 1);

    let cloned = match matrix.clone_bus_mix(CueBusId(1), CueBusId(2)) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(cloned, 1);

    let summary = matrix.summary();
    assert_eq!(summary.route_count, 2);
}

#[test]
fn checksum_and_validation_guards() {
    let mut config = MatrixConfig::default();
    config.max_cue_buses = 0;
    assert_eq!(
        CueFoldbackMatrix::new(config).err(),
        Some(CueError::InvalidMatrixConfig)
    );

    let mut matrix = CueFoldbackMatrix::default_studio();
    assert_eq!(matrix.register_bus(make_bus(1, 3, "返听主")), Ok(()));
    let sum = matrix.checksum();
    assert_eq!(matrix.verify_checksum(sum), Ok(()));
    assert!(matrix.verify_checksum(sum.wrapping_add(1)).is_err());

    let mut bad_bus = make_bus(2, 5, "无效限幅");
    bad_bus.safety_ceiling_db = 3.0;
    assert_eq!(
        matrix.register_bus(bad_bus),
        Err(CueError::InvalidSafetyCeilingDb)
    );
}

#[test]
fn follow_main_mode_and_phase_invert() {
    let mut matrix = CueFoldbackMatrix::default_studio();
    let mut bus = make_bus(1, 3, "跟主混音");
    bus.mix_mode = CueMixMode::FollowMainBoth;
    assert_eq!(matrix.register_bus(bus), Ok(()));
    let mut ch = make_channel(1, "军鼓底", 64, false);
    ch.main_gain_db = -6.0;
    ch.main_pan = 0.2;
    assert_eq!(matrix.register_channel(ch), Ok(()));
    let mut route = make_route(1, 1, SendTapPoint::PreFader);
    route.gain_db = 3.0;
    route.pan = 0.3;
    route.invert_phase = true;
    assert_eq!(matrix.set_route(route), Ok(()));

    let eval = match matrix.evaluate_bus(CueBusId(1)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let resolved = &eval.active_routes[0];
    assert!((resolved.effective_gain_db - (-3.0)).abs() < 1e-9);
    assert!((resolved.effective_pan - 0.5).abs() < 1e-9);
    assert_eq!(resolved.phase_sign, -1.0);
}
