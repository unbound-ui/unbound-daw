#[path = "../src/vocal_harmony_bridge.rs"]
mod vocal_harmony_bridge;

use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};
use unbound_daw_core::vocal_harmony_model::{
    BreathProtection, HarmonyDriveMode, HarmonyVoiceConfig, HumanizeParams, MAJOR_SCALE_MASK_12,
    MAX_HARMONY_VOICES, PRESET_ID_SATB_CHORALE, ScaleConstraint,
};
use unbound_daw_core::vocal_voice_leading::{ChordSpan, KeyContext, VoiceMode, VoicePart};

use vocal_harmony_bridge::{
    VocalHarmonyBridge, VocalHarmonyBridgeError, gain_q8_to_dbfs, map_voice_pitch,
    micro_delay_q4_to_ms, q12_to_unit_f32, voice_part_label_zh,
};

#[test]
fn bridge_default_snapshot_and_preset_apply() -> Result<(), VocalHarmonyBridgeError> {
    let mut bridge = VocalHarmonyBridge::default();
    let initial = bridge.snapshot()?;
    assert_eq!(initial.voices.len(), MAX_HARMONY_VOICES);
    assert_eq!(initial.undo_depth, 0);
    assert_eq!(initial.redo_depth, 0);
    assert!(initial.fingerprint_fnv1a_64 != 0);

    let preset = bridge.apply_builtin_preset(PRESET_ID_SATB_CHORALE)?;
    let after = bridge.snapshot()?;
    assert_eq!(
        after.active_preset_id.as_deref(),
        Some(PRESET_ID_SATB_CHORALE)
    );
    assert!(after.last_message_zh.contains(&preset.name));
    assert_eq!(after.undo_depth, 1);

    assert!(bridge.undo());
    assert_eq!(bridge.undo_depth(), 0);
    assert_eq!(bridge.redo_depth(), 1);
    assert!(bridge.redo());
    assert_eq!(bridge.undo_depth(), 1);
    assert_eq!(bridge.redo_depth(), 0);
    Ok(())
}

#[test]
fn bridge_voice_slot_validation_and_mute_solo() -> Result<(), VocalHarmonyBridgeError> {
    let mut bridge = VocalHarmonyBridge::default();
    let err = bridge.set_voice(8, HarmonyVoiceConfig::default());
    assert!(matches!(
        err,
        Err(VocalHarmonyBridgeError::InvalidVoiceSlot {
            slot: 8,
            max_voices: 8
        })
    ));

    let voice = HarmonyVoiceConfig {
        enabled: true,
        interval_semitones: 4,
        ..HarmonyVoiceConfig::default()
    };
    bridge.set_voice(0, voice)?;
    bridge.set_voice(1, voice)?;
    assert_eq!(bridge.snapshot()?.active_voice_count, 2);

    bridge.set_voice_mute(0, true)?;
    assert_eq!(bridge.snapshot()?.active_voice_count, 1);

    bridge.set_voice_mute(0, false)?;
    bridge.set_voice_solo(1, true)?;
    assert_eq!(bridge.snapshot()?.active_voice_count, 1);
    assert!(bridge.snapshot()?.voices[1].audible);
    assert!(!bridge.snapshot()?.voices[0].audible);
    Ok(())
}

#[test]
fn bridge_project_roundtrip_is_deterministic() -> Result<(), Box<dyn std::error::Error>> {
    let mut bridge = VocalHarmonyBridge::default();
    bridge.apply_builtin_preset(PRESET_ID_SATB_CHORALE)?;
    bridge.set_drive_mode(HarmonyDriveMode::ScaleLock);
    bridge.set_scale(ScaleConstraint::new(2, MAJOR_SCALE_MASK_12));
    bridge.set_dry_wet_q12(3072);

    let title = NonEmptyString::new("人声和声测试工程")?;
    let bpm = BpmMilli::new(120_000)?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)?;
    let mut project = Project::new(title, Timebase::new(bpm, sig));
    let saved_fp = bridge.save_to_project(&mut project)?;
    let encoded_a = bridge.encode_json()?;

    let mut restored = VocalHarmonyBridge::default();
    let loaded_fp = restored.load_from_project(&project)?;
    let encoded_b = restored.encode_json()?;

    assert_eq!(saved_fp, loaded_fp);
    assert_eq!(encoded_a, encoded_b);
    assert_eq!(restored.state(), bridge.state());
    Ok(())
}

#[test]
fn bridge_pitch_mapping_and_unit_conversions() {
    let voice = HarmonyVoiceConfig {
        enabled: true,
        interval_semitones: 1,
        detune_cents: 12,
        ..HarmonyVoiceConfig::default()
    };
    let c_major = ScaleConstraint::new(0, MAJOR_SCALE_MASK_12);
    let fixed = map_voice_pitch(&voice, HarmonyDriveMode::FixedInterval, c_major, 60);
    assert_eq!(fixed.mapped_midi_note, 61);
    assert!(!fixed.quantized_by_scale);
    assert_eq!(fixed.pitch_shift_cents, 112);

    let locked = map_voice_pitch(&voice, HarmonyDriveMode::ScaleLock, c_major, 60);
    assert!(locked.quantized_by_scale);
    assert_eq!(locked.mapped_midi_note, 60);
    assert_eq!(locked.pitch_shift_cents, 12);

    assert!((q12_to_unit_f32(2048) - 0.5).abs() < 1e-6);
    assert!((gain_q8_to_dbfs(-1536) - (-6.0)).abs() < 1e-6);
    assert!((micro_delay_q4_to_ms(160) - 10.0).abs() < 1e-6);
    assert_eq!(voice_part_label_zh(VoicePart::Soprano), "女高音");
}

#[test]
fn bridge_solves_satb_progression_and_updates_voices() -> Result<(), VocalHarmonyBridgeError> {
    let mut bridge = VocalHarmonyBridge::default();
    let empty =
        bridge.solve_progression(VoiceMode::FourPartSatb, Vec::new(), Vec::new(), None, None);
    assert!(matches!(
        empty,
        Err(VocalHarmonyBridgeError::EmptyChordProgression)
    ));

    let chords = vec![
        ChordSpan::new(Tick::new(0), Tick::new(960), 0, 0b0000_1001_0001),
        ChordSpan::new(Tick::new(960), Tick::new(1920), 7, 0b1000_1000_0100),
        ChordSpan::new(Tick::new(1920), Tick::new(2880), 9, 0b0010_0001_0001),
        ChordSpan::new(Tick::new(2880), Tick::new(3840), 5, 0b0010_0010_0001),
    ];
    let solved = bridge.solve_progression(
        VoiceMode::FourPartSatb,
        chords,
        Vec::new(),
        Some(KeyContext::new(0, false)),
        None,
    )?;

    assert_eq!(solved.mode, VoiceMode::FourPartSatb);
    assert_eq!(solved.voice_parts.len(), 4);
    assert_eq!(solved.applied_slots, vec![0, 1, 2, 3]);
    assert_eq!(solved.solution.diagnostics.voice_crossings, 0);
    assert_eq!(solved.solution.diagnostics.parallel_fifths, 0);
    assert_eq!(solved.solution.diagnostics.parallel_octaves, 0);
    assert!(solved.summary_zh.contains("声部导进求解"));
    assert_eq!(bridge.snapshot()?.active_voice_count, 4);
    assert_eq!(bridge.last_diagnostics(), Some(solved.solution.diagnostics));
    Ok(())
}

#[test]
fn bridge_source_hygiene_redlines() {
    let source = include_str!("../src/vocal_harmony_bridge.rs");
    assert!(!source.contains("//"));
    assert!(!source.contains("/*"));
    assert!(!source.contains("*/"));
    assert!(!source.contains("unsafe"));
    assert!(!source.contains("extern "));
    assert!(!source.contains("HashMap"));
    assert!(!source.contains("HashSet"));
    assert!(!source.contains(".unwrap("));
    assert!(!source.contains(".expect("));
    assert!(!source.contains("panic!("));
    assert!(!source.contains("todo!("));
    assert!(!source.contains("unimplemented!("));
}

#[test]
fn bridge_parameter_setters_and_presets() -> Result<(), VocalHarmonyBridgeError> {
    assert!(VocalHarmonyBridge::available_presets().len() >= 4);
    let mut bridge = VocalHarmonyBridge::default();
    bridge.set_reference_lead_midi(64);
    assert_eq!(bridge.reference_lead_midi(), 64);
    assert!(bridge.last_message_zh().contains("64"));

    bridge.set_humanize(HumanizeParams {
        pitch_cents_spread: 15,
        timing_ms_spread: 10,
        formant_drift_cents: 25,
        seed: 42,
    });
    assert_eq!(bridge.state().humanize.pitch_cents_spread, 15);
    assert!(bridge.last_message_zh().contains("人性化"));

    bridge.set_breath_protection(BreathProtection {
        enabled: false,
        ..BreathProtection::default()
    });
    assert!(!bridge.state().breath_protection.enabled);
    assert!(bridge.last_message_zh().contains("已关闭"));
    assert_eq!(bridge.snapshot()?.reference_lead_midi, 64);
    Ok(())
}
