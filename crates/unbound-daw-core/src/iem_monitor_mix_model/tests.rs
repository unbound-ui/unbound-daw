use super::{
    HearingProtectionConfig, IemBusSend, IemMatrixError, IemMonitorMatrix, IemPersonalBus,
    IemSourceKind,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_send(source_id: u32, source_kind: IemSourceKind, gain_db: f32, pan: f32) -> IemBusSend {
    IemBusSend {
        source_id,
        source_kind,
        gain_db,
        pan,
        muted: false,
        solo: false,
    }
}

fn make_bus(bus_id: &str) -> IemPersonalBus {
    IemPersonalBus {
        bus_id: bus_id.to_owned(),
        musician_name_zh: format!("乐手-{bus_id}"),
        role_label_zh: String::from("鼓手"),
        stereo_mode: true,
        master_gain_db: 0.0,
        click_to_left_split: false,
        protection: HearingProtectionConfig::default(),
        sends: BTreeMap::new(),
        duck_targets: BTreeSet::new(),
    }
}

#[test]
fn validate_accepts_max_buses_and_rejects_overflow() {
    let mut matrix = IemMonitorMatrix {
        preset_id: String::from("stage-main"),
        buses: BTreeMap::new(),
    };
    for i in 0..IemMonitorMatrix::MAX_BUSES {
        let id = format!("bus-{i:02}");
        matrix.buses.insert(id.clone(), make_bus(&id));
    }
    assert_eq!(matrix.buses.len(), 16);
    assert!(matrix.validate().is_ok());

    let extra_id = String::from("bus-overflow");
    matrix.buses.insert(extra_id.clone(), make_bus(&extra_id));
    assert_eq!(matrix.validate(), Err(IemMatrixError::MaxBusLimitExceeded));
}

#[test]
fn validate_accepts_max_sends_per_bus_and_rejects_overflow() {
    let mut bus = make_bus("drummer");
    for source_id in 0..IemMonitorMatrix::MAX_SENDS_PER_BUS as u32 {
        bus.sends.insert(
            source_id,
            make_send(source_id, IemSourceKind::LiveDrums, 0.0, 0.0),
        );
    }
    let mut matrix = IemMonitorMatrix::default();
    matrix.buses.insert(String::from("drummer"), bus);
    assert_eq!(matrix.bus("drummer").map(|b| b.sends.len()), Some(32));
    assert!(matrix.validate().is_ok());

    if let Some(target) = matrix.buses.get_mut("drummer") {
        target
            .sends
            .insert(32, make_send(32, IemSourceKind::AudienceAmbience, 0.0, 0.0));
    }
    assert_eq!(matrix.validate(), Err(IemMatrixError::MaxBusLimitExceeded));
}

#[test]
fn validate_checks_ceiling_dbfs_boundaries() {
    for valid_ceiling in [-12.0_f32, -6.5_f32, -1.0_f32, -0.1_f32] {
        let mut bus = make_bus("vocal");
        bus.protection.ceiling_dbfs = valid_ceiling;
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("vocal"), bus);
        assert!(matrix.validate().is_ok());
    }

    for invalid_ceiling in [
        -12.01_f32,
        -0.09_f32,
        0.0_f32,
        1.0_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut bus = make_bus("vocal");
        bus.protection.ceiling_dbfs = invalid_ceiling;
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("vocal"), bus);
        assert_eq!(matrix.validate(), Err(IemMatrixError::InvalidCeilingDbfs));
    }
}

#[test]
fn validate_checks_gain_db_and_pan_boundaries() {
    for valid_gain in [-96.0_f32, -12.0_f32, 0.0_f32, 12.0_f32] {
        let mut bus = make_bus("guitar");
        bus.master_gain_db = valid_gain;
        bus.sends.insert(
            1,
            make_send(1, IemSourceKind::LiveInstrument, valid_gain, 0.0),
        );
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("guitar"), bus);
        assert!(matrix.validate().is_ok());
    }

    for invalid_gain in [
        -96.1_f32,
        12.1_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut bus = make_bus("guitar");
        bus.master_gain_db = invalid_gain;
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("guitar"), bus);
        assert_eq!(matrix.validate(), Err(IemMatrixError::InvalidGainDb));

        let mut bus_send = make_bus("guitar");
        bus_send.sends.insert(
            1,
            make_send(1, IemSourceKind::LiveInstrument, invalid_gain, 0.0),
        );
        let mut matrix_send = IemMonitorMatrix::default();
        matrix_send.buses.insert(String::from("guitar"), bus_send);
        assert_eq!(matrix_send.validate(), Err(IemMatrixError::InvalidGainDb));
    }

    for valid_pan in [-1.0_f32, -0.5_f32, 0.0_f32, 0.5_f32, 1.0_f32] {
        let mut bus = make_bus("bass");
        bus.sends.insert(
            1,
            make_send(1, IemSourceKind::BackingTracks, 0.0, valid_pan),
        );
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("bass"), bus);
        assert!(matrix.validate().is_ok());
    }

    for invalid_pan in [
        -1.01_f32,
        1.01_f32,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let mut bus = make_bus("bass");
        bus.sends.insert(
            1,
            make_send(1, IemSourceKind::BackingTracks, 0.0, invalid_pan),
        );
        let mut matrix = IemMonitorMatrix::default();
        matrix.buses.insert(String::from("bass"), bus);
        assert_eq!(matrix.validate(), Err(IemMatrixError::InvalidPan));
    }
}

#[test]
fn apply_split_mono_preset_routes_click_left_and_backing_right() {
    let mut bus = make_bus("drummer");
    bus.sends
        .insert(1, make_send(1, IemSourceKind::ClickTrack, 0.0, 0.4));
    bus.sends
        .insert(2, make_send(2, IemSourceKind::VoiceCue, 0.0, 0.2));
    bus.sends
        .insert(3, make_send(3, IemSourceKind::BackingTracks, -3.0, -0.3));
    bus.sends
        .insert(4, make_send(4, IemSourceKind::LiveVocal, -1.0, 0.0));
    bus.sends
        .insert(5, make_send(5, IemSourceKind::LiveDrums, -2.0, -0.5));
    bus.sends
        .insert(6, make_send(6, IemSourceKind::LiveInstrument, -4.0, 0.1));
    bus.sends
        .insert(7, make_send(7, IemSourceKind::AudienceAmbience, -6.0, -0.8));

    let mut matrix = IemMonitorMatrix::default();
    matrix.buses.insert(String::from("drummer"), bus);

    assert!(matrix.apply_split_mono_preset("drummer").is_ok());
    let updated = match matrix.bus("drummer") {
        Some(value) => value,
        None => panic!("bus drummer should exist"),
    };
    assert!(!updated.stereo_mode);
    assert!(updated.click_to_left_split);
    assert_eq!(updated.sends.get(&1).map(|s| s.pan), Some(-1.0));
    assert_eq!(updated.sends.get(&2).map(|s| s.pan), Some(-1.0));
    assert_eq!(updated.sends.get(&3).map(|s| s.pan), Some(1.0));
    assert_eq!(updated.sends.get(&4).map(|s| s.pan), Some(1.0));
    assert_eq!(updated.sends.get(&5).map(|s| s.pan), Some(1.0));
    assert_eq!(updated.sends.get(&6).map(|s| s.pan), Some(1.0));
    assert_eq!(updated.sends.get(&7).map(|s| s.pan), Some(1.0));
    assert!(matrix.validate().is_ok());
}

#[test]
fn apply_split_mono_preset_creates_default_bus_and_enforces_limit() {
    let mut matrix = IemMonitorMatrix::default();
    assert!(matrix.bus("keys").is_none());
    assert!(matrix.apply_split_mono_preset("keys").is_ok());
    assert!(matrix.validate().is_ok());

    let keys = match matrix.bus("keys") {
        Some(value) => value,
        None => panic!("bus keys should be created"),
    };
    assert!(!keys.stereo_mode);
    assert!(keys.click_to_left_split);
    assert_eq!(keys.sends.get(&1).map(|s| s.pan), Some(-1.0));
    assert_eq!(keys.sends.get(&2).map(|s| s.pan), Some(-1.0));
    assert_eq!(keys.sends.get(&3).map(|s| s.pan), Some(1.0));

    for i in 1..IemMonitorMatrix::MAX_BUSES {
        let id = format!("fill-{i:02}");
        matrix.buses.insert(id.clone(), make_bus(&id));
    }
    assert_eq!(matrix.buses.len(), IemMonitorMatrix::MAX_BUSES);
    assert_eq!(
        matrix.apply_split_mono_preset("overflow"),
        Err(IemMatrixError::MaxBusLimitExceeded)
    );
}

#[test]
fn validate_rejects_mismatched_bus_key_as_duplicate_id() {
    let mut matrix = IemMonitorMatrix::default();
    matrix
        .buses
        .insert(String::from("slot-a"), make_bus("slot-b"));
    assert_eq!(
        matrix.validate(),
        Err(IemMatrixError::DuplicateBusId(String::from("slot-a")))
    );
}

#[test]
fn monitor_matrix_json_roundtrip_preserves_state() {
    let mut matrix = IemMonitorMatrix {
        preset_id: String::from("live-tour-v1"),
        buses: BTreeMap::new(),
    };
    assert!(matrix.apply_split_mono_preset("drummer").is_ok());

    let encoded = match serde_json::to_string_pretty(&matrix) {
        Ok(value) => value,
        Err(err) => panic!("serialize failed: {err}"),
    };
    let decoded: IemMonitorMatrix = match serde_json::from_str(&encoded) {
        Ok(value) => value,
        Err(err) => panic!("deserialize failed: {err}"),
    };
    assert_eq!(decoded, matrix);
    assert!(decoded.validate().is_ok());
}
