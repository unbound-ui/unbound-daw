use std::collections::BTreeMap;

use super::{
    BusConfig, BusId, BusSendConfig, HeadroomSeverity, MuteFollowMode, PanFollowMode, PanLaw,
    PolarityMode, SendId, SendMatrixSpec, SendSpecError, SendTapPoint, SoloBehavior, StereoFrame,
    SummingCorrelation, TrackId, TrackStripConfig, correlated_pair_gain_db, db_to_linear,
    linear_to_db,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            loop {}
        }
    }
}

fn build_basic_matrix() -> SendMatrixSpec {
    let mut matrix = SendMatrixSpec::new();
    let mut bus = BusConfig::new(must_ok(BusId::new("bus_reverb")), "混响总线");
    bus.pan_law = PanLaw::Linear;
    bus.headroom_ceiling_db = 0.0;
    bus.warning_margin_db = 3.0;
    must_ok(matrix.upsert_bus(bus));

    let mut track = TrackStripConfig::new(must_ok(TrackId::new("trk_vocal")), "主唱");
    track.fx_gain_db = 6.0;
    track.fader_db = -6.0;
    track.pan = -1.0;
    track.pan_law = PanLaw::Linear;
    track.input_level_db = -12.0;
    must_ok(matrix.upsert_track(track));

    matrix
}

#[test]
fn tap_points_follow_fx_fader_and_pan_correctly() {
    let mut matrix = build_basic_matrix();
    let tid = must_ok(TrackId::new("trk_vocal"));
    let bid = must_ok(BusId::new("bus_reverb"));

    let taps = [
        ("s_prefx", SendTapPoint::PreFx),
        ("s_prefader", SendTapPoint::PreFader),
        ("s_postfader", SendTapPoint::PostFader),
        ("s_postpan", SendTapPoint::PostPan),
    ];

    for (name, tap) in taps {
        let mut send = BusSendConfig::new(must_ok(SendId::new(name)), tid.clone(), bid.clone());
        send.tap_point = tap;
        send.pan_law = PanLaw::Linear;
        send.pan_follow_mode = PanFollowMode::IndependentPan;
        send.pan = 0.0;
        must_ok(matrix.upsert_send(send));
    }

    let e_prefx = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_prefx"))));
    assert!(approx_eq(e_prefx.left_gain_linear, 0.5, 1e-6));
    assert!(approx_eq(e_prefx.right_gain_linear, 0.5, 1e-6));

    let e_prefader = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_prefader"))));
    let fx_lin = db_to_linear(6.0);
    assert!(approx_eq(e_prefader.left_gain_linear, fx_lin * 0.5, 1e-5));
    assert!(approx_eq(e_prefader.right_gain_linear, fx_lin * 0.5, 1e-5));

    let e_postfader = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_postfader"))));
    assert!(approx_eq(e_postfader.left_gain_linear, 0.5, 1e-5));
    assert!(approx_eq(e_postfader.right_gain_linear, 0.5, 1e-5));

    let e_postpan = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_postpan"))));
    assert!(approx_eq(e_postpan.left_gain_linear, 1.0, 1e-5));
    assert!(approx_eq(e_postpan.right_gain_linear, 0.0, 1e-5));
}

#[test]
fn pan_follow_modes_behave_as_specified() {
    let mut matrix = build_basic_matrix();
    let tid = must_ok(TrackId::new("trk_vocal"));
    let bid = must_ok(BusId::new("bus_reverb"));

    let mut follow_send =
        BusSendConfig::new(must_ok(SendId::new("s_follow")), tid.clone(), bid.clone());
    follow_send.tap_point = SendTapPoint::PreFader;
    follow_send.pan_follow_mode = PanFollowMode::FollowTrackPan;
    follow_send.pan = 0.8;
    must_ok(matrix.upsert_send(follow_send));

    let mut indep_send =
        BusSendConfig::new(must_ok(SendId::new("s_indep")), tid.clone(), bid.clone());
    indep_send.tap_point = SendTapPoint::PreFader;
    indep_send.pan_follow_mode = PanFollowMode::IndependentPan;
    indep_send.pan = 0.6;
    must_ok(matrix.upsert_send(indep_send));

    let mut offset_send =
        BusSendConfig::new(must_ok(SendId::new("s_offset")), tid.clone(), bid.clone());
    offset_send.tap_point = SendTapPoint::PreFader;
    offset_send.pan_follow_mode = PanFollowMode::OffsetFromTrackPan;
    offset_send.pan = 1.0;
    must_ok(matrix.upsert_send(offset_send));

    let e_follow = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_follow"))));
    let e_indep = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_indep"))));
    let e_offset = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_offset"))));

    assert!(approx_eq(e_follow.effective_pan, -1.0, 1e-6));
    assert!(approx_eq(e_indep.effective_pan, 0.6, 1e-6));
    assert!(approx_eq(e_offset.effective_pan, 0.0, 1e-6));
}

#[test]
fn polarity_chain_and_double_inversion_cancel() {
    assert_eq!(
        PolarityMode::InvertBoth.combine(PolarityMode::InvertBoth),
        PolarityMode::Normal
    );
    assert_eq!(
        PolarityMode::InvertLeftOnly.combine(PolarityMode::InvertRightOnly),
        PolarityMode::InvertBoth
    );

    let mut matrix = SendMatrixSpec::new();
    let mut bus = BusConfig::new(must_ok(BusId::new("b_main")), "主总线");
    bus.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_bus(bus));

    let mut track = TrackStripConfig::new(must_ok(TrackId::new("t_snare")), "军鼓");
    track.fx_polarity = PolarityMode::InvertLeftOnly;
    track.track_polarity = PolarityMode::InvertBoth;
    track.pan_law = PanLaw::Linear;
    track.input_level_db = 0.0;
    must_ok(matrix.upsert_track(track));

    let mut s_prefx = BusSendConfig::new(
        must_ok(SendId::new("s_prefx")),
        must_ok(TrackId::new("t_snare")),
        must_ok(BusId::new("b_main")),
    );
    s_prefx.tap_point = SendTapPoint::PreFx;
    s_prefx.polarity = PolarityMode::InvertBoth;
    s_prefx.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_send(s_prefx));

    let mut s_post = BusSendConfig::new(
        must_ok(SendId::new("s_post")),
        must_ok(TrackId::new("t_snare")),
        must_ok(BusId::new("b_main")),
    );
    s_post.tap_point = SendTapPoint::PostFader;
    s_post.polarity = PolarityMode::InvertRightOnly;
    s_post.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_send(s_post));

    let e_prefx = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_prefx"))));
    assert_eq!(e_prefx.effective_polarity, PolarityMode::InvertBoth);
    assert!(e_prefx.left_gain_linear < 0.0 && e_prefx.right_gain_linear < 0.0);

    let e_post = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_post"))));
    assert_eq!(e_post.effective_polarity, PolarityMode::Normal);
    assert!(e_post.left_gain_linear > 0.0 && e_post.right_gain_linear > 0.0);
}

#[test]
fn mute_follow_and_solo_safe_rules() {
    let mut matrix = SendMatrixSpec::new();
    let mut bus = BusConfig::new(must_ok(BusId::new("b_fx")), "效果返回");
    bus.solo_behavior = SoloBehavior::SoloSafe;
    bus.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_bus(bus));

    let mut muted_track = TrackStripConfig::new(must_ok(TrackId::new("t_muted")), "静音轨");
    muted_track.muted = true;
    muted_track.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_track(muted_track));

    let mut s_pre_default = BusSendConfig::new(
        must_ok(SendId::new("s_pre_default")),
        must_ok(TrackId::new("t_muted")),
        must_ok(BusId::new("b_fx")),
    );
    s_pre_default.tap_point = SendTapPoint::PreFader;
    s_pre_default.mute_follow_mode = MuteFollowMode::FollowTapPoint;
    must_ok(matrix.upsert_send(s_pre_default));

    let mut s_pre_follow = BusSendConfig::new(
        must_ok(SendId::new("s_pre_follow")),
        must_ok(TrackId::new("t_muted")),
        must_ok(BusId::new("b_fx")),
    );
    s_pre_follow.tap_point = SendTapPoint::PreFader;
    s_pre_follow.mute_follow_mode = MuteFollowMode::AlwaysFollowTrackMute;
    must_ok(matrix.upsert_send(s_pre_follow));

    let mut s_post_ignore = BusSendConfig::new(
        must_ok(SendId::new("s_post_ignore")),
        must_ok(TrackId::new("t_muted")),
        must_ok(BusId::new("b_fx")),
    );
    s_post_ignore.tap_point = SendTapPoint::PostFader;
    s_post_ignore.mute_follow_mode = MuteFollowMode::IgnoreTrackMute;
    must_ok(matrix.upsert_send(s_post_ignore));

    let mut s_post_default = BusSendConfig::new(
        must_ok(SendId::new("s_post_default")),
        must_ok(TrackId::new("t_muted")),
        must_ok(BusId::new("b_fx")),
    );
    s_post_default.tap_point = SendTapPoint::PostFader;
    s_post_default.mute_follow_mode = MuteFollowMode::FollowTapPoint;
    must_ok(matrix.upsert_send(s_post_default));

    assert!(must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_pre_default")))).audibly_active);
    let e_pre_follow = must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_pre_follow"))));
    assert!(!e_pre_follow.audibly_active);
    assert!(e_pre_follow.suppressed_by_track_mute);

    assert!(must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_post_ignore")))).audibly_active);
    assert!(!must_ok(matrix.evaluate_send(&must_ok(SendId::new("s_post_default")))).audibly_active);
}

#[test]
fn parallel_bus_gain_accounting_and_cancellation() {
    let mut matrix = SendMatrixSpec::new();
    let mut bus = BusConfig::new(must_ok(BusId::new("b_par")), "并联压缩总线");
    bus.pan_law = PanLaw::Linear;
    bus.fader_db = 6.0;
    bus.headroom_ceiling_db = -3.0;
    bus.warning_margin_db = 3.0;
    must_ok(matrix.upsert_bus(bus));

    let mut track = TrackStripConfig::new(must_ok(TrackId::new("t_drum")), "鼓组");
    track.input_level_db = 0.0;
    track.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_track(track));

    let mut s_dry = BusSendConfig::new(
        must_ok(SendId::new("s_dry")),
        must_ok(TrackId::new("t_drum")),
        must_ok(BusId::new("b_par")),
    );
    s_dry.pan_law = PanLaw::Linear;
    s_dry.parallel_group = Some("drum_crush".to_string());
    s_dry.sample_delay_offset = 0;
    must_ok(matrix.upsert_send(s_dry));

    let mut s_wet = BusSendConfig::new(
        must_ok(SendId::new("s_wet")),
        must_ok(TrackId::new("t_drum")),
        must_ok(BusId::new("b_par")),
    );
    s_wet.pan_law = PanLaw::Linear;
    s_wet.polarity = PolarityMode::InvertBoth;
    s_wet.parallel_group = Some("drum_crush".to_string());
    s_wet.sample_delay_offset = 16;
    must_ok(matrix.upsert_send(s_wet));

    let acc = must_ok(matrix.evaluate_bus_accounting(&must_ok(BusId::new("b_par"))));
    assert_eq!(acc.active_send_count, 2);
    assert!(acc.cancellation.has_opposite_polarity_pair);
    assert!(acc.cancellation.has_delay_mismatch_risk);
    assert!(approx_eq(acc.cancellation.correlated_left_sum, 0.0, 1e-6));
    assert!(approx_eq(acc.coherent_peak_left_linear, 1.0, 1e-6));
    assert_eq!(acc.severity, HeadroomSeverity::ClipRisk);
    assert!(acc.recommended_trim_db < 0.0);

    let grp = must_ok(matrix.evaluate_parallel_group("drum_crush"));
    assert!(grp.has_polarity_conflict);
    assert!(grp.has_delay_mismatch_risk);
}

#[test]
fn stereo_frame_processing_and_correlated_pair_gain() {
    let mut matrix = SendMatrixSpec::new();
    let mut bus = BusConfig::new(must_ok(BusId::new("b_sum")), "汇总总线");
    bus.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_bus(bus));

    let mut t1 = TrackStripConfig::new(must_ok(TrackId::new("t1")), "轨1");
    t1.input_level_db = 0.0;
    t1.pan_law = PanLaw::Linear;
    must_ok(matrix.upsert_track(t1));

    let mut s1 = BusSendConfig::new(
        must_ok(SendId::new("s1")),
        must_ok(TrackId::new("t1")),
        must_ok(BusId::new("b_sum")),
    );
    s1.pan_law = PanLaw::Linear;
    s1.polarity = PolarityMode::InvertBoth;
    must_ok(matrix.upsert_send(s1));

    let mut inputs = BTreeMap::new();
    inputs.insert(must_ok(TrackId::new("t1")), StereoFrame::new(0.8, -0.4));
    let out = must_ok(matrix.process_stereo_frame(&inputs));
    let sum = match out.get(&must_ok(BusId::new("b_sum"))) {
        Some(value) => *value,
        None => {
            assert!(false, "缺失总线输出");
            return;
        }
    };
    assert!(approx_eq(sum.left, -0.2, 1e-6));
    assert!(approx_eq(sum.right, 0.1, 1e-6));

    let coh = must_ok(correlated_pair_gain_db(
        0.0,
        0.0,
        SummingCorrelation::Coherent,
    ));
    let unc = must_ok(correlated_pair_gain_db(
        0.0,
        0.0,
        SummingCorrelation::Uncorrelated,
    ));
    let opp = must_ok(correlated_pair_gain_db(
        0.0,
        0.0,
        SummingCorrelation::WorstCaseOutOfPhase,
    ));
    assert!(approx_eq(coh, 6.0206, 1e-3));
    assert!(approx_eq(unc, 3.0103, 1e-3));
    assert!(opp.is_infinite() && opp.is_sign_negative());
    assert!(approx_eq(linear_to_db(db_to_linear(-9.5)), -9.5, 1e-6));
}

#[test]
fn validation_detects_cycles_limits_and_chinese_errors() {
    let mut matrix = must_ok(SendMatrixSpec::with_limits(1, 2));
    let mut bus_a = BusConfig::new(must_ok(BusId::new("a")), "A");
    bus_a.parent_bus = Some(must_ok(BusId::new("b")));
    let mut bus_b = BusConfig::new(must_ok(BusId::new("b")), "B");
    bus_b.parent_bus = Some(must_ok(BusId::new("a")));
    must_ok(matrix.upsert_bus(bus_a));
    must_ok(matrix.upsert_bus(bus_b));

    let err = match matrix.validate() {
        Err(e) => e,
        Ok(()) => {
            assert!(false, "应检测到环路");
            return;
        }
    };
    assert!(matches!(err, SendSpecError::FeedbackCycleDetected { .. }));
    assert!(err.to_string().contains("反馈环路"));

    let empty_err = match TrackId::new("   ") {
        Err(e) => e,
        Ok(_) => {
            assert!(false, "空标识应报错");
            return;
        }
    };
    assert!(empty_err.to_string().contains("不能为空"));

    let fp1 = matrix.fingerprint_fnv1a();
    let fp2 = matrix.fingerprint_fnv1a();
    assert_eq!(fp1, fp2);
}
