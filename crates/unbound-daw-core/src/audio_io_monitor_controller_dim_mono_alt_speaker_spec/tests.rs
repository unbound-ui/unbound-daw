use super::*;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn demo_controller() -> ControlRoomMonitorControllerSpec {
    ControlRoomMonitorControllerSpec::with_studio_defaults("cr_main", "一号控制室监听", 48_000)
        .unwrap_or_else(|_| ControlRoomMonitorControllerSpec::new("fb", "备用", 48_000))
}

#[test]
fn enum_metadata_covers_all_variants() {
    for layout in SpeakerLayout::all() {
        assert!(!layout.code().is_empty());
        assert!(!layout.label_zh().is_empty());
        assert_eq!(
            layout.has_lfe(),
            layout.required_channels().contains(&SpeakerChannel::Lfe)
        );
    }
    for role in SpeakerRole::all() {
        assert!(!role.label_zh().is_empty());
        let alt = matches!(
            role,
            SpeakerRole::AltA | SpeakerRole::AltB | SpeakerRole::SmallReference
        );
        assert_eq!(role.is_alt(), alt);
    }
    for ch in SpeakerChannel::all() {
        assert!(!ch.code().is_empty());
        assert!(!ch.label_zh().is_empty());
        assert!(!(ch.is_left_side() && ch.is_right_side()));
        if ch.is_lfe() {
            assert!(!ch.is_left_side() && !ch.is_right_side());
        }
    }
    for src in MonitorInputSource::all() {
        assert!(!src.label_zh().is_empty());
    }
    for dm in DownmixMode::all() {
        assert!(!dm.label_zh().is_empty());
        let _ = dm.is_mono_fold();
    }
    for sm in SoloMuteMode::all() {
        assert!(!sm.label_zh().is_empty());
        assert_eq!(
            sm.is_muted(),
            matches!(sm, SoloMuteMode::Cut | SoloMuteMode::SafeLocked)
        );
    }
    for cs in CalibrationStandard::all() {
        assert!(!cs.label_zh().is_empty());
        assert!(cs.target_spl_db() >= 70.0);
        assert!(cs.pink_noise_dbfs() <= -10.0);
    }
    for shape in SwitchingFadeShape::all() {
        assert!(!shape.label_zh().is_empty());
    }
    for lvl in OutputProtectionLevel::all() {
        assert!(!lvl.label_zh().is_empty());
    }
    for sev in MonitorAuditSeverity::all() {
        assert!(!sev.label_zh().is_empty());
    }
}

#[test]
fn numeric_helpers_and_crossfade_math() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-12));
    assert!(approx_eq(db_to_linear(-6.0205999), 0.5, 1e-6));
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    assert_eq!(db_to_linear(-140.0), 0.0);
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1e-12));
    assert!(approx_eq(linear_to_db(2.0), 6.0205999, 1e-5));
    assert_eq!(linear_to_db(0.0), SILENCE_DB_FLOOR);
    assert_eq!(linear_to_db(-0.5), SILENCE_DB_FLOOR);

    for shape in SwitchingFadeShape::all() {
        let (a0, b0) = evaluate_crossfade(0.0, *shape);
        let (a1, b1) = evaluate_crossfade(1.0, *shape);
        assert!(approx_eq(a0, 1.0, 1e-9) && approx_eq(b0, 0.0, 1e-9));
        assert!(approx_eq(a1, 0.0, 1e-9) && approx_eq(b1, 1.0, 1e-9));
        assert_eq!(evaluate_crossfade(f64::NAN, *shape), (1.0, 0.0));
    }
    let (ma, mb) = evaluate_crossfade(0.5, SwitchingFadeShape::EqualPower);
    assert!(approx_eq(ma * ma + mb * mb, 1.0, 1e-9));

    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert_eq!(ms_to_samples(-2.0, 48_000), 0);
    assert_eq!(ms_to_samples(10.0, 0), 0);
    assert!(approx_eq(
        meters_to_ms(3.43, DEFAULT_SPEED_OF_SOUND_MPS),
        10.0,
        1e-9
    ));
    assert_eq!(meters_to_ms(-1.0, 343.0), 0.0);
    assert_eq!(meters_to_ms(1.0, 0.0), 0.0);
}

#[test]
fn error_messages_and_validators() {
    let errs = vec![
        MonitorControllerError::InvalidValue {
            field: "主音量".to_owned(),
            detail: "超界".to_owned(),
        },
        MonitorControllerError::DuplicateId {
            entity: "音箱组".to_owned(),
            id: "main".to_owned(),
        },
        MonitorControllerError::NotFound {
            entity: "音箱组".to_owned(),
            id: "x".to_owned(),
        },
        MonitorControllerError::LimitExceeded {
            entity: "快照".to_owned(),
            max: 64,
            actual: 65,
        },
        MonitorControllerError::SafetyViolation {
            detail: "安全拦截".to_owned(),
        },
        MonitorControllerError::StateConflict {
            detail: "状态冲突".to_owned(),
        },
        MonitorControllerError::EmptyCollection {
            entity: "音箱组列表".to_owned(),
        },
    ];
    for e in errs {
        let s = e.to_string();
        assert!(s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(validate_id("音箱组", "main_1-a.b").is_ok());
    assert!(validate_id("音箱组", "  ").is_err());
    assert!(validate_id("音箱组", "中文ID").is_err());
    assert!(validate_id("音箱组", &"a".repeat(65)).is_err());
    assert!(validate_range("增益", 0.0, -10.0, 10.0).is_ok());
    assert!(validate_range("增益", f64::INFINITY, -10.0, 10.0).is_err());
    assert!(validate_range("增益", 12.0, -10.0, 10.0).is_err());
}

#[test]
fn trim_calibration_and_speaker_profile() {
    let mut t = ChannelTrimOffset {
        gain_db: -6.0,
        delay_ms: 2.0,
        polarity_inverted: true,
        muted: false,
        distance_m: 1.5,
    };
    assert!(t.validate(SpeakerChannel::L).is_ok());
    assert!(t.linear_gain() < 0.0);
    t.muted = true;
    assert_eq!(t.linear_gain(), 0.0);

    let mut spk = SpeakerSetProfile::new(
        "surr",
        "环绕组",
        SpeakerRole::Main,
        SpeakerLayout::Surround51,
        8,
    );
    assert!(spk.validate().is_ok());
    assert!(
        spk.set_channel_trim(SpeakerChannel::Lrs, ChannelTrimOffset::default())
            .is_err()
    );
    let mut l_trim = ChannelTrimOffset::default();
    l_trim.delay_ms = 1.0;
    let mut r_trim = ChannelTrimOffset::default();
    r_trim.delay_ms = 4.0;
    assert!(spk.set_channel_trim(SpeakerChannel::L, l_trim).is_ok());
    assert!(spk.set_channel_trim(SpeakerChannel::R, r_trim).is_ok());
    assert!(approx_eq(spk.max_channel_delay_ms(), 4.0, 1e-9));
    let deltas = spk.alignment_deltas_ms();
    assert!(approx_eq(deltas[&SpeakerChannel::L], 3.0, 1e-9));
    assert!(approx_eq(deltas[&SpeakerChannel::R], 0.0, 1e-9));

    spk.calibration.target_spl_db = 79.0;
    spk.calibration.measured_spl_db = 81.0;
    assert!(approx_eq(spk.calibration.spl_error_db(), 2.0, 1e-9));
    assert!(approx_eq(
        spk.calibration.recommended_compensation_db(),
        -2.0,
        1e-9
    ));
    assert!(spk.calibration.is_within_tolerance(2.0));
    assert!(!spk.calibration.is_within_tolerance(1.0));
    assert!(approx_eq(spk.calibration.snr_margin_db(), 55.0, 1e-9));
}

#[test]
fn dim_volume_law_and_downmix_coeffs() {
    let mut dim = DimSpec::default();
    assert!(dim.validate().is_ok());
    assert_eq!(dim.linear_multiplier(), 1.0);
    dim.enabled = true;
    assert!(approx_eq(
        dim.linear_multiplier(),
        db_to_linear(-18.0),
        1e-9
    ));

    let law = VolumeLawSpec::default();
    assert!(law.validate().is_ok());
    let n = law.db_to_normalized(-24.0);
    assert!(approx_eq(law.normalized_to_db(n), -24.0, 1e-6));
    assert!(approx_eq(law.step_db(-20.0, 2, false), -18.0, 1e-9));
    assert!(approx_eq(law.step_db(-20.0, 2, true), -19.5, 1e-9));
    assert!(law.is_muted_db(-90.0));
    assert!(!law.is_muted_db(-20.0));

    let st = DownmixCoefficients::from_mode(DownmixMode::StereoDirect, -3.0, false);
    assert_eq!(st.apply_stereo_frame(0.8, -0.4), (0.8, -0.4));
    assert!(approx_eq(st.energy_norm(), 1.0, 1e-9));
    let sw = DownmixCoefficients::from_mode(DownmixMode::StereoDirect, -3.0, true);
    assert_eq!(sw.apply_stereo_frame(0.8, -0.4), (-0.4, 0.8));
    let mn = DownmixCoefficients::from_mode(DownmixMode::MonoSum, -6.0, false);
    let (ml, mr) = mn.apply_stereo_frame(1.0, 1.0);
    assert!(approx_eq(ml, mr, 1e-9) && approx_eq(ml, 1.0, 1e-2));
    let sd = DownmixCoefficients::from_mode(DownmixMode::SideOnly, -6.0, false);
    assert!(approx_eq(sd.apply_stereo_frame(0.5, 0.5).0, 0.0, 1e-9));
    let lo = DownmixCoefficients::from_mode(DownmixMode::MonoLeftOnly, -3.0, false);
    assert_eq!(lo.apply_stereo_frame(0.7, -0.2), (0.7, 0.7));
    let ro = DownmixCoefficients::from_mode(DownmixMode::MonoRightOnly, -3.0, false);
    assert_eq!(ro.apply_stereo_frame(0.7, -0.2), (-0.2, -0.2));
    let il = DownmixCoefficients::from_mode(DownmixMode::PolarityInvertLeft, -3.0, false);
    assert_eq!(il.apply_stereo_frame(0.5, 0.5), (-0.5, 0.5));
    let ir = DownmixCoefficients::from_mode(DownmixMode::PolarityInvertRight, -3.0, false);
    assert_eq!(ir.apply_stereo_frame(0.5, 0.5), (0.5, -0.5));
}

#[test]
fn controller_switching_dim_cut_mono_and_talkback() {
    let mut c = demo_controller();
    assert!(c.validate().is_ok());
    assert_eq!(c.active_speaker_id, "main");
    let tr = c.switch_speaker("nearfield");
    assert!(tr.is_ok());
    assert_eq!(c.active_speaker_id, "nearfield");
    assert_eq!(c.previous_speaker_id.as_deref(), Some("main"));
    assert!(c.toggle_alt_speaker().is_ok());
    assert_eq!(c.active_speaker_id, "main");

    assert!(c.toggle_dim());
    assert_eq!(c.mute_mode, SoloMuteMode::Dimmed);
    assert!(approx_eq(c.effective_dim_db(), -18.0, 1e-9));
    c.talkback_active = true;
    assert!(approx_eq(c.effective_dim_db(), -20.0, 1e-9));
    c.talkback_active = false;

    assert!(c.toggle_cut());
    let plan = c.resolve_gain_plan();
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.mute_applied);
        assert!(
            p.channels
                .values()
                .all(|ch| ch.muted && ch.linear_gain == 0.0)
        );
    }
    assert!(!c.toggle_cut());
    assert!(!c.toggle_dim());
    assert!(c.toggle_mono());
    assert_eq!(c.downmix_mode, DownmixMode::MonoSum);
    assert!(!c.toggle_mono());
    assert_eq!(c.downmix_mode, DownmixMode::StereoDirect);
}

#[test]
fn protection_calibration_alignment_and_snapshots() {
    let mut c = demo_controller();
    c.protection_level = OutputProtectionLevel::Strict;
    assert!(c.set_master_volume_db(3.0).is_err());

    let comp = c.calibrate_speaker_spl("nearfield", 77.5, Some(1_700_000_000));
    assert!(comp.is_ok());
    assert!(approx_eq(comp.unwrap_or(0.0), -3.5, 1e-9));
    assert!(c.auto_match_all_speakers(79.0).is_ok());

    if let Some(m) = c.speakers.get_mut("main") {
        if let Some(l) = m.channel_trims.get_mut(&SpeakerChannel::L) {
            l.distance_m = 2.0;
        }
        if let Some(r) = m.channel_trims.get_mut(&SpeakerChannel::R) {
            r.distance_m = 3.0;
        }
    }
    let aligned = c.align_delays_by_distance("main", 343.0);
    assert!(aligned.is_ok());
    if let Ok(d) = aligned {
        assert!(d[&SpeakerChannel::L] > 2.5);
        assert!(approx_eq(d[&SpeakerChannel::R], 0.0, 1e-9));
    }

    assert!(c.capture_snapshot("ref1", "参考态").is_ok());
    assert!(c.capture_snapshot("ref1", "重复").is_err());
    c.switch_speaker("nearfield").ok();
    c.toggle_dim();
    assert!(c.apply_snapshot("ref1").is_ok());
    assert_eq!(c.active_speaker_id, "main");
    assert!(!c.dim.enabled);
    assert!(c.remove_speaker("main").is_err());
    assert!(c.remove_speaker("alt_cube").is_ok());

    let rep = c.audit();
    assert!(rep.valid);
    assert_eq!(rep.critical_count, 0);
    assert!(c.summary_zh().contains("控制室监听控制器"));
}

#[test]
fn routing_restrictions_and_strict_switch_attenuation() {
    let mut c = demo_controller();
    let mut ext = MonitorInputSpec::new("ext", "外部专线", MonitorInputSource::ExternalLine, 8);
    ext.allowed_speakers.insert("main".to_owned());
    assert!(c.add_input(ext).is_ok());
    assert!(c.select_input("ext").is_ok());
    assert!(c.switch_speaker("nearfield").is_err());

    c.select_input("main_mix").ok();
    c.protection_level = OutputProtectionLevel::Strict;
    c.max_switch_delta_spl_db = 1.0;
    if let Some(nf) = c.speakers.get_mut("nearfield") {
        nf.calibration.measured_spl_db = 88.0;
        nf.calibration.trim_offset_db = 0.0;
        nf.calibration.auto_level_match = false;
    }
    let res = c.switch_speaker("nearfield");
    assert!(res.is_ok());
    if let Ok(t) = res {
        assert!(t.requires_safety_attenuation);
        assert!(t.recommended_temp_dim_db < 0.0);
    }
    assert!(c.dim.enabled);
    assert_eq!(c.mute_mode, SoloMuteMode::Dimmed);
}

#[test]
fn surround_71_sub_bypass_solo_mute_and_polarity_propagation() {
    let mut c = demo_controller();
    let mut surr71 = SpeakerSetProfile::new(
        "s71",
        "7.1 环绕阵列",
        SpeakerRole::Midfield,
        SpeakerLayout::Surround71,
        16,
    );
    surr71.sub_trim_db = -3.0;
    surr71.sub_delay_ms = 5.0;
    assert!(c.add_speaker(surr71).is_ok());
    assert!(c.switch_speaker("s71").is_ok());

    c.sub_bypass = true;
    c.downmix_mode = DownmixMode::PolarityInvertLeft;
    let plan = c.resolve_gain_plan();
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.channels.len(), 8);
        assert!(p.channels[&SpeakerChannel::Lfe].muted);
        assert!(p.channels[&SpeakerChannel::L].polarity_inverted);
        assert!(p.channels[&SpeakerChannel::Ls].polarity_inverted);
        assert!(!p.channels[&SpeakerChannel::R].polarity_inverted);
        assert_eq!(p.channels[&SpeakerChannel::Lfe].delay_samples, 240);
    }

    c.sub_bypass = false;
    c.solo_channels.insert(SpeakerChannel::C);
    c.muted_channels.insert(SpeakerChannel::L);
    let plan2 = c.resolve_gain_plan();
    assert!(plan2.is_ok());
    if let Ok(p) = plan2 {
        assert!(!p.channels[&SpeakerChannel::C].muted);
        assert!(p.channels[&SpeakerChannel::L].muted);
        assert!(p.channels[&SpeakerChannel::R].muted);
        assert!(p.channels[&SpeakerChannel::Lfe].muted);
    }
}

#[test]
fn talkback_main_mute_and_lfe_dim_preservation() {
    let mut c = demo_controller();
    c.talkback_mute_main = true;
    c.talkback_active = true;
    let plan = c.resolve_gain_plan();
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert!(p.mute_applied);
        assert!(p.channels.values().all(|ch| ch.muted));
    }

    c.talkback_mute_main = false;
    c.talkback_active = false;
    c.dim.preserve_lfe_dim = false;
    c.toggle_dim();
    let plan_no_lfe_dim = c.resolve_gain_plan();
    assert!(plan_no_lfe_dim.is_ok());
    if let Ok(p) = plan_no_lfe_dim {
        let left_db = p.channels[&SpeakerChannel::L].gain_db;
        let lfe_db = p.channels[&SpeakerChannel::Lfe].gain_db;
        assert!(approx_eq(lfe_db - left_db, 18.0, 1e-6));
    }
}

#[test]
fn validation_failures_cover_controller_boundaries() {
    let mut c = demo_controller();
    c.sample_rate_hz = 22_050;
    assert!(c.validate().is_err());
    c.sample_rate_hz = 48_000;

    c.name = "   ".to_owned();
    assert!(c.validate().is_err());
    c.name = "正常控制室".to_owned();

    c.mono_sum_law_db = -12.0;
    assert!(c.validate().is_err());
    c.mono_sum_law_db = -3.0;

    c.talkback_dim_override_db = Some(-1.0);
    assert!(c.validate().is_err());
    c.talkback_dim_override_db = Some(-20.0);

    c.active_speaker_id = "missing_spk".to_owned();
    assert!(c.validate().is_err());
    c.active_speaker_id = "main".to_owned();

    c.active_input_id = "missing_inp".to_owned();
    assert!(c.validate().is_err());
    c.active_input_id = "main_mix".to_owned();
    assert!(c.validate().is_ok());
}

#[test]
fn snapshot_full_state_roundtrip_and_missing_error() {
    let mut c = demo_controller();
    c.mono_sum_law_db = -4.5;
    c.stereo_swap = true;
    c.sub_bypass = true;
    c.solo_channels.insert(SpeakerChannel::L);
    c.muted_channels.insert(SpeakerChannel::R);
    c.downmix_mode = DownmixMode::SideOnly;
    c.set_master_volume_db(-16.0).ok();
    c.toggle_dim();
    assert!(c.capture_snapshot("full_state", "完整状态快照").is_ok());

    c.mono_sum_law_db = -3.0;
    c.stereo_swap = false;
    c.sub_bypass = false;
    c.solo_channels.clear();
    c.muted_channels.clear();
    c.downmix_mode = DownmixMode::StereoDirect;
    c.toggle_dim();

    assert!(c.apply_snapshot("unknown_snap").is_err());
    assert!(c.apply_snapshot("full_state").is_ok());
    assert!(approx_eq(c.mono_sum_law_db, -4.5, 1e-9));
    assert!(c.stereo_swap);
    assert!(c.sub_bypass);
    assert!(c.solo_channels.contains(&SpeakerChannel::L));
    assert!(c.muted_channels.contains(&SpeakerChannel::R));
    assert_eq!(c.downmix_mode, DownmixMode::SideOnly);
    assert!(c.dim.enabled);
}

#[test]
fn audit_reports_low_snr_level_mismatch_and_invalid_state() {
    let mut c = demo_controller();
    if let Some(m) = c.speakers.get_mut("main") {
        m.calibration.ambient_noise_dba = 50.0;
    }
    if let Some(nf) = c.speakers.get_mut("nearfield") {
        nf.calibration.measured_spl_db = 84.0;
        nf.calibration.trim_offset_db = 0.0;
        nf.calibration.auto_level_match = false;
    }
    let rep = c.audit();
    assert!(rep.valid);
    assert!(rep.warning_count >= 2);
    assert!(rep.info_count >= 1);
    assert!(rep.findings.iter().any(|f| f.code == "LOW_ROOM_SNR"));
    assert!(
        rep.findings
            .iter()
            .any(|f| f.code == "SPEAKER_LEVEL_MISMATCH")
    );
    assert!(
        rep.findings
            .iter()
            .any(|f| f.code == "CALIBRATION_UNVERIFIED")
    );

    c.inputs.clear();
    let bad_rep = c.audit();
    assert!(!bad_rep.valid);
    assert_eq!(bad_rep.critical_count, 1);
}

#[test]
fn alt_speaker_fallback_and_event_seq_monotonicity() {
    let mut c = demo_controller();
    let seq0 = c.event_seq;
    c.previous_speaker_id = None;
    let res = c.toggle_alt_speaker();
    assert!(res.is_ok());
    assert_eq!(c.active_speaker_id, "alt_cube");
    assert!(c.event_seq > seq0);

    let seq1 = c.event_seq;
    assert!(c.toggle_alt_speaker().is_ok());
    assert_eq!(c.active_speaker_id, "main");
    assert!(c.event_seq > seq1);

    let mut disabled = SpeakerSetProfile::new(
        "off_spk",
        "禁用音箱",
        SpeakerRole::AltB,
        SpeakerLayout::Stereo,
        12,
    );
    disabled.enabled = false;
    assert!(c.add_speaker(disabled).is_ok());
    assert!(c.switch_speaker("off_spk").is_err());

    let mut disabled_inp =
        MonitorInputSpec::new("off_inp", "禁用输入", MonitorInputSource::Loopback, 10);
    disabled_inp.enabled = false;
    assert!(c.add_input(disabled_inp).is_ok());
    assert!(c.select_input("off_inp").is_err());
}
