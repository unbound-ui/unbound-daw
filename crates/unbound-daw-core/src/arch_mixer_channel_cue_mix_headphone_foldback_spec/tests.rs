use super::{
    ChannelId, CueBusId, CueBusSpec, CueMixMatrix, CueSendError, CueSendSpec, FaderFollowMode,
    FoldbackTapPoint, HeadphoneChannelMode, MainChannelState, apply_output_mode,
    apply_safety_limiter, blend_dry_wet, db_to_linear, equal_power_pan_gains, resolve_cue_send,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn sample_main_channel(channel_id: u32, fader_db: f64, pan: f64) -> MainChannelState {
    MainChannelState {
        channel_id: ChannelId(channel_id),
        fader_db,
        pan,
        muted: false,
        soloed: false,
        dry_sample_l: 0.5,
        dry_sample_r: 0.5,
        wet_sample_l: 1.0,
        wet_sample_r: 0.2,
    }
}

#[test]
fn test_equal_power_pan_law() {
    let center = equal_power_pan_gains(0.0);
    assert!(center.is_ok());
    let (cl, cr) = match center {
        Ok(pair) => pair,
        Err(_) => (0.0, 0.0),
    };
    assert!(approx_eq(cl, cr, 1e-9));
    assert!(approx_eq(cl * cl + cr * cr, 1.0, 1e-9));

    let hard_left = equal_power_pan_gains(-1.0);
    assert!(hard_left.is_ok());
    let (ll, lr) = match hard_left {
        Ok(pair) => pair,
        Err(_) => (0.0, 0.0),
    };
    assert!(approx_eq(ll, 1.0, 1e-9));
    assert!(approx_eq(lr, 0.0, 1e-9));

    let hard_right = equal_power_pan_gains(1.0);
    assert!(hard_right.is_ok());
    let (rl, rr) = match hard_right {
        Ok(pair) => pair,
        Err(_) => (0.0, 0.0),
    };
    assert!(approx_eq(rl, 0.0, 1e-9));
    assert!(approx_eq(rr, 1.0, 1e-9));
}

#[test]
fn test_dry_wet_blend_and_validation() {
    let dry = blend_dry_wet(0.4, 0.8, 0.0);
    assert!(matches!(dry, Ok(v) if approx_eq(v, 0.4, 1e-9)));
    let wet = blend_dry_wet(0.4, 0.8, 1.0);
    assert!(matches!(wet, Ok(v) if approx_eq(v, 0.8, 1e-9)));
    let mid = blend_dry_wet(0.4, 0.8, 0.25);
    assert!(matches!(mid, Ok(v) if approx_eq(v, 0.5, 1e-9)));

    let invalid = blend_dry_wet(0.4, 0.8, 1.2);
    assert!(matches!(
        invalid,
        Err(CueSendError::InvalidDryWetMix { .. })
    ));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("干湿比例"));
    }
}

#[test]
fn test_bus_registration_and_chinese_errors() {
    let mut matrix = CueMixMatrix::new();
    let bad_bus = CueBusSpec::new(CueBusId(1), "   ".to_string());
    assert!(matches!(bad_bus, Err(CueSendError::EmptyBusName)));
    if let Err(err) = bad_bus {
        assert!(err.to_string().contains("不能为空"));
    }

    let bus_ok = CueBusSpec::new(CueBusId(1), "主唱耳机".to_string());
    assert!(bus_ok.is_ok());
    let bus = match bus_ok {
        Ok(b) => b,
        Err(_) => return,
    };
    assert!(matrix.register_bus(bus.clone()).is_ok());
    let dup = matrix.register_bus(bus);
    assert!(matches!(dup, Err(CueSendError::DuplicateBus { .. })));
    if let Err(err) = dup {
        assert!(err.to_string().contains("禁止重复注册"));
    }

    let send_ok = CueSendSpec::new(-6.0, -0.5, 0.3);
    assert!(send_ok.is_ok());
    let send = match send_ok {
        Ok(s) => s,
        Err(_) => return,
    };
    let missing_bus = matrix.upsert_send(CueBusId(99), ChannelId(1), send);
    assert!(matches!(missing_bus, Err(CueSendError::BusNotFound { .. })));
}

#[test]
fn test_fader_follow_modes_and_tap_points() {
    let bus_res = CueBusSpec::new(CueBusId(1), "鼓手耳机".to_string());
    assert!(bus_res.is_ok());
    let bus = match bus_res {
        Ok(b) => b,
        Err(_) => return,
    };
    let mut main_ch = sample_main_channel(10, -6.0, 0.8);
    main_ch.muted = true;

    let send_ind_res = CueSendSpec::new(0.0, -0.4, 0.5);
    assert!(send_ind_res.is_ok());
    let mut send = match send_ind_res {
        Ok(s) => s,
        Err(_) => return,
    };
    send.follow_mode = FaderFollowMode::Independent;
    send.tap_point = FoldbackTapPoint::PreFaderPostEq;

    let r_ind = resolve_cue_send(&bus, &send, &main_ch, false);
    assert!(r_ind.is_ok());
    if let Ok(resolved) = r_ind {
        assert!(resolved.is_audible);
        assert!(approx_eq(resolved.effective_gain_db, 0.0, 1e-9));
        assert!(approx_eq(resolved.effective_pan, -0.4, 1e-9));
    }

    send.follow_mode = FaderFollowMode::FullFollow;
    let r_full = resolve_cue_send(&bus, &send, &main_ch, false);
    assert!(r_full.is_ok());
    if let Ok(resolved) = r_full {
        assert!(!resolved.is_audible);
        assert!(approx_eq(resolved.effective_gain_db, -6.0, 1e-9));
        assert!(approx_eq(resolved.effective_pan, 0.8, 1e-9));
    }

    main_ch.muted = false;
    send.follow_mode = FaderFollowMode::Independent;
    send.tap_point = FoldbackTapPoint::PostPan;
    let r_post_pan = resolve_cue_send(&bus, &send, &main_ch, false);
    assert!(r_post_pan.is_ok());
    if let Ok(resolved) = r_post_pan {
        assert!(resolved.is_audible);
        assert!(approx_eq(resolved.effective_gain_db, -6.0, 1e-9));
        assert!(approx_eq(resolved.effective_pan, 0.8, 1e-9));
    }
}

#[test]
fn test_mix_bus_frame_solo_talkback_and_limiter() {
    let mut matrix = CueMixMatrix::new();
    let bus_res = CueBusSpec::new(CueBusId(1), "吉他手耳机".to_string());
    assert!(bus_res.is_ok());
    let mut bus = match bus_res {
        Ok(b) => b,
        Err(_) => return,
    };
    bus.limiter_ceiling_db = -6.0;
    bus.talkback_active = true;
    bus.talkback_duck_db = -12.0;
    assert!(matrix.register_bus(bus).is_ok());

    let ch1 = sample_main_channel(1, 0.0, 0.0);
    let ch2 = sample_main_channel(2, 0.0, 0.0);

    let s1_res = CueSendSpec::new(6.0, -1.0, 0.0);
    let s2_res = CueSendSpec::new(6.0, 1.0, 1.0);
    assert!(s1_res.is_ok());
    assert!(s2_res.is_ok());
    let mut s1 = match s1_res {
        Ok(s) => s,
        Err(_) => return,
    };
    let s2 = match s2_res {
        Ok(s) => s,
        Err(_) => return,
    };
    s1.soloed = true;
    assert!(matrix.upsert_send(CueBusId(1), ChannelId(1), s1).is_ok());
    assert!(matrix.upsert_send(CueBusId(1), ChannelId(2), s2).is_ok());

    let frame = matrix.mix_bus_frame(CueBusId(1), &[ch1, ch2]);
    assert!(frame.is_ok());
    if let Ok(out) = frame {
        assert_eq!(out.active_send_count, 1);
        assert!(out.left > 0.0);
        assert!(approx_eq(out.right, 0.0, 1e-9));
        assert!(!out.limiter_engaged);
    }

    if let Ok(b) = matrix.bus_mut(CueBusId(1)) {
        b.talkback_active = false;
    }
    let loud_frame = matrix.mix_bus_frame(CueBusId(1), &[sample_main_channel(1, 0.0, 0.0)]);
    assert!(loud_frame.is_ok());
    if let Ok(out) = loud_frame {
        assert!(out.limiter_engaged);
        assert!(approx_eq(out.peak_linear, db_to_linear(-6.0), 1e-6));
    }
}

#[test]
fn test_output_modes_and_copy_main_to_cue() {
    assert_eq!(
        apply_output_mode(0.2, 0.8, HeadphoneChannelMode::Stereo),
        (0.2, 0.8)
    );
    assert_eq!(
        apply_output_mode(0.2, 0.8, HeadphoneChannelMode::MonoSum),
        (0.5, 0.5)
    );
    assert_eq!(
        apply_output_mode(0.2, 0.8, HeadphoneChannelMode::LeftOnly),
        (0.2, 0.2)
    );
    assert_eq!(
        apply_output_mode(0.2, 0.8, HeadphoneChannelMode::RightOnly),
        (0.8, 0.8)
    );
    assert_eq!(
        apply_output_mode(0.2, 0.8, HeadphoneChannelMode::SwapStereo),
        (0.8, 0.2)
    );

    let (ll, lr, engaged) = apply_safety_limiter(2.0, -1.0, 0.5);
    assert!(engaged);
    assert!(approx_eq(ll, 0.5, 1e-9));
    assert!(approx_eq(lr, -0.25, 1e-9));

    let mut matrix = CueMixMatrix::new();
    let bus_res = CueBusSpec::new(CueBusId(2), "键盘手耳机".to_string());
    assert!(bus_res.is_ok());
    let bus = match bus_res {
        Ok(b) => b,
        Err(_) => return,
    };
    assert!(matrix.register_bus(bus).is_ok());

    let channels = [
        sample_main_channel(101, -3.0, -0.25),
        sample_main_channel(102, 0.0, 0.5),
    ];
    let copied = matrix.copy_main_to_cue(CueBusId(2), &channels, 0.4, FaderFollowMode::FollowPan);
    assert!(matches!(copied, Ok(2)));
    assert_eq!(matrix.sends_for_bus(CueBusId(2)).len(), 2);
    assert!(matrix.validate_all().is_ok());

    assert!(matrix.reset_bus_sends(CueBusId(2)).is_ok());
    assert_eq!(matrix.sends_for_bus(CueBusId(2)).len(), 0);
}
