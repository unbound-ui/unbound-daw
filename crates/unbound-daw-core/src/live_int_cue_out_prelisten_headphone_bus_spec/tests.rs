use super::{
    CueChannelMode, CueChannelTap, CueMonitorSource, CueOutputConfig, CueOutputRouteState,
    CuePflTapPoint, CuePrelistenBus, CuePrelistenError, CueSoloBehavior, StereoFrame,
    apply_channel_mode, equal_power_blend_gains, linear_to_mdb, mdb_to_linear,
};
use std::collections::BTreeMap;

fn make_tap(id: &str, gain_mdb: i32, pan_permille: i16) -> CueChannelTap {
    CueChannelTap {
        channel_id: String::from(id),
        enabled: true,
        tap_point: CuePflTapPoint::PreFader,
        gain_mdb,
        pan_permille,
        solo_armed: false,
        label: String::from("预听轨"),
    }
}

fn new_default_bus() -> Result<CuePrelistenBus, CuePrelistenError> {
    CuePrelistenBus::new(CueOutputConfig::default())
}

#[test]
fn config_validation_rejects_bad_parameters() {
    let mut cfg = CueOutputConfig::default();
    cfg.bus_id = String::from("bad id");
    assert!(matches!(
        CuePrelistenBus::new(cfg),
        Err(CuePrelistenError::InvalidBusId(_))
    ));

    let mut cfg_sr = CueOutputConfig::default();
    cfg_sr.sample_rate_hz = 4_000;
    assert!(matches!(
        CuePrelistenBus::new(cfg_sr),
        Err(CuePrelistenError::SampleRateInvalid { .. })
    ));

    let mut cfg_blend = CueOutputConfig::default();
    cfg_blend.cue_master_blend_permille = 1_001;
    assert!(matches!(
        CuePrelistenBus::new(cfg_blend),
        Err(CuePrelistenError::BlendOutOfRange { .. })
    ));

    let mut cfg_dim = CueOutputConfig::default();
    cfg_dim.dim_attenuation_mdb = 500;
    assert!(matches!(
        CuePrelistenBus::new(cfg_dim),
        Err(CuePrelistenError::DimAttenuationOutOfRange { .. })
    ));

    let mut cfg_gain = CueOutputConfig::default();
    cfg_gain.cue_level_mdb = 18_000;
    assert!(matches!(
        CuePrelistenBus::new(cfg_gain),
        Err(CuePrelistenError::GainOutOfRange { .. })
    ));
}

#[test]
fn equal_power_blend_preserves_energy() {
    let (m0, c0) = equal_power_blend_gains(0);
    assert!((m0 - 1.0).abs() < 1e-5);
    assert!(c0.abs() < 1e-5);

    let (m1, c1) = equal_power_blend_gains(1_000);
    assert!(m1.abs() < 1e-5);
    assert!((c1 - 1.0).abs() < 1e-5);

    let (mh, ch) = equal_power_blend_gains(500);
    let power = mh * mh + ch * ch;
    assert!((power - 1.0).abs() < 1e-5);
}

#[test]
fn independent_cue_and_master_levels_isolate_foh_output() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.set_monitor_source(CueMonitorSource::CueOnly);
    bus.set_cue_level_mdb(-6_000)?;
    bus.set_master_level_mdb(-96_000)?;
    bus.upsert_channel(make_tap("ch-1", 0, 0))?;

    let master_in = StereoFrame::new(0.25, -0.25);
    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("ch-1"), StereoFrame::new(0.8, 0.8));

    let result = bus.mix_frame(master_in, &inputs)?;
    assert_eq!(result.master_passthrough, master_in);
    assert!(bus.is_master_isolated_from_cue());
    assert!(result.telemetry.effective_master_gain_linear.abs() < 1e-6);
    assert!(result.headphone.left > 0.0);
    assert!(result.headphone.right > 0.0);
    Ok(())
}

#[test]
fn master_only_source_ignores_cue_channels() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.set_monitor_source(CueMonitorSource::MasterOnly);
    bus.upsert_channel(make_tap("ch-kick", 0, 0))?;

    let master_in = StereoFrame::new(0.4, 0.2);
    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("ch-kick"), StereoFrame::new(0.9, 0.9));

    let result = bus.mix_frame(master_in, &inputs)?;
    assert!((result.headphone.left - 0.4).abs() < 1e-4);
    assert!((result.headphone.right - 0.2).abs() < 1e-4);
    assert!(result.telemetry.effective_cue_gain_linear.abs() < 1e-6);
    Ok(())
}

#[test]
fn mono_sum_and_channel_modes_work_accurately() {
    let stereo = StereoFrame::new(0.6, -0.2);
    let mono = apply_channel_mode(stereo, CueChannelMode::MonoSum);
    assert!((mono.left - mono.right).abs() < 1e-6);
    let expected = (0.6 - 0.2) * core::f32::consts::FRAC_1_SQRT_2;
    assert!((mono.left - expected).abs() < 1e-5);

    let left_both = apply_channel_mode(stereo, CueChannelMode::LeftToBoth);
    assert_eq!(left_both, StereoFrame::new(0.6, 0.6));

    let right_both = apply_channel_mode(stereo, CueChannelMode::RightToBoth);
    assert_eq!(right_both, StereoFrame::new(-0.2, -0.2));

    let side = apply_channel_mode(stereo, CueChannelMode::SideOnly);
    assert!((side.left - 0.4).abs() < 1e-5);
    assert!((side.right + 0.4).abs() < 1e-5);
}

#[test]
fn toggle_mono_and_auto_mono_on_single_tap() -> Result<(), CuePrelistenError> {
    let mut cfg = CueOutputConfig::default();
    cfg.mono_auto_on_single_tap = true;
    cfg.monitor_source = CueMonitorSource::CueOnly;
    let mut bus = CuePrelistenBus::new(cfg)?;
    bus.upsert_channel(make_tap("ch-1", 0, -1_000))?;

    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("ch-1"), StereoFrame::new(0.5, 0.0));
    let res = bus.mix_frame(StereoFrame::silence(), &inputs)?;
    assert!(res.telemetry.mono_engaged);
    assert!((res.headphone.left - res.headphone.right).abs() < 1e-6);

    bus.toggle_mono();
    assert_eq!(bus.config().channel_mode, CueChannelMode::MonoSum);
    bus.toggle_mono();
    assert_eq!(bus.config().channel_mode, CueChannelMode::Stereo);
    Ok(())
}

#[test]
fn solo_exclusive_and_additive_behaviors() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.upsert_channel(make_tap("ch-a", 0, 0))?;
    bus.upsert_channel(make_tap("ch-b", 0, 0))?;
    bus.set_channel_solo("ch-a", true)?;
    bus.set_channel_solo("ch-b", true)?;

    let active = bus.active_channel_ids();
    assert_eq!(active.len(), 1);
    assert!(active.contains("ch-b"));

    let mut cfg = CueOutputConfig::default();
    cfg.solo_behavior = CueSoloBehavior::Additive;
    let mut add_bus = CuePrelistenBus::new(cfg)?;
    add_bus.upsert_channel(make_tap("ch-a", 0, 0))?;
    add_bus.upsert_channel(make_tap("ch-b", 0, 0))?;
    add_bus.set_channel_solo("ch-a", true)?;
    add_bus.set_channel_solo("ch-b", true)?;
    assert_eq!(add_bus.active_channel_ids().len(), 2);

    add_bus.clear_all_solo();
    assert_eq!(add_bus.active_channel_ids().len(), 2);
    Ok(())
}

#[test]
fn mute_and_dim_route_states_preserve_master_passthrough() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.set_monitor_source(CueMonitorSource::MasterOnly);
    let master_in = StereoFrame::new(0.5, 0.5);
    let inputs = BTreeMap::new();

    bus.set_route_state(CueOutputRouteState::Dimmed);
    bus.set_dim_attenuation_mdb(-6_000)?;
    let dimmed = bus.mix_frame(master_in, &inputs)?;
    assert!(dimmed.telemetry.dim_engaged);
    assert!(dimmed.headphone.left < 0.3);
    assert_eq!(dimmed.master_passthrough, master_in);

    bus.set_route_state(CueOutputRouteState::Muted);
    let muted = bus.mix_frame(master_in, &inputs)?;
    assert_eq!(muted.headphone, StereoFrame::silence());
    assert_eq!(muted.master_passthrough, master_in);
    Ok(())
}

#[test]
fn sanitizer_and_safety_limiter_protect_headphones() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.set_monitor_source(CueMonitorSource::CueOnly);
    bus.set_headphone_trim_mdb(6_000)?;
    bus.upsert_channel(make_tap("ch-hot", 6_000, 0))?;

    let mut inputs = BTreeMap::new();
    inputs.insert(String::from("ch-hot"), StereoFrame::new(1.0, 1.0));
    let master_bad = StereoFrame::new(f32::NAN, f32::INFINITY);

    let res = bus.mix_frame(master_bad, &inputs)?;
    assert_eq!(res.master_passthrough, StereoFrame::silence());
    assert_eq!(res.telemetry.sanitized_non_finite_count, 2);
    assert!(res.telemetry.limiter_reduction_mdb < 0);
    let ceiling_linear = mdb_to_linear(-1_000);
    assert!(res.headphone.peak_abs() <= ceiling_linear + 1e-4);
    Ok(())
}

#[test]
fn mix_block_validates_lengths_and_processes_frames() -> Result<(), CuePrelistenError> {
    let mut bus = new_default_bus()?;
    bus.upsert_channel(make_tap("ch-1", 0, 0))?;

    let master_block = vec![StereoFrame::new(0.1, 0.1), StereoFrame::new(0.2, 0.2)];
    let mut bad_blocks = BTreeMap::new();
    bad_blocks.insert(String::from("ch-1"), vec![StereoFrame::new(0.5, 0.5)]);
    assert!(matches!(
        bus.mix_block(&master_block, &bad_blocks),
        Err(CuePrelistenError::FrameMismatch { .. })
    ));

    let mut ok_blocks = BTreeMap::new();
    ok_blocks.insert(
        String::from("ch-1"),
        vec![StereoFrame::new(0.3, 0.3), StereoFrame::new(0.4, 0.4)],
    );
    let results = bus.mix_block(&master_block, &ok_blocks)?;
    assert_eq!(results.len(), 2);
    assert!(linear_to_mdb(1.0) == 0);
    assert!(mdb_to_linear(-96_000) == 0.0);
    Ok(())
}

#[test]
fn channel_management_and_capacity_guard() -> Result<(), CuePrelistenError> {
    let mut cfg = CueOutputConfig::default();
    cfg.max_prelisten_channels = 2;
    let mut bus = CuePrelistenBus::new(cfg)?;
    bus.upsert_channel(make_tap("c1", 0, 0))?;
    bus.upsert_channel(make_tap("c2", 0, 0))?;
    assert!(matches!(
        bus.upsert_channel(make_tap("c3", 0, 0)),
        Err(CuePrelistenError::ChannelLimitExceeded { max_channels: 2 })
    ));

    bus.set_channel_enabled("c1", false)?;
    assert_eq!(bus.active_channel_ids().len(), 1);
    assert!(matches!(
        bus.set_channel_enabled("missing", true),
        Err(CuePrelistenError::ChannelNotFound(_))
    ));
    let removed = bus.remove_channel("c1")?;
    assert_eq!(removed.channel_id, "c1");
    assert_eq!(bus.channels().len(), 1);
    Ok(())
}
