use super::{
    DrumChannelPolicy, KeyClampMode, KeyRangeError, KeyRangeSpec, MidiNoteEvent,
    TransposeOutcomeKind, TransposeSpec, apply_transpose_batch, apply_transpose_to_event,
    audit_channels, fold_key_into_range, is_channel_protected,
};

fn note(channel: u8, key: u8, velocity: u8, tick: u64) -> MidiNoteEvent {
    MidiNoteEvent {
        channel,
        key,
        velocity,
        tick,
    }
}

#[test]
fn range_validation_rejects_inverted_and_overflow() {
    assert!(matches!(
        KeyRangeSpec::new(80, 60),
        Err(KeyRangeError::InvalidKeyRange { low: 80, high: 60 })
    ));
    assert!(matches!(
        KeyRangeSpec::new(0, 128),
        Err(KeyRangeError::InvalidKeyRange { low: 0, high: 128 })
    ));
    let full = KeyRangeSpec::full_midi();
    assert_eq!(full.low(), 0);
    assert_eq!(full.high(), 127);
    assert_eq!(full.span(), 127);
    assert!(full.contains(60));
    assert!(!full.contains(128));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = KeyRangeError::ChannelOutOfRange { channel: 16 };
    assert!(err.to_string().contains("MIDI 通道"));
    let err_key = KeyRangeError::KeyOutOfRange { key: 200 };
    assert!(err_key.to_string().contains("MIDI 键号"));
    let err_tr = KeyRangeError::TransposeOutOfRange {
        semitones: 200,
        min: -127,
        max: 127,
    };
    assert!(err_tr.to_string().contains("移调半音数"));
}

#[test]
fn octave_fold_in_full_midi_range() {
    let full = KeyRangeSpec::full_midi();
    assert_eq!(fold_key_into_range(60, full), (60, 0, false));
    assert_eq!(fold_key_into_range(130, full), (118, -1, false));
    assert_eq!(fold_key_into_range(145, full), (121, -2, false));
    assert_eq!(fold_key_into_range(-1, full), (11, 1, false));
    assert_eq!(fold_key_into_range(-13, full), (11, 2, false));
}

#[test]
fn octave_fold_falls_back_to_hard_clamp_on_narrow_range() {
    let narrow = match KeyRangeSpec::new(60, 65) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let (key, shifts, clamped) = fold_key_into_range(59, narrow);
    assert_eq!(key, 65);
    assert_eq!(shifts, 1);
    assert!(clamped);
    let (key_hi, shifts_hi, clamped_hi) = fold_key_into_range(66, narrow);
    assert_eq!(key_hi, 60);
    assert_eq!(shifts_hi, -1);
    assert!(clamped_hi);
}

#[test]
fn transpose_normal_and_unchanged() {
    let spec = match TransposeSpec::new(
        12,
        KeyRangeSpec::full_midi(),
        KeyClampMode::OctaveFold,
        DrumChannelPolicy::default_gm_whitelist(),
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let outcome = match apply_transpose_to_event(&note(0, 60, 100, 0), &spec) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(outcome.kind, TransposeOutcomeKind::Transposed);
    assert_eq!(outcome.result_key, Some(72));
    assert_eq!(outcome.octave_shifts, 0);
    assert_eq!(outcome.effective_delta, Some(12));

    let zero_spec = match TransposeSpec::new(
        0,
        KeyRangeSpec::full_midi(),
        KeyClampMode::OctaveFold,
        DrumChannelPolicy::default_gm_whitelist(),
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let unchanged = match apply_transpose_to_event(&note(1, 64, 90, 480), &zero_spec) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(unchanged.kind, TransposeOutcomeKind::Unchanged);
    assert_eq!(unchanged.result_key, Some(64));
}

#[test]
fn hard_clamp_and_drop_modes() {
    let hard = match TransposeSpec::new(
        24,
        KeyRangeSpec::full_midi(),
        KeyClampMode::HardClamp,
        DrumChannelPolicy::BypassAllChannels,
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let out_hard = match apply_transpose_to_event(&note(0, 120, 100, 0), &hard) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(out_hard.kind, TransposeOutcomeKind::HardClamped);
    assert_eq!(out_hard.result_key, Some(127));

    let drop_spec = match TransposeSpec::new(
        -24,
        KeyRangeSpec::full_midi(),
        KeyClampMode::DropOutOfRange,
        DrumChannelPolicy::BypassAllChannels,
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let out_drop = match apply_transpose_to_event(&note(0, 10, 100, 0), &drop_spec) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(out_drop.kind, TransposeOutcomeKind::Dropped);
    assert_eq!(out_drop.result_key, None);
    assert_eq!(out_drop.effective_delta, None);
}

#[test]
fn drum_channel_whitelist_preserves_protected_channels() {
    let policy = match DrumChannelPolicy::from_channels(&[9, 10]) {
        Ok(p) => p,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(is_channel_protected(9, &policy), Ok(true));
    assert_eq!(is_channel_protected(10, &policy), Ok(true));
    assert_eq!(is_channel_protected(0, &policy), Ok(false));

    let spec = match TransposeSpec::new(
        19,
        KeyRangeSpec::piano_88(),
        KeyClampMode::OctaveFold,
        policy,
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let drum_outcome = match apply_transpose_to_event(&note(9, 36, 127, 0), &spec) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(drum_outcome.kind, TransposeOutcomeKind::BypassedDrumChannel);
    assert_eq!(drum_outcome.result_key, Some(36));

    let extended = match spec.with_drum_channel(15) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let ch15 = match apply_transpose_to_event(&note(15, 42, 110, 240), &extended) {
        Ok(o) => o,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(ch15.kind, TransposeOutcomeKind::BypassedDrumChannel);
    assert_eq!(ch15.result_key, Some(42));
}

#[test]
fn strict_gm_drum_policy_only_protects_channel_nine() {
    let policy = DrumChannelPolicy::StrictGmDrumOnly;
    assert_eq!(is_channel_protected(9, &policy), Ok(true));
    assert_eq!(is_channel_protected(10, &policy), Ok(false));
    assert_eq!(policy.whitelist_snapshot().len(), 1);
    assert!(policy.whitelist_snapshot().contains(&9));
}

#[test]
fn batch_transpose_stats_and_channel_audit() {
    let policy = DrumChannelPolicy::default_gm_whitelist();
    let spec = match TransposeSpec::new(
        12,
        KeyRangeSpec::full_midi(),
        KeyClampMode::OctaveFold,
        policy.clone(),
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let input = [
        note(0, 60, 100, 0),
        note(0, 120, 95, 240),
        note(9, 36, 127, 480),
        note(1, 55, 80, 720),
    ];
    let result = match apply_transpose_batch(&input, &spec) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(result.stats.total, 4);
    assert_eq!(result.stats.transposed, 2);
    assert_eq!(result.stats.octave_folded, 1);
    assert_eq!(result.stats.bypassed_drum, 1);
    assert_eq!(result.events.len(), 4);
    assert_eq!(result.events[1].key, 120);
    assert_eq!(result.events[2].key, 36);

    let audit = match audit_channels(&result, &policy) {
        Ok(a) => a,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(audit.len(), 3);
    assert!(
        audit
            .get(&9)
            .is_some_and(|e| e.is_protected && e.min_result_key == Some(36))
    );
    assert!(
        audit
            .get(&0)
            .is_some_and(|e| !e.is_protected && e.note_count == 2)
    );
}

#[test]
fn invalid_inputs_return_errors() {
    assert!(matches!(
        DrumChannelPolicy::from_channels(&[16]),
        Err(KeyRangeError::ChannelOutOfRange { channel: 16 })
    ));
    let spec = match TransposeSpec::new(
        5,
        KeyRangeSpec::full_midi(),
        KeyClampMode::OctaveFold,
        DrumChannelPolicy::default_gm_whitelist(),
    ) {
        Ok(s) => s,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(matches!(
        apply_transpose_to_event(&note(0, 128, 100, 0), &spec),
        Err(KeyRangeError::KeyOutOfRange { key: 128 })
    ));
    assert!(matches!(
        TransposeSpec::new(
            128,
            KeyRangeSpec::full_midi(),
            KeyClampMode::OctaveFold,
            DrumChannelPolicy::BypassAllChannels
        ),
        Err(KeyRangeError::TransposeOutOfRange { semitones: 128, .. })
    ));
}
