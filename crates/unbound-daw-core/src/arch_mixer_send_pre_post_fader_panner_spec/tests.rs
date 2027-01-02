use super::{
    ChannelStripState, PanLaw, SendGainCompensationMode, SendRoutingSpec, SendTapPoint, SpecError,
    apply_tap_switch, collect_active_buses, compute_compensation_db, compute_pan_gains,
    db_to_linear, linear_to_db, max_send_slots, pan_law_center_attenuation_db, plan_tap_switch,
    process_stereo_send_frame, resolve_all_sends, resolve_send_gains, validate_channel_strip,
};
use std::collections::BTreeMap;

fn sample_strip() -> ChannelStripState {
    let mut sends = BTreeMap::new();
    sends.insert(
        0,
        SendRoutingSpec {
            slot_index: 0,
            bus_id: 101,
            tap_point: SendTapPoint::PostFader,
            follow_main_pan: false,
            send_level_db: -6.0,
            send_pan: 0.0,
            muted: false,
            compensation_mode: SendGainCompensationMode::None,
            phase_invert: false,
        },
    );
    ChannelStripState {
        channel_id: 1,
        main_fader_db: -3.0,
        main_pan: 0.75,
        main_muted: false,
        pan_law: PanLaw::EqualPower3Db,
        mute_overrides_pre_fader: false,
        sends,
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn db_and_linear_roundtrip() {
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-9));
    assert!(approx_eq(db_to_linear(-20.0), 0.1, 1e-9));
    assert!(approx_eq(db_to_linear(-144.0), 0.0, 1e-12));
    assert!(approx_eq(db_to_linear(-200.0), 0.0, 1e-12));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(linear_to_db(0.0), -144.0, 1e-9));
    assert!(approx_eq(linear_to_db(db_to_linear(-9.5)), -9.5, 1e-9));
}

#[test]
fn pan_laws_center_attenuation() {
    let eq_db = pan_law_center_attenuation_db(PanLaw::EqualPower3Db);
    let lin_db = pan_law_center_attenuation_db(PanLaw::Linear6Db);
    let mid_db = pan_law_center_attenuation_db(PanLaw::Intermediate4_5Db);

    assert!(approx_eq(eq_db, -3.0103, 0.01));
    assert!(approx_eq(lin_db, -6.0206, 0.01));
    assert!(approx_eq(mid_db, -4.5154, 0.01));

    let (l, r) = compute_pan_gains(0.0, PanLaw::EqualPower3Db);
    assert!(approx_eq(l * l + r * r, 1.0, 1e-9));
}

#[test]
fn pre_fader_ignores_main_fader_pan_and_optional_mute() -> Result<(), SpecError> {
    let mut strip = sample_strip();
    strip.main_fader_db = -18.0;
    strip.main_muted = true;
    strip.mute_overrides_pre_fader = false;
    let spec = SendRoutingSpec {
        slot_index: 0,
        bus_id: 101,
        tap_point: SendTapPoint::PreFader,
        follow_main_pan: false,
        send_level_db: -6.0,
        send_pan: -0.5,
        muted: false,
        compensation_mode: SendGainCompensationMode::None,
        phase_invert: false,
    };

    let gains = resolve_send_gains(&strip, &spec)?;
    assert!(!gains.silenced_by_mute);
    assert!(approx_eq(gains.effective_level_db, -6.0, 1e-9));
    assert!(approx_eq(gains.effective_pan, -0.5, 1e-9));

    strip.mute_overrides_pre_fader = true;
    let muted_gains = resolve_send_gains(&strip, &spec)?;
    assert!(muted_gains.silenced_by_mute);
    assert!(approx_eq(muted_gains.left_gain, 0.0, 1e-12));
    assert!(approx_eq(muted_gains.right_gain, 0.0, 1e-12));
    Ok(())
}

#[test]
fn post_fader_and_post_pan_follow_main_controls() -> Result<(), SpecError> {
    let strip = sample_strip();
    let post_fader = SendRoutingSpec {
        slot_index: 0,
        bus_id: 101,
        tap_point: SendTapPoint::PostFader,
        follow_main_pan: false,
        send_level_db: -6.0,
        send_pan: -0.25,
        muted: false,
        compensation_mode: SendGainCompensationMode::None,
        phase_invert: false,
    };
    let pf_gains = resolve_send_gains(&strip, &post_fader)?;
    assert!(approx_eq(pf_gains.effective_level_db, -9.0, 1e-9));
    assert!(approx_eq(pf_gains.effective_pan, -0.25, 1e-9));

    let post_fader_follow = SendRoutingSpec {
        follow_main_pan: true,
        ..post_fader.clone()
    };
    let pff_gains = resolve_send_gains(&strip, &post_fader_follow)?;
    assert!(approx_eq(pff_gains.effective_pan, strip.main_pan, 1e-9));

    let post_pan = SendRoutingSpec {
        tap_point: SendTapPoint::PostPan,
        follow_main_pan: false,
        ..post_fader
    };
    let pp_gains = resolve_send_gains(&strip, &post_pan)?;
    assert!(approx_eq(pp_gains.effective_pan, strip.main_pan, 1e-9));
    assert!(pp_gains.right_gain > pp_gains.left_gain);
    Ok(())
}

#[test]
fn compensation_modes_and_phase_invert() -> Result<(), SpecError> {
    let comp_unity = compute_compensation_db(
        PanLaw::Linear6Db,
        SendGainCompensationMode::MatchUnityPanLaw,
        0.0,
    );
    assert!(approx_eq(comp_unity, 6.0206, 0.01));

    let comp_energy = compute_compensation_db(
        PanLaw::Linear6Db,
        SendGainCompensationMode::NormalizeWetEnergy,
        0.0,
    );
    assert!(approx_eq(comp_energy, 3.0103, 0.01));

    let mut strip = sample_strip();
    strip.pan_law = PanLaw::Linear6Db;
    strip.main_fader_db = 0.0;
    let spec = SendRoutingSpec {
        slot_index: 0,
        bus_id: 101,
        tap_point: SendTapPoint::PostFader,
        follow_main_pan: false,
        send_level_db: 0.0,
        send_pan: 0.0,
        muted: false,
        compensation_mode: SendGainCompensationMode::MatchUnityPanLaw,
        phase_invert: true,
    };
    let gains = resolve_send_gains(&strip, &spec)?;
    assert!(approx_eq(gains.left_gain, -1.0, 0.01));
    assert!(approx_eq(gains.right_gain, -1.0, 0.01));
    Ok(())
}

#[test]
fn tap_switch_plan_and_apply() -> Result<(), SpecError> {
    let mut strip = sample_strip();
    let current = match strip.sends.get(&0) {
        Some(v) => v.clone(),
        None => return Err(SpecError::SendSlotNotFound { slot: 0 }),
    };

    let plan = plan_tap_switch(&strip, &current, SendTapPoint::PreFader, false, 12.5)?;
    assert!(plan.requires_level_match);
    assert!(approx_eq(plan.trim_delta_db, -3.0, 1e-9));
    assert!(approx_eq(plan.crossfade_ms, 12.5, 1e-9));

    let applied = apply_tap_switch(&mut strip, 0, SendTapPoint::PostPan, true, 8.0)?;
    assert_eq!(applied.to_tap, SendTapPoint::PostPan);
    assert!(applied.to_follow_main_pan);
    assert!(!applied.requires_level_match);

    let err = apply_tap_switch(&mut strip, 0, SendTapPoint::PreFader, true, 5.0);
    assert_eq!(err, Err(SpecError::FollowPanRequiresPostFader));
    Ok(())
}

#[test]
fn validation_rejects_invalid_configs_and_duplicates() {
    let mut strip = sample_strip();
    strip.sends.insert(
        1,
        SendRoutingSpec {
            slot_index: 1,
            bus_id: 101,
            tap_point: SendTapPoint::PreFader,
            follow_main_pan: false,
            send_level_db: 0.0,
            send_pan: 0.0,
            muted: false,
            compensation_mode: SendGainCompensationMode::None,
            phase_invert: false,
        },
    );
    let dup = validate_channel_strip(&strip);
    assert_eq!(
        dup,
        Err(SpecError::DuplicateBusAssignment {
            bus_id: 101,
            existing_slot: 0,
        })
    );

    if let Some(entry) = strip.sends.get_mut(&1) {
        entry.bus_id = 102;
        entry.slot_index = max_send_slots();
    }
    assert!(validate_channel_strip(&strip).is_err());

    let msg = SpecError::FollowPanRequiresPostFader.to_string();
    assert!(msg.contains("推子前"));
}

#[test]
fn resolve_all_active_buses_and_process_frame() -> Result<(), SpecError> {
    let mut strip = sample_strip();
    strip.sends.insert(
        1,
        SendRoutingSpec {
            slot_index: 1,
            bus_id: 202,
            tap_point: SendTapPoint::PreFader,
            follow_main_pan: false,
            send_level_db: 0.0,
            send_pan: 0.0,
            muted: true,
            compensation_mode: SendGainCompensationMode::None,
            phase_invert: false,
        },
    );
    let all = resolve_all_sends(&strip)?;
    assert_eq!(all.len(), 2);

    let active = collect_active_buses(&strip);
    assert_eq!(active.len(), 1);
    assert!(active.contains(&101));

    let gains = match all.get(&0) {
        Some(v) => v,
        None => return Err(SpecError::SendSlotNotFound { slot: 0 }),
    };
    let (out_l, out_r) = process_stereo_send_frame(gains, 0.5, -0.5)?;
    assert!(approx_eq(out_l, 0.5 * gains.left_gain, 1e-12));
    assert!(approx_eq(out_r, -0.5 * gains.right_gain, 1e-12));
    assert_eq!(
        process_stereo_send_frame(gains, f64::NAN, 0.0),
        Err(SpecError::NonFiniteSampleInput)
    );
    Ok(())
}
