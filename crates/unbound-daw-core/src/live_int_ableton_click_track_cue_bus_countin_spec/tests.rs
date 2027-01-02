use super::*;

fn sample_isolated_routing() -> Result<RoutingTopology, ClickSpecError> {
    let mut routing = RoutingTopology::new();
    routing.register_bus("click_main", BusRole::ClickTrack)?;
    routing.register_bus("cue_voice", BusRole::VoiceCue)?;
    routing.register_bus("iem_drums", BusRole::IemSubgroup)?;
    routing.register_bus("iem_vox", BusRole::IemSubgroup)?;
    routing.register_bus("foh_lr", BusRole::FohMain)?;
    routing.connect_send("click_main", "iem_drums")?;
    routing.connect_send("click_main", "iem_vox")?;
    routing.connect_send("cue_voice", "iem_drums")?;
    routing.connect_send("cue_voice", "iem_vox")?;
    Ok(routing)
}

fn sample_iem_matrix() -> Result<IemGainMatrix, ClickSpecError> {
    let mut matrix = IemGainMatrix::new(0.0)?;
    matrix.set_group(IemGroupMix {
        group_id: "drums".to_string(),
        click_gain_db: -2.0,
        cue_gain_db: -3.0,
        pan: 0.0,
        muted: false,
        solo: false,
    })?;
    matrix.set_group(IemGroupMix {
        group_id: "vocals".to_string(),
        click_gain_db: -10.0,
        cue_gain_db: -4.0,
        pan: -0.25,
        muted: false,
        solo: false,
    })?;
    Ok(matrix)
}

#[test]
fn compound_five_eight_grouping_accents() -> Result<(), ClickSpecError> {
    let sig_23 = CompoundTimeSignature::from_preset(MeterPreset::FiveEightTwoThree);
    assert_eq!(
        sig_23.bar_step_accents()?,
        vec![
            BeatAccent::Downbeat,
            BeatAccent::RegularBeat,
            BeatAccent::SecondaryAccent,
            BeatAccent::RegularBeat,
            BeatAccent::RegularBeat,
        ]
    );

    let sig_32 = CompoundTimeSignature::from_preset(MeterPreset::FiveEightThreeTwo);
    assert_eq!(
        sig_32.bar_step_accents()?,
        vec![
            BeatAccent::Downbeat,
            BeatAccent::RegularBeat,
            BeatAccent::RegularBeat,
            BeatAccent::SecondaryAccent,
            BeatAccent::RegularBeat,
        ]
    );
    Ok(())
}

#[test]
fn compound_seven_eight_grouping_and_subdivisions() -> Result<(), ClickSpecError> {
    let sig_223 = CompoundTimeSignature::from_preset(MeterPreset::SevenEightTwoTwoThree);
    assert_eq!(
        sig_223.bar_step_accents()?,
        vec![
            BeatAccent::Downbeat,
            BeatAccent::RegularBeat,
            BeatAccent::SecondaryAccent,
            BeatAccent::RegularBeat,
            BeatAccent::SecondaryAccent,
            BeatAccent::RegularBeat,
            BeatAccent::RegularBeat,
        ]
    );

    let sig_322 = CompoundTimeSignature {
        numerator: 7,
        denominator: 8,
        grouping: vec![3, 2, 2],
        subdivision_per_unit: 2,
    };
    let steps = sig_322.bar_step_accents()?;
    assert_eq!(steps.len(), 14);
    assert_eq!(steps[0], BeatAccent::Downbeat);
    assert_eq!(steps[1], BeatAccent::Subdivision);
    assert_eq!(steps[6], BeatAccent::SecondaryAccent);
    assert_eq!(steps[10], BeatAccent::SecondaryAccent);
    Ok(())
}

#[test]
fn invalid_meter_grouping_returns_chinese_error() {
    let bad = CompoundTimeSignature {
        numerator: 7,
        denominator: 8,
        grouping: vec![2, 3],
        subdivision_per_unit: 1,
    };
    let err = bad.validate();
    assert_eq!(
        err,
        Err(ClickSpecError::GroupingSumMismatch {
            expected: 7,
            actual: 5
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("复合拍分组之和不匹配"));
    }
}

#[test]
fn count_in_bars_only_allows_one_two_four() {
    assert_eq!(CountInBars::from_u8(1), Ok(CountInBars::One));
    assert_eq!(CountInBars::from_u8(2), Ok(CountInBars::Two));
    assert_eq!(CountInBars::from_u8(4), Ok(CountInBars::Four));
    let err = CountInBars::from_u8(3);
    assert_eq!(err, Err(ClickSpecError::InvalidCountInBars { bars: 3 }));
    if let Err(e) = err {
        assert!(e.to_string().contains("仅允许 1、2 或 4 小节"));
    }
}

#[test]
fn count_in_cue_trigger_alignment_and_song_start() -> Result<(), ClickSpecError> {
    let spec = CountInSpec {
        bars: CountInBars::Two,
        tempo_bpm: 120.0,
        sample_rate_hz: 48000,
        meter: CompoundTimeSignature::from_preset(MeterPreset::FourFour),
        pre_roll_frames: 24000,
        voice_gain_db: -3.0,
    };
    let triggers = spec.build_trigger_schedule("副歌")?;
    assert_eq!(triggers.len(), 8);
    assert_eq!(triggers[0].kind, CueVoiceKind::SectionAlert);
    assert_eq!(triggers[0].frame_offset, 24000);
    assert_eq!(triggers[1].frame_offset, 48000);
    assert_eq!(triggers[4].kind, CueVoiceKind::DownbeatLock);
    assert_eq!(triggers[4].frame_offset, 120000);
    assert_eq!(triggers[7].kind, CueVoiceKind::StartSignal);
    assert_eq!(triggers[7].frame_offset, 192000);
    assert_eq!(spec.song_start_frame()?, 216000);
    Ok(())
}

#[test]
fn hard_isolation_blocks_direct_and_transitive_foh_leakage() -> Result<(), ClickSpecError> {
    let mut routing = sample_isolated_routing()?;
    routing.validate_hard_isolation()?;

    routing.register_bus("aux_hidden", BusRole::UtilityAux)?;
    routing.connect_send("iem_drums", "aux_hidden")?;
    routing.connect_send("aux_hidden", "foh_lr")?;

    let err = routing.validate_hard_isolation();
    match err {
        Err(ClickSpecError::FohLeakageDetected {
            source_bus,
            foh_bus,
            path,
        }) => {
            assert!(source_bus == "click_main" || source_bus == "cue_voice");
            assert_eq!(foh_bus, "foh_lr");
            assert_eq!(path.last().map(String::as_str), Some("foh_lr"));
        }
        other => {
            assert!(false, "期望检测到 FOH 泄露，实际结果：{other:?}");
        }
    }
    Ok(())
}

#[test]
fn routing_detects_cycles_and_missing_foh() -> Result<(), ClickSpecError> {
    let mut no_foh = RoutingTopology::new();
    no_foh.register_bus("click_main", BusRole::ClickTrack)?;
    assert_eq!(
        no_foh.validate_hard_isolation(),
        Err(ClickSpecError::MissingFohBus)
    );

    let mut cyclic = sample_isolated_routing()?;
    cyclic.register_bus("aux_a", BusRole::UtilityAux)?;
    cyclic.register_bus("aux_b", BusRole::UtilityAux)?;
    cyclic.connect_send("aux_a", "aux_b")?;
    cyclic.connect_send("aux_b", "aux_a")?;
    assert!(matches!(
        cyclic.validate_hard_isolation(),
        Err(ClickSpecError::RoutingCycle { .. })
    ));
    Ok(())
}

#[test]
fn iem_gain_matrix_enforces_ceiling_mute_and_solo() -> Result<(), ClickSpecError> {
    let mut matrix = sample_iem_matrix()?;
    assert!((matrix.effective_click_linear("drums")? - db_to_linear(-2.0)).abs() < 1e-6);

    let over = IemGroupMix {
        group_id: "bass".to_string(),
        click_gain_db: 3.0,
        cue_gain_db: -2.0,
        pan: 0.0,
        muted: false,
        solo: false,
    };
    assert!(matches!(
        matrix.set_group(over),
        Err(ClickSpecError::GainExceedsSafetyCeiling { .. })
    ));

    matrix.set_group(IemGroupMix {
        group_id: "vocals".to_string(),
        click_gain_db: -10.0,
        cue_gain_db: -4.0,
        pan: 0.0,
        muted: false,
        solo: true,
    })?;
    assert_eq!(matrix.effective_click_linear("drums")?, 0.0);
    assert!((matrix.effective_cue_linear("vocals")? - db_to_linear(-4.0)).abs() < 1e-6);
    Ok(())
}

#[test]
fn full_click_track_spec_validates_cleanly() -> Result<(), ClickSpecError> {
    let spec = ClickTrackSpec {
        palette: ClickSoundPalette::live_default(),
        count_in: CountInSpec {
            bars: CountInBars::Four,
            tempo_bpm: 132.0,
            sample_rate_hz: 48000,
            meter: CompoundTimeSignature::from_preset(MeterPreset::SevenEightThreeTwoTwo),
            pre_roll_frames: 0,
            voice_gain_db: -2.5,
        },
        routing: sample_isolated_routing()?,
        iem_matrix: sample_iem_matrix()?,
    };
    spec.validate_all()?;
    assert_eq!(
        spec.palette.layer_for(BeatAccent::Downbeat).timbre,
        ClickTimbre::Cowbell
    );
    Ok(())
}
