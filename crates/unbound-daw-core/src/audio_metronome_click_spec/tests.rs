use super::{
    ChannelMode, ClickAccentLevel, ClickAccentProfile, ClickOutputRoute, ClickTimbrePreset,
    CountInMode, CountInSpec, CountInTriggerPolicy, MetronomeClickError, MetronomeClickSpec,
    MetronomeOutputKind, PlaybackState, TimeSignature,
};

#[test]
fn default_studio_spec_is_valid() {
    let spec = MetronomeClickSpec::default_studio();
    assert_eq!(spec.validate(), Ok(()));
    assert_eq!(spec.active_routes().len(), 1);
}

#[test]
fn time_signature_validation_and_patterns() {
    assert!(TimeSignature::new(4, 4).is_ok());
    assert!(TimeSignature::new(6, 8).is_ok());
    assert!(TimeSignature::new(7, 8).is_ok());
    assert_eq!(
        TimeSignature::new(0, 4),
        Err(MetronomeClickError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4
        })
    );
    assert_eq!(
        TimeSignature::new(4, 3),
        Err(MetronomeClickError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    );
    assert_eq!(
        TimeSignature::new(33, 4),
        Err(MetronomeClickError::InvalidTimeSignature {
            numerator: 33,
            denominator: 4
        })
    );

    let ts44 = match TimeSignature::new(4, 4) {
        Ok(ts) => ts,
        Err(_) => TimeSignature {
            numerator: 1,
            denominator: 4,
        },
    };
    assert_eq!(
        ts44.default_accent_pattern(),
        vec![
            ClickAccentLevel::Downbeat,
            ClickAccentLevel::Normal,
            ClickAccentLevel::Secondary,
            ClickAccentLevel::Normal,
        ]
    );

    let ts68 = match TimeSignature::new(6, 8) {
        Ok(ts) => ts,
        Err(_) => TimeSignature {
            numerator: 1,
            denominator: 8,
        },
    };
    assert_eq!(
        ts68.default_accent_pattern(),
        vec![
            ClickAccentLevel::Downbeat,
            ClickAccentLevel::Ghost,
            ClickAccentLevel::Ghost,
            ClickAccentLevel::Secondary,
            ClickAccentLevel::Ghost,
            ClickAccentLevel::Ghost,
        ]
    );
}

#[test]
fn enum_code_round_trip_and_display_names() {
    let accents = [
        ClickAccentLevel::Mute,
        ClickAccentLevel::Ghost,
        ClickAccentLevel::Normal,
        ClickAccentLevel::Secondary,
        ClickAccentLevel::Downbeat,
    ];
    for item in accents {
        assert_eq!(ClickAccentLevel::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
        assert_eq!(item.is_audible(), item != ClickAccentLevel::Mute);
    }

    let timbres = [
        ClickTimbrePreset::Woodblock,
        ClickTimbrePreset::DigitalBeep,
        ClickTimbrePreset::Cowbell,
        ClickTimbrePreset::Rimshot,
        ClickTimbrePreset::Marimba,
        ClickTimbrePreset::CustomSample,
    ];
    for item in timbres {
        assert_eq!(ClickTimbrePreset::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
        assert!(item.base_frequency_hz(ClickAccentLevel::Downbeat) > 0.0);
        assert_eq!(item.base_frequency_hz(ClickAccentLevel::Mute), 0.0);
    }

    let modes = [
        CountInMode::Disabled,
        CountInMode::RecordOnly,
        CountInMode::AlwaysOnPlayAndRecord,
        CountInMode::SmartPickup,
    ];
    for item in modes {
        assert_eq!(CountInMode::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
    }

    let triggers = [
        CountInTriggerPolicy::FromTransportStart,
        CountInTriggerPolicy::FromPunchInPoint,
        CountInTriggerPolicy::FromLoopStart,
    ];
    for item in triggers {
        assert_eq!(CountInTriggerPolicy::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
    }

    let outputs = [
        MetronomeOutputKind::MainMonitor,
        MetronomeOutputKind::HeadphoneCue,
        MetronomeOutputKind::ExternalClickBus,
        MetronomeOutputKind::HardwareAudioOut,
        MetronomeOutputKind::MidiClockOut,
    ];
    for item in outputs {
        assert_eq!(MetronomeOutputKind::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
    }

    let ch_modes = [
        ChannelMode::Mono,
        ChannelMode::StereoPair,
        ChannelMode::DualMono,
    ];
    for item in ch_modes {
        assert_eq!(ChannelMode::from_code(item.code()), Some(item));
        assert!(!item.display_name().is_empty());
    }

    assert_eq!(ClickAccentLevel::from_code("unknown"), None);
    assert_eq!(ClickTimbrePreset::from_code("unknown"), None);
    assert_eq!(CountInMode::from_code("unknown"), None);
    assert_eq!(CountInTriggerPolicy::from_code("unknown"), None);
    assert_eq!(MetronomeOutputKind::from_code("unknown"), None);
    assert_eq!(ChannelMode::from_code("unknown"), None);
}

#[test]
fn accent_profile_validation_errors() {
    let ts = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let mut profile = ClickAccentProfile::default_for_time_signature(ts);
    profile.pattern.clear();
    assert_eq!(
        profile.validate(ts),
        Err(MetronomeClickError::EmptyAccentPattern)
    );

    profile.pattern = vec![ClickAccentLevel::Downbeat, ClickAccentLevel::Normal];
    assert_eq!(
        profile.validate(ts),
        Err(MetronomeClickError::AccentPatternLengthMismatch {
            required: 4,
            actual: 2
        })
    );

    profile.pattern = vec![ClickAccentLevel::Mute; 4];
    assert_eq!(
        profile.validate(ts),
        Err(MetronomeClickError::AccentPatternAllSilent)
    );

    profile = ClickAccentProfile::default_for_time_signature(ts);
    profile.subdivision = 5;
    assert_eq!(
        profile.validate(ts),
        Err(MetronomeClickError::InvalidSubdivision { value: 5 })
    );

    profile.subdivision = 2;
    profile.accent_gain_db = 9.0;
    assert!(matches!(
        profile.validate(ts),
        Err(MetronomeClickError::InvalidGainDb { .. })
    ));
}

#[test]
fn count_in_duration_and_state_policy() {
    let ts = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let count_in = CountInSpec {
        mode: CountInMode::RecordOnly,
        bars: 2,
        trigger: CountInTriggerPolicy::FromPunchInPoint,
        pre_roll_ms: 250.0,
        include_subdivision: false,
        lead_in_downbeat_only: false,
    };
    assert_eq!(count_in.validate(), Ok(()));
    assert_eq!(count_in.total_count_in_beats(ts), 8);
    let duration = count_in.total_count_in_duration_ms(ts, 120.0);
    assert_eq!(duration, Ok(4000.0));
    assert!(!count_in.is_active_for(PlaybackState::Stopped));
    assert!(!count_in.is_active_for(PlaybackState::Playing));
    assert!(count_in.is_active_for(PlaybackState::Recording));
    assert!(count_in.is_active_for(PlaybackState::CountIn));

    let disabled = CountInSpec {
        mode: CountInMode::Disabled,
        bars: 2,
        ..count_in.clone()
    };
    assert_eq!(disabled.total_count_in_beats(ts), 0);
    assert!(!disabled.is_active_for(PlaybackState::Recording));
}

#[test]
fn schedule_and_count_in_sample_offsets() {
    let mut spec = MetronomeClickSpec::default_studio();
    spec.accent_profile.subdivision = 2;
    spec.count_in.bars = 1;
    spec.count_in.include_subdivision = false;
    spec.count_in.lead_in_downbeat_only = false;

    let bar_events = spec.build_bar_schedule(0);
    assert!(bar_events.is_ok());
    let events = match bar_events {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    assert_eq!(events.len(), 8);
    assert_eq!(events[0].sample_offset, 0);
    assert_eq!(events[1].sample_offset, 12_000);
    assert_eq!(events[2].sample_offset, 24_000);
    assert_eq!(events[0].accent, ClickAccentLevel::Downbeat);
    assert_eq!(events[1].accent, ClickAccentLevel::Ghost);
    assert!(events[0].linear_gain() > events[1].linear_gain());

    let count_in_events = match spec.build_count_in_schedule() {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    assert_eq!(count_in_events.len(), 4);
    assert!(count_in_events.iter().all(|event| event.is_count_in));

    spec.count_in.lead_in_downbeat_only = true;
    let downbeat_only = match spec.build_count_in_schedule() {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    assert_eq!(downbeat_only.len(), 1);
    assert_eq!(downbeat_only[0].beat_index, 0);
}

#[test]
fn output_route_validation_and_pan_gains() {
    let route = ClickOutputRoute {
        bus_id: "cue_hp_1".to_string(),
        kind: MetronomeOutputKind::HeadphoneCue,
        channel_mode: ChannelMode::StereoPair,
        left_channel: 3,
        right_channel: 4,
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        latency_offset_ms: 10.0,
        separate_from_main: true,
    };
    assert_eq!(route.validate("main_out"), Ok(()));
    let (left, right) = route.stereo_linear_gains();
    assert!((left - right).abs() < 1e-9);
    assert_eq!(route.latency_offset_samples(48_000), Ok(480));

    let bad_cue = ClickOutputRoute {
        bus_id: "main_out".to_string(),
        ..route.clone()
    };
    assert_eq!(
        bad_cue.validate("main_out"),
        Err(MetronomeClickError::InvalidCueRouteConfig)
    );

    let bad_ch = ClickOutputRoute {
        left_channel: 4,
        right_channel: 4,
        ..route.clone()
    };
    assert_eq!(
        bad_ch.validate("main_out"),
        Err(MetronomeClickError::InvalidChannelPair {
            left_channel: 4,
            right_channel: 4
        })
    );

    let midi_route = ClickOutputRoute {
        bus_id: "midi_clk".to_string(),
        kind: MetronomeOutputKind::MidiClockOut,
        channel_mode: ChannelMode::Mono,
        left_channel: 0,
        right_channel: 0,
        gain_db: 0.0,
        pan: 0.0,
        muted: false,
        latency_offset_ms: -5.0,
        separate_from_main: true,
    };
    assert_eq!(midi_route.validate("main_out"), Ok(()));
    assert_eq!(midi_route.latency_offset_samples(48_000), Ok(-240));
}

#[test]
fn spec_validation_errors_are_simplified_chinese() {
    let mut spec = MetronomeClickSpec::default_studio();
    spec.schema_version = 99;
    let err = spec.validate();
    assert!(matches!(
        err,
        Err(MetronomeClickError::UnsupportedSchemaVersion { version: 99 })
    ));
    let text = match err {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(text.contains("版本"));

    spec = MetronomeClickSpec::default_studio();
    spec.config_id = "BadId".to_string();
    assert_eq!(spec.validate(), Err(MetronomeClickError::InvalidConfigId));

    spec = MetronomeClickSpec::default_studio();
    spec.routes[0].muted = true;
    assert_eq!(
        spec.validate(),
        Err(MetronomeClickError::NoActiveOutputRoute)
    );

    spec = MetronomeClickSpec::default_studio();
    let dup = spec.routes[0].clone();
    spec.routes.push(dup);
    assert_eq!(
        spec.validate(),
        Err(MetronomeClickError::DuplicateOutputRoute {
            bus_id: "main_out".to_string()
        })
    );

    let mut errors = vec![
        MetronomeClickError::EmptyConfigId,
        MetronomeClickError::EmptyOutputBus,
        MetronomeClickError::InvalidOutputBus,
        MetronomeClickError::InvalidTempoBpm,
        MetronomeClickError::InvalidSampleRate {
            sample_rate_hz: 12_345,
        },
        MetronomeClickError::InvalidCountInBars { bars: 12 },
        MetronomeClickError::InvalidPan { value: 2.0 },
        MetronomeClickError::InvalidPreRollMs { value_ms: 9000.0 },
        MetronomeClickError::InvalidLatencyOffsetMs { value_ms: 900.0 },
        MetronomeClickError::EmptyOutputRoutes,
        MetronomeClickError::TooManyOutputRoutes { count: 9 },
        MetronomeClickError::InvalidRouteMixGainDb {
            bus_id: "cue".to_string(),
            value_db: 12.0,
        },
        MetronomeClickError::InvalidSerializationFormat,
    ];
    for err_item in errors.drain(..) {
        let msg = err_item.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn kv_serialization_round_trip() {
    let mut spec = MetronomeClickSpec::default_studio();
    spec.config_id = "session_live_68".to_string();
    spec.tempo_bpm = 138.5;
    spec.sample_rate_hz = 96_000;
    spec.time_signature = TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    spec.accent_profile = ClickAccentProfile::default_for_time_signature(spec.time_signature);
    spec.accent_profile.subdivision = 2;
    spec.accent_profile.timbre = ClickTimbrePreset::Rimshot;
    spec.count_in = CountInSpec {
        mode: CountInMode::AlwaysOnPlayAndRecord,
        bars: 2,
        trigger: CountInTriggerPolicy::FromLoopStart,
        pre_roll_ms: 125.0,
        include_subdivision: true,
        lead_in_downbeat_only: false,
    };
    spec.routes.push(ClickOutputRoute {
        bus_id: "cue_drummer".to_string(),
        kind: MetronomeOutputKind::HeadphoneCue,
        channel_mode: ChannelMode::DualMono,
        left_channel: 5,
        right_channel: 6,
        gain_db: 2.0,
        pan: -0.25,
        muted: false,
        latency_offset_ms: -2.5,
        separate_from_main: true,
    });

    let serialized = spec.to_kv_string();
    let parsed = MetronomeClickSpec::from_kv_string(&serialized);
    assert_eq!(parsed, Ok(spec));

    assert_eq!(
        MetronomeClickSpec::from_kv_string("invalid_line"),
        Err(MetronomeClickError::InvalidSerializationFormat)
    );
    assert_eq!(
        MetronomeClickSpec::from_kv_string("schema_version=2\nroutes=\n"),
        Err(MetronomeClickError::UnsupportedSchemaVersion { version: 2 })
    );
}
