use super::*;

fn setup_matrix() -> Result<HeadphoneCueMatrix, CueMatrixError> {
    let mut matrix = HeadphoneCueMatrix::new(48_000)?;
    let mut vocal = ChannelStrip::new("ch_vox", "主唱", ChannelRole::Vocals)?;
    vocal.set_fader_db(-3.0)?;
    vocal.set_pan(-0.2)?;
    let mut guitar = ChannelStrip::new("ch_gtr", "木吉他", ChannelRole::Instrument)?;
    guitar.set_fader_db(-6.0)?;
    guitar.set_pan(0.6)?;
    let click = ChannelStrip::new("ch_click", "节拍器", ChannelRole::ClickGuide)?;
    let talkback = ChannelStrip::new("ch_tb", "对讲", ChannelRole::Talkback)?;
    matrix.add_channel(vocal)?;
    matrix.add_channel(guitar)?;
    matrix.add_channel(click)?;
    matrix.add_channel(talkback)?;
    matrix.add_cue_bus(CueBusConfig::new("cue_1", "主唱耳机", "艺人甲")?)?;
    matrix.add_cue_bus(CueBusConfig::new("cue_2", "吉他耳机", "艺人乙")?)?;
    Ok(matrix)
}

#[test]
fn invalid_sample_rate_rejected() {
    let err = HeadphoneCueMatrix::new(1_000);
    assert!(matches!(err, Err(CueMatrixError::InvalidSampleRate { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }
}

#[test]
fn duplicate_bus_and_channel_rejected() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    let dup_bus = matrix.add_cue_bus(CueBusConfig::new("cue_1", "重复母线", "艺人丙")?);
    assert!(matches!(dup_bus, Err(CueMatrixError::DuplicateBus { .. })));
    let dup_ch = matrix.add_channel(ChannelStrip::new(
        "ch_vox",
        "重复人声",
        ChannelRole::Vocals,
    )?);
    assert!(matches!(
        dup_ch,
        Err(CueMatrixError::DuplicateChannel { .. })
    ));
    Ok(())
}

#[test]
fn pre_fader_and_post_fader_override_independent_per_bus() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    let pre = CueSendOverride::new(
        TapPoint::PreFader,
        -2.0,
        Some(-0.8),
        false,
        false,
        true,
        None,
    )?;
    let post = CueSendOverride::new(
        TapPoint::PostFader,
        0.0,
        Some(0.75),
        true,
        true,
        false,
        None,
    )?;
    matrix.set_send_override("cue_1", "ch_vox", pre)?;
    matrix.set_send_override("cue_2", "ch_vox", post)?;
    matrix.set_channel_fader("ch_vox", -12.0)?;
    matrix.set_channel_mute("ch_vox", true)?;

    let snap1 = matrix.evaluate_bus_mix("cue_1")?;
    let c1 = snap1.contributions.get("ch_vox");
    assert!(c1.is_some());
    if let Some(c) = c1 {
        assert!(c.active);
        assert!((c.effective_level_db - (-2.0)).abs() < 1e-6);
        assert!((c.effective_pan - (-0.8)).abs() < 1e-6);
        assert!(c.left_gain > c.right_gain);
    }

    let snap2 = matrix.evaluate_bus_mix("cue_2")?;
    let c2 = snap2.contributions.get("ch_vox");
    assert!(c2.is_some());
    if let Some(c) = c2 {
        assert!(!c.active);
        assert!(c.muted_by_channel);
        assert!((c.effective_level_db - (-12.0)).abs() < 1e-6);
        assert!((c.effective_pan - 0.75).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn solo_in_place_respects_solo_safe_and_override() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    matrix.set_channel_solo("ch_vox", true)?;

    let snap = matrix.evaluate_bus_mix("cue_1")?;
    assert!(snap.any_solo_active);
    let vox = snap.contributions.get("ch_vox");
    let gtr = snap.contributions.get("ch_gtr");
    let click = snap.contributions.get("ch_click");
    let tb = snap.contributions.get("ch_tb");
    assert!(vox.is_some_and(|c| c.active && !c.muted_by_solo));
    assert!(gtr.is_some_and(|c| !c.active && c.muted_by_solo));
    assert!(click.is_some_and(|c| c.active && c.solo_safe_protected));
    assert!(tb.is_some_and(|c| c.active && c.solo_safe_protected));

    let override_unsafe = CueSendOverride::new(
        TapPoint::PreFader,
        0.0,
        None,
        false,
        false,
        true,
        Some(false),
    )?;
    matrix.set_send_override("cue_1", "ch_click", override_unsafe)?;
    let snap_after = matrix.evaluate_bus_mix("cue_1")?;
    let click_after = snap_after.contributions.get("ch_click");
    assert!(click_after.is_some_and(|c| !c.active && c.muted_by_solo));
    Ok(())
}

#[test]
fn bus_pfl_isolates_from_main_solo() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    if let Some(bus) = matrix.cue_bus_mut("cue_2") {
        bus.solo_mode = SoloMode::PreFaderListen;
    }
    matrix.set_channel_solo("ch_vox", true)?;
    let snap = matrix.evaluate_bus_mix("cue_2")?;
    assert!(!snap.any_solo_active);
    assert!(snap.contributions.get("ch_gtr").is_some_and(|c| c.active));

    matrix.set_bus_solo_override("cue_2", "ch_gtr", true)?;
    let snap_pfl = matrix.evaluate_bus_mix("cue_2")?;
    assert!(snap_pfl.any_solo_active);
    assert!(
        snap_pfl
            .contributions
            .get("ch_gtr")
            .is_some_and(|c| c.active)
    );
    assert!(
        snap_pfl
            .contributions
            .get("ch_vox")
            .is_some_and(|c| !c.active && c.muted_by_solo)
    );
    Ok(())
}

#[test]
fn main_monitor_one_click_cue_audition_and_dim() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    assert_eq!(matrix.monitor.active_source, CueRouteSource::MainMix);

    let toggled = matrix.toggle_cue_audition("cue_1")?;
    assert_eq!(toggled, CueRouteSource::CueBus("cue_1".to_string()));
    matrix.monitor.set_dim(true);
    let mon = matrix.evaluate_main_monitor()?;
    assert!(mon.dim_enabled);
    assert!(mon.active_bus_snapshot.is_some());

    let normal_mon = {
        let mut clone = matrix.clone();
        clone.monitor.set_dim(false);
        clone.evaluate_main_monitor()?
    };
    assert!(mon.raw_peak_dbfs < normal_mon.raw_peak_dbfs);

    let back = matrix.toggle_cue_audition("cue_1")?;
    assert_eq!(back, CueRouteSource::MainMix);
    let mon_back = matrix.evaluate_main_monitor()?;
    assert!(mon_back.active_bus_snapshot.is_none());
    Ok(())
}

#[test]
fn hearing_protection_clamps_and_locks_ceiling() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    matrix.set_bus_hearing_ceiling("cue_1", -12.0)?;
    matrix.lock_bus_hearing_ceiling("cue_1", true)?;
    let raise_err = matrix.set_bus_hearing_ceiling("cue_1", -6.0);
    assert!(matches!(
        raise_err,
        Err(CueMatrixError::BusLockedForHearingProtection { .. })
    ));
    let lower_ok = matrix.set_bus_hearing_ceiling("cue_1", -15.0);
    assert!(lower_ok.is_ok());

    matrix.set_send_override("cue_1", "ch_vox", CueSendOverride::default_pre_fader(6.0)?)?;
    matrix.set_send_override("cue_1", "ch_gtr", CueSendOverride::default_pre_fader(6.0)?)?;
    let snap = matrix.evaluate_bus_mix("cue_1")?;
    assert_eq!(snap.alert_level, HearingAlertLevel::Clamped);
    assert!(snap.protected_peak_dbfs <= -15.0 + 1e-6);
    assert!(snap.gain_reduction_db > 0.0);
    Ok(())
}

#[test]
fn removing_audited_cue_bus_returns_monitor_to_main() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    matrix.audition_cue_on_main("cue_2")?;
    assert_eq!(
        matrix.monitor.active_source,
        CueRouteSource::CueBus("cue_2".to_string())
    );
    matrix.remove_cue_bus("cue_2")?;
    assert_eq!(matrix.monitor.active_source, CueRouteSource::MainMix);
    Ok(())
}

#[test]
fn artist_more_me_boost_and_diagnostics() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    let boosted = matrix.apply_artist_more_me_boost("cue_1", "ch_vox", 4.5)?;
    assert!((boosted - 4.5).abs() < 1e-6);
    let diag = matrix.diagnostics();
    assert_eq!(diag.bus_count, 2);
    assert_eq!(diag.channel_count, 4);
    assert!(diag.solo_safe_channels.contains("ch_click"));
    assert!(diag.solo_safe_channels.contains("ch_tb"));
    let active_count = matrix.active_channel_count_for_bus("cue_1")?;
    assert_eq!(active_count, 4);

    let err = matrix.apply_artist_more_me_boost("cue_1", "ch_vox", 20.0);
    assert!(matches!(err, Err(CueMatrixError::BoostOutOfRange { .. })));
    Ok(())
}

#[test]
fn mono_sum_and_reset_all_solos() -> Result<(), CueMatrixError> {
    let mut matrix = setup_matrix()?;
    if let Some(bus) = matrix.cue_bus_mut("cue_1") {
        bus.stereo_mode = StereoMode::MonoSum;
    }
    matrix.set_channel_pan("ch_vox", -1.0)?;
    matrix.set_channel_solo("ch_vox", true)?;
    matrix.set_bus_solo_override("cue_1", "ch_gtr", true)?;

    let snap = matrix.evaluate_bus_mix("cue_1")?;
    assert!(snap.mono_sum);
    if let Some(c) = snap.contributions.get("ch_vox") {
        assert!((c.left_gain - c.right_gain).abs() < 1e-9);
    }

    matrix.reset_all_solos();
    let after = matrix.evaluate_bus_mix("cue_1")?;
    assert!(!after.any_solo_active);
    Ok(())
}

#[test]
fn pan_and_dim_validation_chinese_errors() {
    let p_err = validate_pan(1.5);
    assert!(matches!(p_err, Err(CueMatrixError::PanOutOfRange { .. })));
    if let Err(e) = p_err {
        assert!(e.to_string().contains("声像值"));
    }

    let mut mon = MainMonitorController::new();
    let d_err = mon.set_dim_attenuation_db(3.0);
    assert!(matches!(
        d_err,
        Err(CueMatrixError::InvalidDimAttenuation { .. })
    ));
    if let Err(e) = d_err {
        assert!(e.to_string().contains("衰减值"));
    }
}

#[test]
fn max_buses_limit_enforced() -> Result<(), CueMatrixError> {
    let mut matrix = HeadphoneCueMatrix::new(48_000)?;
    for i in 0..MAX_CUE_BUSES {
        matrix.add_cue_bus(CueBusConfig::new(
            &format!("cue_{i}"),
            &format!("返听_{i}"),
            "艺人",
        )?)?;
    }
    let overflow = matrix.add_cue_bus(CueBusConfig::new("cue_extra", "超限", "艺人")?);
    assert!(matches!(
        overflow,
        Err(CueMatrixError::MaxBusesExceeded { .. })
    ));
    Ok(())
}
