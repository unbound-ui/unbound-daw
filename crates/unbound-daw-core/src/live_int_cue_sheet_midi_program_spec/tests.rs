use super::*;

fn must_channel(ch: u8) -> MidiChannel {
    match MidiChannel::new(ch) {
        Ok(value) => value,
        Err(err) => core::hint::black_box(Err::<MidiChannel, _>(err))
            .ok()
            .unwrap_or_else(|| {
                if let Ok(fallback) = MidiChannel::new(1) {
                    fallback
                } else {
                    loop {}
                }
            }),
    }
}

fn make_step(
    step_id: &str,
    device: &str,
    channel: u8,
    bank: Option<(u8, u8)>,
    program: u8,
    lead_time_ms: u32,
    send_bank_if_changed: bool,
) -> CueMidiStep {
    let bank_addr = bank.and_then(|(msb, lsb)| BankSelectAddress::new(msb, lsb).ok());
    let address = ProgramChangeAddress {
        channel: must_channel(channel),
        bank: bank_addr,
        program,
    };
    CueMidiStep {
        step_id: String::from(step_id),
        target_device: String::from(device),
        role: MidiTargetRole::PrimarySynth,
        address,
        lead_time_ms,
        send_bank_if_changed,
    }
}

fn make_cue(
    cue_id: &str,
    song_id: &str,
    order_index: u32,
    timeline_ms: u64,
    duration_ms: u64,
    steps: Vec<CueMidiStep>,
) -> CueSheetEntry {
    CueSheetEntry {
        cue_id: String::from(cue_id),
        song_id: String::from(song_id),
        title: format!("段落 {cue_id}"),
        order_index,
        timeline_ms,
        duration_ms,
        bpm_milli: 120_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        trigger: CueTriggerMode::BarBeatQuantized { bar: 1, beat: 1 },
        crossfade_ms: 500,
        steps,
    }
}

fn make_valid_sheet() -> CueSheetSpec {
    CueSheetSpec {
        sheet_id: String::from("sheet-001"),
        show_title: String::from("跨年巡演深圳站"),
        schema_version: 1,
        cues: vec![
            make_cue(
                "cue-1",
                "song-a",
                1,
                1_000,
                120_000,
                vec![
                    make_step("s1", "主合成器", 1, Some((0, 1)), 10, 100, true),
                    make_step("s2", "吉他效果器", 2, Some((0, 0)), 4, 80, true),
                ],
            ),
            make_cue(
                "cue-2",
                "song-a",
                2,
                121_000,
                90_000,
                vec![make_step("s3", "主合成器", 1, Some((0, 1)), 11, 100, true)],
            ),
            make_cue(
                "cue-3",
                "song-b",
                3,
                211_000,
                180_000,
                vec![make_step("s4", "主合成器", 1, Some((1, 2)), 24, 150, true)],
            ),
        ],
    }
}

#[test]
fn midi_address_constructors_validate_ranges() {
    assert!(MidiChannel::new(0).is_err());
    assert!(MidiChannel::new(17).is_err());
    assert_eq!(
        MidiChannel::new(1).ok().map(MidiChannel::zero_based),
        Some(0)
    );
    assert_eq!(MidiChannel::new(16).ok().map(MidiChannel::value), Some(16));

    assert!(BankSelectAddress::new(128, 0).is_err());
    assert!(BankSelectAddress::new(0, 128).is_err());
    assert!(BankSelectAddress::new(127, 127).is_ok());

    let ch = must_channel(3);
    assert!(ProgramChangeAddress::new(ch, None, 128).is_err());
    assert!(ProgramChangeAddress::new(ch, None, 127).is_ok());
}

#[test]
fn valid_sheet_passes_and_optimizes_bank_select_messages() {
    let sheet = make_valid_sheet();
    let policy = CueSafetyPolicy::default();
    let report = validate_cue_sheet(&sheet, &policy);

    assert!(report.valid);
    assert_eq!(report.error_count(), 0);
    assert_eq!(report.warning_count(), 0);
    assert_eq!(report.total_cues, 3);
    assert_eq!(report.total_steps, 4);
    assert_eq!(report.unique_songs, 2);
    assert_eq!(report.unique_channels, 2);
    assert_eq!(report.estimated_midi_messages, 10);
    assert_eq!(report.total_show_duration_ms, 391_000);

    let plan = compile_dispatch_plan(&sheet, &policy);
    assert!(plan.is_ok());
    let plan = plan.unwrap_or_default();
    assert_eq!(plan.len(), 4);
    assert_eq!(plan[0].dispatch_time_ms, 900);
    assert!(plan[0].emits_bank_select);
    assert_eq!(plan[1].dispatch_time_ms, 920);
    assert!(plan[1].emits_bank_select);
    assert_eq!(plan[2].dispatch_time_ms, 120_900);
    assert!(!plan[2].emits_bank_select);
    assert_eq!(plan[3].dispatch_time_ms, 210_850);
    assert!(plan[3].emits_bank_select);
}

#[test]
fn detects_order_timeline_and_switch_interval_violations() {
    let mut sheet = make_valid_sheet();
    sheet.cues[1].order_index = 1;
    sheet.cues[1].timeline_ms = 500;
    sheet.cues[2].timeline_ms = 505;
    sheet.cues[2].steps[0].lead_time_ms = 100;

    let report = validate_cue_sheet(&sheet, &CueSafetyPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::NonIncreasingCueOrder)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::NonMonotonicTimeline)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::SwitchIntervalTooShort)
    );
}

#[test]
fn detects_lead_time_underflow_and_duration_cap() {
    let mut sheet = make_valid_sheet();
    sheet.cues[0].timeline_ms = 50;
    sheet.cues[0].steps[0].lead_time_ms = 100;

    let policy = CueSafetyPolicy {
        max_total_duration_ms: Some(250_000),
        require_explicit_bank: true,
        ..CueSafetyPolicy::default()
    };

    sheet.cues[2].steps[0].address.bank = None;
    let report = validate_cue_sheet(&sheet, &policy);
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::LeadTimeUnderflow)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::DurationCapExceeded)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::MissingExplicitBank)
    );
}

#[test]
fn detects_follow_on_first_cue_and_invalid_quantization() {
    let mut sheet = make_valid_sheet();
    sheet.cues[0].trigger = CueTriggerMode::FollowPrevious { delay_ms: 500 };
    sheet.cues[1].trigger = CueTriggerMode::BarBeatQuantized { bar: 0, beat: 9 };
    sheet.cues[2].trigger = CueTriggerMode::FollowPrevious { delay_ms: 90_000 };

    let report = validate_cue_sheet(&sheet, &CueSafetyPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::FollowOnFirstCue)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::InvalidTriggerQuantization)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::FollowDelayExceeded)
    );
}

#[test]
fn detects_redundant_switch_and_duplicate_channel_warning() {
    let mut sheet = make_valid_sheet();
    sheet.cues[0].steps.push(make_step(
        "s1-dup",
        "主合成器",
        1,
        Some((0, 1)),
        10,
        50,
        true,
    ));

    let report = validate_cue_sheet(&sheet, &CueSafetyPolicy::default());
    assert!(report.valid);
    assert_eq!(report.error_count(), 0);
    assert!(report.warning_count() >= 2);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::DuplicateChannelDispatchInCue)
    );
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == CueValidationCode::RedundantSameProgramSwitch)
    );
}

#[test]
fn summarizes_channels_devices_and_chinese_messages() {
    let sheet = make_valid_sheet();
    let channels = summarize_channel_usage(&sheet);
    assert_eq!(channels.get(&1), Some(&3));
    assert_eq!(channels.get(&2), Some(&1));

    let devices = collect_device_targets(&sheet);
    assert!(devices.contains("主合成器"));
    assert!(devices.contains("吉他效果器"));
    assert_eq!(devices.len(), 2);

    let report = validate_cue_sheet(&sheet, &CueSafetyPolicy::default());
    let summary = format_issue_summary(&report);
    assert!(summary.contains("校验通过"));

    let err_text = format!("{}", CueSheetError::InvalidMidiChannel { channel: 99 });
    assert!(err_text.contains("MIDI 通道编号无效"));
}
