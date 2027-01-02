use std::collections::BTreeSet;

use super::{
    MidiChannel, MidiMessageKind, MidiNote, MidiPanicEngine, MidiPanicError, MidiPortId, MidiValue,
    MpeZoneSpec, PanicFlushPolicy, PanicSeverity, PanicTriggerSource,
    compute_packets_checksum_fnv1a64, verify_report_checksum,
};

fn port(name: &str) -> MidiPortId {
    match MidiPortId::new(name) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "创建端口失败: {err}");
            loop {}
        }
    }
}

fn ch(index: u8) -> MidiChannel {
    match MidiChannel::new(index) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建通道失败: {err}");
            loop {}
        }
    }
}

fn note(value: u8) -> MidiNote {
    match MidiNote::new(value) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "创建音符失败: {err}");
            loop {}
        }
    }
}

fn val(value: u8) -> MidiValue {
    match MidiValue::new(value) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建数据值失败: {err}");
            loop {}
        }
    }
}

#[test]
fn test_validation_and_chinese_errors() {
    assert!(matches!(
        MidiChannel::new(16),
        Err(MidiPanicError::InvalidChannel { channel: 16 })
    ));
    assert!(matches!(
        MidiNote::new(128),
        Err(MidiPanicError::InvalidNote { note: 128 })
    ));
    assert!(matches!(
        MidiValue::new(200),
        Err(MidiPanicError::InvalidDataValue { value: 200 })
    ));
    assert!(matches!(
        MidiPortId::new("   "),
        Err(MidiPanicError::EmptyPortId)
    ));
    let msg = MidiPanicError::InvalidChannel { channel: 16 }.to_string();
    assert!(msg.contains("无效的 MIDI 通道编号"));

    let mut bad_policy = PanicFlushPolicy::soft_notes_off();
    bad_policy.send_explicit_note_offs = false;
    bad_policy.send_cc123_all_notes_off = false;
    bad_policy.send_cc120_all_sound_off = false;
    assert!(matches!(
        bad_policy.validate(),
        Err(MidiPanicError::InvalidPolicy { .. })
    ));
}

#[test]
fn test_pedal_release_precedes_note_off_and_cc123() {
    let mut engine = MidiPanicEngine::new(16);
    let p = port("主合成器");
    assert!(engine.register_port(p.clone()).is_ok());

    assert!(engine.record_cc(&p, ch(0), 64, val(127), 100).is_ok());
    assert!(
        engine
            .record_note_on(&p, ch(0), note(60), val(100), 200)
            .is_ok()
    );
    assert!(
        engine
            .record_note_on(&p, ch(0), note(64), val(96), 210)
            .is_ok()
    );
    assert!(engine.record_note_off(&p, ch(0), note(60), 300).is_ok());
    assert!(engine.record_pitch_bend(&p, ch(0), 12000, 320).is_ok());
    assert!(
        engine
            .record_channel_pressure(&p, ch(0), val(70), 340)
            .is_ok()
    );
    assert!(
        engine
            .record_poly_pressure(&p, ch(0), note(64), val(50), 350)
            .is_ok()
    );

    let state = engine.channel_state(&p, ch(0));
    assert!(state.is_ok());
    if let Ok(st) = state {
        assert_eq!(st.active_note_slots(), 2);
        assert!(st.has_pedals_active());
    }

    let policy = PanicFlushPolicy::standard_panic();
    let report = engine.execute_panic(
        PanicTriggerSource::UserHotkey,
        PanicSeverity::FullControllerReset,
        &policy,
        None,
        500,
    );
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.channels_flushed, 1);
        assert_eq!(rep.notes_silenced, 2);
        assert_eq!(rep.pedals_released, 1);
        assert!(verify_report_checksum(&rep).is_ok());

        let pedal_pos = rep
            .packets
            .iter()
            .position(|pkt| pkt.kind == MidiMessageKind::CcSustainPedal);
        let note_off_pos = rep
            .packets
            .iter()
            .position(|pkt| pkt.kind == MidiMessageKind::NoteOff);
        let cc123_pos = rep
            .packets
            .iter()
            .position(|pkt| pkt.kind == MidiMessageKind::CcAllNotesOff);
        let cc121_pos = rep
            .packets
            .iter()
            .position(|pkt| pkt.kind == MidiMessageKind::CcResetAllControllers);

        assert!(pedal_pos < note_off_pos);
        assert!(note_off_pos < cc123_pos);
        assert!(cc123_pos < cc121_pos);

        let manifest = engine.export_manifest_text(&rep);
        assert!(manifest.contains("MIDI紧急止音清单"));
        assert!(manifest.contains("延音踏板归零(CC64)"));
    }

    assert!(engine.verify_all_channels_clean().is_ok());
}

#[test]
fn test_dry_run_and_stuck_note_detection() {
    let mut engine = MidiPanicEngine::new(8);
    let p = port("电钢琴");
    assert!(engine.register_port(p.clone()).is_ok());
    assert!(
        engine
            .record_note_on(&p, ch(2), note(48), val(110), 1_000)
            .is_ok()
    );

    let alerts = engine.detect_stuck_notes(40_000_000, 30_000_000);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].note.value(), 48);
    assert_eq!(alerts[0].held_duration_us, 39_999_000);

    let dry = engine.plan_dry_run_panic(
        PanicTriggerSource::TransportStop,
        PanicSeverity::StandardChannelReset,
        &PanicFlushPolicy::standard_panic(),
        None,
        40_000_000,
    );
    assert!(dry.is_ok());
    if let Ok(rep) = dry {
        assert!(rep.dry_run);
        assert_eq!(rep.notes_silenced, 1);
    }
    assert!(engine.verify_all_channels_clean().is_err());
    assert_eq!(engine.audit_log().len(), 0);
}

#[test]
fn test_port_targeting_and_mpe_hard_kill() {
    let mut engine = MidiPanicEngine::new(8);
    let p1 = port("端口A");
    let p2 = port("端口B");
    assert!(engine.register_port(p1.clone()).is_ok());
    assert!(engine.register_port(p2.clone()).is_ok());
    let zone = MpeZoneSpec::lower_zone(4);
    assert!(zone.is_ok());
    if let Ok(z) = zone {
        assert!(engine.attach_mpe_zone(&p1, z).is_ok());
    }

    assert!(
        engine
            .record_note_on(&p1, ch(1), note(62), val(90), 10)
            .is_ok()
    );
    assert!(
        engine
            .record_note_on(&p2, ch(3), note(65), val(90), 20)
            .is_ok()
    );

    let mut targets = BTreeSet::new();
    targets.insert(p1.clone());
    let rep = engine.execute_panic(
        PanicTriggerSource::PluginCrashRecovery,
        PanicSeverity::HardAllSoundOff,
        &PanicFlushPolicy::standard_panic(),
        Some(&targets),
        50,
    );
    assert!(rep.is_ok());
    if let Ok(r) = rep {
        assert_eq!(r.ports_flushed.len(), 1);
        assert!(
            r.packets
                .iter()
                .any(|x| x.kind == MidiMessageKind::CcAllSoundOff)
        );
        assert_eq!(r.channels_flushed, 5);
    }

    let p2_state = engine.channel_state(&p2, ch(3));
    assert!(p2_state.is_ok());
    if let Ok(s) = p2_state {
        assert_eq!(s.active_note_slots(), 1);
    }
}

#[test]
fn test_flush_budget_exceeded_and_raw_encoding() {
    let mut engine = MidiPanicEngine::new(8);
    let p = port("复古合成器");
    assert!(engine.register_port(p.clone()).is_ok());
    for n in 60u8..70 {
        assert!(
            engine
                .record_note_on(&p, ch(0), note(n), val(80), u64::from(n))
                .is_ok()
        );
    }

    let mut tight = PanicFlushPolicy::vintage_synth_safe();
    tight.max_packets_per_port = 4;
    assert!(matches!(
        engine.execute_panic(
            PanicTriggerSource::AudioDeviceReset,
            PanicSeverity::StandardChannelReset,
            &tight,
            None,
            1000,
        ),
        Err(MidiPanicError::FlushBudgetExceeded { .. })
    ));

    let full = engine.execute_panic(
        PanicTriggerSource::AudioDeviceReset,
        PanicSeverity::StandardChannelReset,
        &PanicFlushPolicy::vintage_synth_safe(),
        None,
        1000,
    );
    assert!(full.is_ok());
    if let Ok(mut rep) = full {
        assert!(rep.packets.iter().any(|pkt| {
            pkt.kind == MidiMessageKind::CcAllNotesOff && pkt.encode_raw_bytes() == [0xB0, 123, 0]
        }));
        let original = compute_packets_checksum_fnv1a64(&rep.packets);
        assert_eq!(original, rep.checksum_fnv1a64);
        if let Some(first) = rep.packets.first_mut() {
            first.data2 = 1;
        }
        assert!(matches!(
            verify_report_checksum(&rep),
            Err(MidiPanicError::ChecksumMismatch { .. })
        ));
    }
}

#[test]
fn test_note_off_underflow_and_timestamp_guard() {
    let mut engine = MidiPanicEngine::new(2);
    let p = port("鼓机");
    assert!(engine.register_port(p.clone()).is_ok());
    assert!(matches!(
        engine.record_note_off(&p, ch(9), note(36), 100),
        Err(MidiPanicError::ActiveNoteUnderflow { .. })
    ));
    assert!(matches!(
        engine.record_note_on(&p, ch(9), note(36), val(120), 50),
        Err(MidiPanicError::InvalidTimestampOrder { .. })
    ));
}
