use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn sample_roland_identity(device_id: u8) -> HardwareIdentity {
    HardwareIdentity {
        manufacturer: ManufacturerId::Single(0x41),
        device_id,
        family_id: Some(0x001E),
        model_id: Some(0x0002),
        synth_name: "Juno-106".to_string(),
    }
}

fn sample_extended_identity(device_id: u8) -> HardwareIdentity {
    HardwareIdentity {
        manufacturer: ManufacturerId::Extended([0x00, 0x20, 0x3C]),
        device_id,
        family_id: Some(0x0101),
        model_id: Some(0x0009),
        synth_name: "ExtendedSynth".to_string(),
    }
}

#[test]
fn manufacturer_id_validation_and_labels() {
    let roland = ManufacturerId::single(0x41).ok();
    assert_eq!(roland.map(|m| m.known_vendor_label()), Some("Roland"));
    assert_eq!(roland.map(|m| m.hex_label()), Some("41".to_string()));
    assert!(ManufacturerId::single(0x00).is_err());
    assert!(ManufacturerId::single(0x80).is_err());

    let ext = ManufacturerId::extended(0x20, 0x3C).ok();
    assert_eq!(ext.map(|m| m.hex_label()), Some("00 20 3C".to_string()));
    assert!(ManufacturerId::extended(0x00, 0x00).is_err());
    assert!(ManufacturerId::extended(0x80, 0x01).is_err());

    let non_comm = ManufacturerId::single(0x7D).ok();
    assert_eq!(non_comm.map(|m| m.is_non_commercial()), Some(true));
    let univ = ManufacturerId::single(0x7E).ok();
    assert_eq!(univ.map(|m| m.is_universal()), Some(true));
}

#[test]
fn parse_and_build_syx_stream_roundtrip() {
    let m1 = build_syx_message(ManufacturerId::Single(0x41), &[0x10, 0x00, 0x3F, 0x7F]);
    assert!(m1.is_ok());
    let m2 = build_syx_message(
        ManufacturerId::Extended([0x00, 0x20, 0x3C]),
        &[0x01, 0x02, 0x03],
    );
    assert!(m2.is_ok());
    let mut stream = m1.unwrap_or_default();
    stream.extend_from_slice(&m2.unwrap_or_default());

    let parsed = parse_syx_stream(&stream, 16, 128);
    assert!(parsed.is_ok());
    let list = parsed.unwrap_or_default();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].manufacturer, ManufacturerId::Single(0x41));
    assert_eq!(list[0].body, vec![0x10, 0x00, 0x3F, 0x7F]);
    assert_eq!(
        list[1].manufacturer,
        ManufacturerId::Extended([0x00, 0x20, 0x3C])
    );
    assert_eq!(list[1].body, vec![0x01, 0x02, 0x03]);
}

#[test]
fn parse_syx_rejects_bad_framing_and_high_bit() {
    assert!(parse_syx_stream(&[], 8, 64).is_err());
    assert!(parse_syx_stream(&[0x41, 0x01, 0xF7], 8, 64).is_err());
    assert!(parse_syx_stream(&[0xF0, 0x41, 0x01], 8, 64).is_err());
    assert!(parse_syx_stream(&[0xF0, 0x41, 0xF0, 0x41, 0xF7], 8, 64).is_err());
    assert!(parse_syx_stream(&[0xF0, 0x41, 0x80, 0xF7], 8, 64).is_err());
    assert!(parse_syx_stream(&[0xF0, 0x00, 0x20, 0xF7], 8, 64).is_err());
    assert!(parse_syx_stream(&[0xF0, 0x41, 0x01, 0x02, 0x03, 0xF7], 8, 5).is_err());
}

#[test]
fn manifest_register_bind_and_orphan_detection() {
    let mut manifest = SyxLibrarianManifest::new("proj-alpha".to_string(), 16, 16, 1024);
    assert!(manifest.is_ok());
    let manifest = match manifest {
        Ok(ref mut m) => m,
        Err(_) => return,
    };

    let raw_roland =
        build_syx_message(ManufacturerId::Single(0x41), &[0x10, 0x20, 0x30]).unwrap_or_default();
    let rec_roland = SyxSnapshotRecord::from_raw_stream(
        "snap-pad".to_string(),
        "暖色铺底".to_string(),
        SyxSnapshotKind::SinglePatch,
        sample_roland_identity(0x10),
        PatchBankAddress::new(0, 1, 12).ok(),
        &raw_roland,
        8,
        1024,
        true,
        BTreeSet::from(["pad".to_string(), "analog".to_string()]),
    );
    assert!(rec_roland.is_ok());
    assert!(
        manifest
            .register_snapshot(match rec_roland {
                Ok(r) => r,
                Err(_) => return,
            })
            .is_ok()
    );

    let raw_ext = build_syx_message(ManufacturerId::Extended([0x00, 0x20, 0x3C]), &[0x05, 0x06])
        .unwrap_or_default();
    let rec_ext = SyxSnapshotRecord::from_raw_stream(
        "snap-bass".to_string(),
        "深沉贝斯".to_string(),
        SyxSnapshotKind::FullBank,
        sample_extended_identity(0x01),
        PatchBankAddress::new(2, 0, 5).ok(),
        &raw_ext,
        8,
        1024,
        false,
        BTreeSet::from(["bass".to_string()]),
    );
    assert!(rec_ext.is_ok());
    assert!(
        manifest
            .register_snapshot(match rec_ext {
                Ok(r) => r,
                Err(_) => return,
            })
            .is_ok()
    );

    assert_eq!(
        manifest
            .list_snapshots_by_manufacturer(ManufacturerId::Single(0x41))
            .len(),
        1
    );
    assert_eq!(manifest.list_orphan_snapshots().len(), 2);

    let key = ProjectBindingKey {
        track_id: "track-1".to_string(),
        slot_index: 0,
    };
    let binding = ProjectSynthBinding {
        key: key.clone(),
        snapshot_id: "snap-pad".to_string(),
        midi_channel: 3,
        target_address: PatchBankAddress {
            bank_msb: 0,
            bank_lsb: 1,
            program: 12,
        },
        restore_on_open: true,
        priority: 10,
    };
    assert!(manifest.bind_to_project(binding).is_ok());
    assert_eq!(manifest.list_orphan_snapshots().len(), 1);
    assert_eq!(
        manifest.remove_snapshot("snap-pad"),
        Err(SyxSpecError::ReadOnlySnapshot("snap-pad".to_string()))
    );
    assert!(manifest.verify_invariants().is_ok());
}

#[test]
fn restore_plan_policies_and_checksum_validation() {
    let mut manifest = match SyxLibrarianManifest::new("proj-restore".to_string(), 8, 8, 512) {
        Ok(m) => m,
        Err(_) => return,
    };

    let raw_roland = build_syx_message(
        ManufacturerId::Single(0x41),
        &[0x10, 0x11, 0x12, 0x13, 0x14, 0x15],
    )
    .unwrap_or_default();
    let rec = match SyxSnapshotRecord::from_raw_stream(
        "snap-1".to_string(),
        "主音色".to_string(),
        SyxSnapshotKind::SinglePatch,
        sample_roland_identity(0x10),
        None,
        &raw_roland,
        8,
        512,
        false,
        BTreeSet::new(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(manifest.register_snapshot(rec).is_ok());

    let binding = ProjectSynthBinding {
        key: ProjectBindingKey {
            track_id: "trk-lead".to_string(),
            slot_index: 0,
        },
        snapshot_id: "snap-1".to_string(),
        midi_channel: 1,
        target_address: PatchBankAddress {
            bank_msb: 0,
            bank_lsb: 0,
            program: 0,
        },
        restore_on_open: true,
        priority: 1,
    };
    assert!(manifest.bind_to_project(binding).is_ok());

    let mut devices = BTreeMap::new();
    devices.insert("trk-lead".to_string(), sample_roland_identity(0x12));
    let mut blobs = BTreeMap::new();
    blobs.insert("snap-1".to_string(), raw_roland.clone());

    let strict = manifest.build_restore_plan(&devices, &blobs, RestorePolicy::StrictMatch, 4);
    assert!(matches!(strict, Err(SyxSpecError::DeviceIdMismatch { .. })));

    let remapped =
        manifest.build_restore_plan(&devices, &blobs, RestorePolicy::AllowDeviceIdRemap, 4);
    assert!(remapped.is_ok());
    let plan = match remapped {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.steps.len(), 1);
    assert!(plan.steps[0].remapped_device_id);
    assert_eq!(plan.steps[0].chunk_count, raw_roland.len().div_ceil(4));
    assert_eq!(plan.skipped.len(), 0);

    let mut corrupted = raw_roland;
    corrupted[3] = 0x7E;
    blobs.insert("snap-1".to_string(), corrupted);
    let best_effort =
        manifest.build_restore_plan(&devices, &blobs, RestorePolicy::BestEffortSkipMismatched, 4);
    assert!(best_effort.is_ok());
    let skip_plan = match best_effort {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(skip_plan.steps.len(), 0);
    assert_eq!(skip_plan.skipped.len(), 1);
}

#[test]
fn manifest_diff_and_fingerprint_determinism() {
    let mut a = match SyxLibrarianManifest::new("proj-diff".to_string(), 8, 8, 512) {
        Ok(m) => m,
        Err(_) => return,
    };
    let raw = build_syx_message(ManufacturerId::Single(0x43), &[0x10, 0x01]).unwrap_or_default();
    let rec = match SyxSnapshotRecord::from_raw_stream(
        "s1".to_string(),
        "Yamaha FM".to_string(),
        SyxSnapshotKind::SinglePatch,
        HardwareIdentity {
            manufacturer: ManufacturerId::Single(0x43),
            device_id: 0x00,
            family_id: None,
            model_id: None,
            synth_name: "DX7".to_string(),
        },
        None,
        &raw,
        8,
        512,
        false,
        BTreeSet::new(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(a.register_snapshot(rec).is_ok());
    let b = a.clone();
    assert!(a.diff_manifests(&b).is_empty());
    assert_eq!(a.deterministic_fingerprint(), b.deterministic_fingerprint());

    let mut c = b;
    let raw2 = build_syx_message(ManufacturerId::Single(0x42), &[0x20, 0x02]).unwrap_or_default();
    let rec2 = match SyxSnapshotRecord::from_raw_stream(
        "s2".to_string(),
        "Korg Pad".to_string(),
        SyxSnapshotKind::GlobalConfig,
        HardwareIdentity {
            manufacturer: ManufacturerId::Single(0x42),
            device_id: 0x01,
            family_id: None,
            model_id: None,
            synth_name: "Minilogue".to_string(),
        },
        None,
        &raw2,
        8,
        512,
        false,
        BTreeSet::new(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(c.register_snapshot(rec2).is_ok());
    let diff = a.diff_manifests(&c);
    assert!(diff.added_snapshots.contains("s2"));
    assert_ne!(a.deterministic_fingerprint(), c.deterministic_fingerprint());
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        SyxSpecError::EmptyInput,
        SyxSpecError::EmptyField("快照编号"),
        SyxSpecError::InvalidMidiChannel(0),
        SyxSpecError::InvalidBankAddress {
            bank_msb: 128,
            bank_lsb: 0,
            program: 0,
        },
        SyxSpecError::SnapshotNotFound("x".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
