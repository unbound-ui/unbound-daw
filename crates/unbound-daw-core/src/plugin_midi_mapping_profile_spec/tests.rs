use super::{
    CcResolution, ConflictStrategy, MidiCcMappingEntry, MidiChannelScope, PluginMidiMappingProfile,
    ProfileError, ResponseCurve, TakeoverMode, compute_profile_checksum, diff_profiles,
    evaluate_mapped_value, export_profile_text, import_profile_text, merge_profiles,
    validate_profile,
};

fn sample_entry(
    entry_id: &str,
    channel_scope: MidiChannelScope,
    cc_number: u8,
) -> MidiCcMappingEntry {
    MidiCcMappingEntry {
        entry_id: entry_id.to_string(),
        channel_scope,
        cc_number,
        resolution: CcResolution::SevenBit,
        lsb_cc_number: None,
        parameter_id: format!("param_{entry_id}"),
        parameter_name: format!("参数 {entry_id}"),
        range_min: 0.0,
        range_max: 1.0,
        curve: ResponseCurve::Linear,
        takeover: TakeoverMode::Pickup,
        invert: false,
        soft_takeover_tolerance: 0.02,
    }
}

fn sample_profile() -> PluginMidiMappingProfile {
    let mut cutoff = sample_entry("cutoff", MidiChannelScope::Channel(1), 74);
    cutoff.parameter_name = String::from("滤波器截止频率=主\\副");
    cutoff.curve = ResponseCurve::Exponential;

    let mut resonance = sample_entry("resonance", MidiChannelScope::Omni, 71);
    resonance.resolution = CcResolution::FourteenBit;
    resonance.lsb_cc_number = Some(103);
    resonance.range_min = 0.1;
    resonance.range_max = 0.9;
    resonance.takeover = TakeoverMode::Scale;
    resonance.invert = true;

    PluginMidiMappingProfile {
        schema_version: 1,
        profile_id: String::from("synth_lead_01"),
        profile_name: String::from("主音合成器=预设A\\B"),
        plugin_id: String::from("unbound.synth.alpha"),
        plugin_name: String::from("Alpha 合成器"),
        entries: vec![resonance, cutoff],
    }
}

#[test]
fn round_trip_export_import_preserves_profile() {
    let profile = sample_profile();
    let exported = export_profile_text(&profile).ok();
    assert!(exported.is_some());
    let text = match exported {
        Some(v) => v,
        None => return,
    };

    let imported = import_profile_text(&text);
    assert!(imported.is_ok());
    let parsed = match imported {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(parsed.schema_version, profile.schema_version);
    assert_eq!(parsed.profile_id, profile.profile_id);
    assert_eq!(parsed.profile_name, profile.profile_name);
    assert_eq!(parsed.plugin_id, profile.plugin_id);
    assert_eq!(parsed.entries.len(), 2);
    assert_eq!(parsed.entries[0].entry_id, "cutoff");
    assert_eq!(parsed.entries[1].entry_id, "resonance");
    assert_eq!(parsed.entries[0].parameter_name, "滤波器截止频率=主\\副");
    assert_eq!(parsed.entries[1].lsb_cc_number, Some(103));
}

#[test]
fn validate_report_counts_and_checksum_are_deterministic() {
    let profile = sample_profile();
    let report = validate_profile(&profile);
    assert!(report.is_ok());
    let r = match report {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(r.entry_count, 2);
    assert_eq!(r.seven_bit_count, 1);
    assert_eq!(r.fourteen_bit_count, 1);
    assert_eq!(r.omni_count, 1);
    assert_eq!(r.channel_counts.get(&1), Some(&1));

    let mut reordered = profile.clone();
    reordered.entries.reverse();
    let sum_a = compute_profile_checksum(&profile).ok();
    let sum_b = compute_profile_checksum(&reordered).ok();
    assert_eq!(sum_a, sum_b);
}

#[test]
fn rejects_duplicate_cc_and_invalid_lsb() {
    let mut profile = sample_profile();
    profile
        .entries
        .push(sample_entry("dup_cc", MidiChannelScope::Channel(1), 74));
    let err = validate_profile(&profile).err();
    assert!(matches!(err, Some(ProfileError::DuplicateCcBinding { .. })));

    let mut bad_lsb = sample_profile();
    bad_lsb.entries[0].lsb_cc_number = Some(71);
    let err_lsb = validate_profile(&bad_lsb).err();
    assert!(matches!(
        err_lsb,
        Some(ProfileError::InvalidLsbConfiguration(_))
    ));
}

#[test]
fn rejects_tampered_checksum_and_bad_header() {
    let profile = sample_profile();
    let text = match export_profile_text(&profile) {
        Ok(v) => v,
        Err(_) => return,
    };
    let tampered = text.replace("range_max=0.900000", "range_max=0.950000");
    let err = import_profile_text(&tampered).err();
    assert!(matches!(err, Some(ProfileError::ChecksumMismatch { .. })));

    let bad_header = import_profile_text("invalid-header\n").err();
    assert_eq!(bad_header, Some(ProfileError::MissingHeader));
}

#[test]
fn evaluate_curves_and_inversion() {
    let mut entry = sample_entry("env", MidiChannelScope::Channel(2), 16);
    entry.range_min = 0.2;
    entry.range_max = 0.8;

    entry.curve = ResponseCurve::Linear;
    let linear_mid = evaluate_mapped_value(&entry, 0.5).ok();
    assert_eq!(linear_mid, Some(0.5));

    entry.curve = ResponseCurve::Exponential;
    let exp_mid = match evaluate_mapped_value(&entry, 0.5) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!((exp_mid - 0.35).abs() < 1e-6);

    entry.curve = ResponseCurve::Toggle;
    entry.invert = true;
    assert_eq!(evaluate_mapped_value(&entry, 0.8).ok(), Some(0.2));
    assert_eq!(evaluate_mapped_value(&entry, 0.2).ok(), Some(0.8));

    let bad = evaluate_mapped_value(&entry, 1.5).err();
    assert!(matches!(bad, Some(ProfileError::InvalidInputValue(_))));
}

#[test]
fn diff_and_merge_strategies_behave_as_specified() {
    let base = sample_profile();
    let mut incoming = sample_profile();
    incoming.entries[0].range_max = 0.85;
    incoming
        .entries
        .push(sample_entry("drive", MidiChannelScope::Channel(1), 21));

    let diff = match diff_profiles(&base, &incoming) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(diff.added, vec![String::from("drive")]);
    assert_eq!(diff.modified, vec![String::from("resonance")]);
    assert_eq!(diff.unchanged, vec![String::from("cutoff")]);
    assert!(diff.removed.is_empty());

    let rejected = merge_profiles(&base, &incoming, ConflictStrategy::Reject).err();
    assert!(matches!(rejected, Some(ProfileError::MergeConflict { .. })));

    let kept = match merge_profiles(&base, &incoming, ConflictStrategy::KeepExisting) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(kept.entries.len(), 3);
    let kept_res = kept.entries.iter().find(|e| e.entry_id == "resonance");
    assert_eq!(kept_res.map(|e| e.range_max), Some(0.9));

    let overwritten = match merge_profiles(&base, &incoming, ConflictStrategy::Overwrite) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(overwritten.entries.len(), 3);
    let over_res = overwritten
        .entries
        .iter()
        .find(|e| e.entry_id == "resonance");
    assert_eq!(over_res.map(|e| e.range_max), Some(0.85));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = ProfileError::UnsupportedSchemaVersion(99);
    let msg = err.to_string();
    assert!(msg.contains("不支持的配置方案架构版本"));
    assert!(msg.contains("99"));
}
