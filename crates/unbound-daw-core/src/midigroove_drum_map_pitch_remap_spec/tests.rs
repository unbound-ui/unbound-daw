use std::collections::{BTreeMap, BTreeSet};

use super::{
    ChannelRoutingMode, CollisionPolicy, DrumMapEntry, DrumMapSpec, DrumRemapError, MidiNoteInput,
    OutputRouteKey, RouteOutcome, RoutedDrumNote, UnmappedPitchPolicy, apply_velocity_offset,
    compile_drum_map, gm_percussion_channel, gm_standard_drum_map, max_entry_count,
    max_output_ports, midi_pitch_max, snap_tick_to_grid, validate_drum_map,
};

fn base_entry(input_pitch: u8, output_pitch: u8, label: &str) -> DrumMapEntry {
    DrumMapEntry {
        input_pitch,
        output_pitch,
        label: label.to_string(),
        channel_mode: ChannelRoutingMode::ForceGmPercussion,
        output_port: 0,
        velocity_min: 1,
        velocity_max: 127,
        velocity_offset: 0,
        choke_group: None,
        muted: false,
        solo: false,
        quantize_grid_ticks: None,
    }
}

#[test]
fn gm_preset_validates_and_audits_cleanly() {
    let spec = gm_standard_drum_map();
    let audit = validate_drum_map(&spec);
    assert!(audit.is_ok());
    if let Ok(report) = audit {
        assert_eq!(report.entry_count, 10);
        assert_eq!(report.active_count, 10);
        assert_eq!(report.muted_count, 0);
        assert_eq!(report.solo_count, 0);
        assert_eq!(report.output_collision_count, 0);
        assert!(report.used_ports.contains(&0));
        assert!(report.used_channels.contains(&gm_percussion_channel()));
        assert_eq!(report.choke_groups.get(&1).map(BTreeSet::len), Some(3));
    }
    assert_eq!(max_entry_count(), 128);
    assert_eq!(max_output_ports(), 15);
    assert_eq!(midi_pitch_max(), 127);
}

#[test]
fn rejects_duplicate_input_pitch() {
    let spec = DrumMapSpec {
        map_name: "重复输入测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::PassThrough,
        port_allowed_channels: BTreeMap::new(),
        entries: vec![base_entry(36, 36, "底鼓甲"), base_entry(36, 38, "底鼓乙")],
    };
    let res = validate_drum_map(&spec);
    assert_eq!(
        res,
        Err(DrumRemapError::DuplicateInputPitch { input_pitch: 36 })
    );
}

#[test]
fn rejects_or_allows_output_pitch_collision() {
    let mut spec = DrumMapSpec {
        map_name: "输出冲突测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::Drop,
        port_allowed_channels: BTreeMap::new(),
        entries: vec![base_entry(36, 35, "原底鼓"), base_entry(37, 35, "副底鼓")],
    };
    let rejected = validate_drum_map(&spec);
    assert_eq!(
        rejected,
        Err(DrumRemapError::OutputPitchCollision {
            output_key: OutputRouteKey {
                port_id: 0,
                channel: 10,
                pitch: 35,
            },
            first_input: 36,
            second_input: 37,
        })
    );

    spec.allow_duplicate_outputs = CollisionPolicy::AllowMerge;
    let compiled = compile_drum_map(&spec);
    assert!(compiled.is_ok());
    if let Ok(map) = compiled {
        assert_eq!(map.audit().output_collision_count, 1);
        let inputs = map.inverse_lookup_inputs(OutputRouteKey {
            port_id: 0,
            channel: 10,
            pitch: 35,
        });
        assert_eq!(inputs, vec![36, 37]);
    }
}

#[test]
fn rejects_choke_group_spanning_different_ports() {
    let mut hi_hat_open = base_entry(46, 46, "开放踩镲");
    hi_hat_open.choke_group = Some(2);
    hi_hat_open.output_port = 1;

    let mut hi_hat_closed = base_entry(42, 42, "闭合踩镲");
    hi_hat_closed.choke_group = Some(2);
    hi_hat_closed.output_port = 0;

    let spec = DrumMapSpec {
        map_name: "止音组跨端口测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::Drop,
        port_allowed_channels: BTreeMap::new(),
        entries: vec![hi_hat_closed, hi_hat_open],
    };
    assert_eq!(
        validate_drum_map(&spec),
        Err(DrumRemapError::ChokeGroupPortConflict {
            group: 2,
            first_port: 0,
            second_port: 1,
        })
    );
}

#[test]
fn enforces_port_channel_allowlist() {
    let mut allowed = BTreeMap::new();
    let mut ch_set = BTreeSet::new();
    ch_set.insert(10);
    allowed.insert(0, ch_set);

    let mut entry = base_entry(38, 40, "军鼓");
    entry.channel_mode = ChannelRoutingMode::FixedChannel(4);

    let spec = DrumMapSpec {
        map_name: "端口通道白名单测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::PassThrough,
        port_allowed_channels: allowed,
        entries: vec![entry],
    };
    assert_eq!(
        validate_drum_map(&spec),
        Err(DrumRemapError::ChannelNotAllowedForPort {
            port_id: 0,
            channel: 4,
        })
    );
}

#[test]
fn routes_notes_with_remap_velocity_and_quantize() {
    let mut kick = base_entry(36, 60, "采样底鼓");
    kick.channel_mode = ChannelRoutingMode::FixedChannel(11);
    kick.output_port = 2;
    kick.velocity_min = 20;
    kick.velocity_max = 120;
    kick.velocity_offset = 15;
    kick.quantize_grid_ticks = Some(240);

    let mut snare = base_entry(38, 62, "静音军鼓");
    snare.muted = true;

    let spec = DrumMapSpec {
        map_name: "重映射与量化路由测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::Drop,
        port_allowed_channels: BTreeMap::new(),
        entries: vec![kick, snare],
    };

    let compiled = compile_drum_map(&spec);
    assert!(compiled.is_ok());
    if let Ok(map) = compiled {
        let batch = vec![
            MidiNoteInput {
                pitch: 36,
                velocity: 100,
                channel: 1,
                tick: 370,
            },
            MidiNoteInput {
                pitch: 36,
                velocity: 10,
                channel: 1,
                tick: 480,
            },
            MidiNoteInput {
                pitch: 38,
                velocity: 90,
                channel: 1,
                tick: 500,
            },
            MidiNoteInput {
                pitch: 70,
                velocity: 80,
                channel: 1,
                tick: 600,
            },
        ];
        let outcomes = map.route_batch(&batch);
        assert_eq!(
            outcomes,
            Ok(vec![
                RouteOutcome::Routed(RoutedDrumNote {
                    source_pitch: 36,
                    output_pitch: 60,
                    output_port: 2,
                    output_channel: 11,
                    output_velocity: 115,
                    tick: 370,
                    quantized_tick: 480,
                    choke_group: None,
                }),
                RouteOutcome::SuppressedVelocityGate {
                    input_pitch: 36,
                    velocity: 10,
                },
                RouteOutcome::SuppressedMuted { input_pitch: 38 },
                RouteOutcome::SuppressedUnmapped { input_pitch: 70 },
            ])
        );
    }
}

#[test]
fn solo_suppresses_non_solo_entries_and_velocity_clamps() {
    let mut hat = base_entry(42, 42, "独奏踩镲");
    hat.solo = true;
    let kick = base_entry(36, 36, "非独奏底鼓");

    let spec = DrumMapSpec {
        map_name: "独奏路由测试".to_string(),
        default_port: 0,
        default_channel: 10,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::Reject,
        port_allowed_channels: BTreeMap::new(),
        entries: vec![hat, kick],
    };

    let compiled = compile_drum_map(&spec);
    assert!(compiled.is_ok());
    if let Ok(map) = compiled {
        let suppressed = map.route_note(MidiNoteInput {
            pitch: 36,
            velocity: 90,
            channel: 10,
            tick: 0,
        });
        assert_eq!(
            suppressed,
            Ok(RouteOutcome::SuppressedSolo { input_pitch: 36 })
        );

        let missing = map.route_note(MidiNoteInput {
            pitch: 80,
            velocity: 90,
            channel: 10,
            tick: 0,
        });
        assert_eq!(
            missing,
            Err(DrumRemapError::MissingMapping { input_pitch: 80 })
        );
    }

    assert_eq!(apply_velocity_offset(120, 40), 127);
    assert_eq!(apply_velocity_offset(10, -50), 1);
    assert_eq!(snap_tick_to_grid(119, 240), 0);
    assert_eq!(snap_tick_to_grid(120, 240), 240);
    assert_eq!(snap_tick_to_grid(123, 0), 123);
}

#[test]
fn error_display_messages_are_chinese() {
    let err = DrumRemapError::EmptyMapName;
    assert_eq!(err.to_string(), "鼓组映射名称不能为空");

    let err_pitch = DrumRemapError::InvalidInputPitch { pitch: 128 };
    assert!(err_pitch.to_string().contains("超出合法范围"));

    let err_ch = DrumRemapError::InvalidChannel {
        input_pitch: 36,
        channel: 17,
    };
    assert!(err_ch.to_string().contains("输出通道"));
}
