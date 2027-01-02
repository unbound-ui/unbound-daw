use super::{
    AudioPortConfigInfo, AudioPortsConfigError, AudioPortsConfigPreset, AudioPortsConfigRegistry,
    ChannelPortKind, ConfigSwitchPhase, PortDirection, SilenceResetAction, clear_buffers_in_place,
    validate_preset,
};
use std::collections::BTreeMap;

fn stereo_preset(config_id: u32, name: &str) -> AudioPortsConfigPreset {
    AudioPortsConfigPreset::new(
        config_id,
        name,
        2,
        2,
        vec![AudioPortConfigInfo::new(
            1,
            "主输入",
            PortDirection::Input,
            ChannelPortKind::Stereo,
            true,
            Some(10),
        )],
        vec![AudioPortConfigInfo::new(
            10,
            "主输出",
            PortDirection::Output,
            ChannelPortKind::Stereo,
            true,
            Some(1),
        )],
    )
}

fn mono_to_stereo_preset(config_id: u32, name: &str) -> AudioPortsConfigPreset {
    AudioPortsConfigPreset::new(
        config_id,
        name,
        1,
        2,
        vec![
            AudioPortConfigInfo::new(
                1,
                "单声道输入",
                PortDirection::Input,
                ChannelPortKind::Mono,
                true,
                None,
            ),
            AudioPortConfigInfo::new(
                2,
                "侧链输入",
                PortDirection::Input,
                ChannelPortKind::Sidechain,
                false,
                None,
            ),
        ],
        vec![AudioPortConfigInfo::new(
            10,
            "立体声输出",
            PortDirection::Output,
            ChannelPortKind::Stereo,
            true,
            None,
        )],
    )
}

fn surround_preset(config_id: u32, name: &str) -> AudioPortsConfigPreset {
    AudioPortsConfigPreset::new(
        config_id,
        name,
        6,
        6,
        vec![AudioPortConfigInfo::new(
            1,
            "环绕输入",
            PortDirection::Input,
            ChannelPortKind::Surround51,
            true,
            Some(10),
        )],
        vec![AudioPortConfigInfo::new(
            10,
            "环绕输出",
            PortDirection::Output,
            ChannelPortKind::Surround51,
            true,
            Some(1),
        )],
    )
}

#[test]
fn enumerate_presets_preserves_insertion_order() {
    let mut registry = AudioPortsConfigRegistry::new();
    assert!(
        registry
            .register_preset(mono_to_stereo_preset(101, "单进双出"))
            .is_ok()
    );
    assert!(
        registry
            .register_preset(stereo_preset(102, "双进双出"))
            .is_ok()
    );
    assert!(
        registry
            .register_preset(surround_preset(103, "5.1 环绕"))
            .is_ok()
    );

    assert_eq!(registry.count(), 3);
    assert_eq!(registry.get_by_index(0).map(|p| p.config_id), Some(101));
    assert_eq!(registry.get_by_index(1).map(|p| p.config_id), Some(102));
    assert_eq!(registry.get_by_index(2).map(|p| p.config_id), Some(103));
    assert_eq!(registry.get_by_index(3), None);

    let enumerated: Vec<u32> = registry
        .enumerate_presets()
        .iter()
        .map(|p| p.config_id)
        .collect();
    assert_eq!(enumerated, vec![101, 102, 103]);
    assert!(registry.validate_all().is_ok());
}

#[test]
fn register_rejects_duplicate_config_id() {
    let mut registry = AudioPortsConfigRegistry::new();
    assert!(registry.register_preset(stereo_preset(7, "预设一")).is_ok());
    let err = registry.register_preset(stereo_preset(7, "预设二"));
    assert_eq!(err, Err(AudioPortsConfigError::DuplicateConfigId(7)));
}

#[test]
fn validate_rejects_empty_config_and_port_names() {
    let bad_cfg = stereo_preset(1, "   ");
    assert_eq!(
        validate_preset(&bad_cfg),
        Err(AudioPortsConfigError::EmptyConfigName(1))
    );

    let mut bad_port = stereo_preset(2, "正常名称");
    bad_port.input_ports[0].name = String::from("  ");
    assert_eq!(
        validate_preset(&bad_port),
        Err(AudioPortsConfigError::EmptyPortName {
            config_id: 2,
            port_id: 1,
        })
    );
}

#[test]
fn validate_rejects_duplicate_port_ids_and_direction_mismatch() {
    let mut dup = stereo_preset(3, "重复端口");
    dup.output_ports[0].port_id = 1;
    assert_eq!(
        validate_preset(&dup),
        Err(AudioPortsConfigError::DuplicatePortId {
            config_id: 3,
            port_id: 1,
        })
    );

    let mut wrong_dir = stereo_preset(4, "方向错误");
    wrong_dir.input_ports[0].direction = PortDirection::Output;
    assert_eq!(
        validate_preset(&wrong_dir),
        Err(AudioPortsConfigError::PortDirectionMismatch {
            config_id: 4,
            port_id: 1,
        })
    );
}

#[test]
fn validate_rejects_invalid_channel_counts() {
    let zero_preset = AudioPortsConfigPreset::new(
        5,
        "零声道",
        0,
        2,
        vec![AudioPortConfigInfo::new(
            1,
            "空输入",
            PortDirection::Input,
            ChannelPortKind::Custom(0),
            true,
            None,
        )],
        vec![AudioPortConfigInfo::new(
            10,
            "输出",
            PortDirection::Output,
            ChannelPortKind::Stereo,
            true,
            None,
        )],
    );
    assert_eq!(
        validate_preset(&zero_preset),
        Err(AudioPortsConfigError::ZeroChannelPort {
            config_id: 5,
            port_id: 1,
        })
    );

    let too_many_preset = AudioPortsConfigPreset::new(
        6,
        "超限声道",
        256,
        2,
        vec![AudioPortConfigInfo::new(
            1,
            "超宽输入",
            PortDirection::Input,
            ChannelPortKind::Custom(256),
            true,
            None,
        )],
        vec![AudioPortConfigInfo::new(
            10,
            "输出",
            PortDirection::Output,
            ChannelPortKind::Stereo,
            true,
            None,
        )],
    );
    assert_eq!(
        validate_preset(&too_many_preset),
        Err(AudioPortsConfigError::TooManyChannels {
            config_id: 6,
            port_id: 1,
            channels: 256,
            limit: 128,
        })
    );
}

#[test]
fn validate_rejects_multiple_main_ports_and_count_mismatch() {
    let mut multi_main = stereo_preset(8, "双主输入");
    multi_main.input_ports.push(AudioPortConfigInfo::new(
        2,
        "第二主输入",
        PortDirection::Input,
        ChannelPortKind::Stereo,
        true,
        None,
    ));
    assert_eq!(
        validate_preset(&multi_main),
        Err(AudioPortsConfigError::MultipleMainPorts {
            config_id: 8,
            direction: PortDirection::Input,
        })
    );

    let mut mismatch = stereo_preset(9, "主声道数不一致");
    mismatch.main_output_channels = 6;
    assert_eq!(
        validate_preset(&mismatch),
        Err(AudioPortsConfigError::MainChannelCountMismatch {
            config_id: 9,
            direction: PortDirection::Output,
            declared: 6,
            actual: 2,
        })
    );
}

#[test]
fn validate_rejects_invalid_in_place_pairs() {
    let mut missing_pair = stereo_preset(10, "配对缺失");
    missing_pair.input_ports[0].in_place_pair_id = Some(99);
    assert_eq!(
        validate_preset(&missing_pair),
        Err(AudioPortsConfigError::InvalidInPlacePair {
            config_id: 10,
            port_id: 1,
            pair_id: 99,
        })
    );

    let mut bad_pair_ch = mono_to_stereo_preset(11, "配对声道不匹配");
    bad_pair_ch.input_ports[0].in_place_pair_id = Some(10);
    assert_eq!(
        validate_preset(&bad_pair_ch),
        Err(AudioPortsConfigError::InPlaceChannelMismatch {
            config_id: 11,
            input_port_id: 1,
            output_port_id: 10,
        })
    );
}

#[test]
fn switch_plan_and_phase_guards() {
    let mut registry = AudioPortsConfigRegistry::new();
    assert!(registry.register_preset(stereo_preset(1, "立体声")).is_ok());
    assert!(
        registry
            .register_preset(surround_preset(2, "5.1 环绕"))
            .is_ok()
    );

    let first_plan = registry.select_config(1);
    assert!(first_plan.is_ok());
    if let Ok(plan) = first_plan {
        assert_eq!(plan.from_config_id, None);
        assert_eq!(plan.to_config_id, 1);
        assert_eq!(plan.next_main_in_channels, 2);
        assert_eq!(plan.next_main_out_channels, 2);
        assert!(plan.requires_silence_reset);
        assert_eq!(plan.reset_action, SilenceResetAction::FlushAndClearAll);
    }
    assert!(registry.pending_reset());

    registry.set_phase(ConfigSwitchPhase::ActiveStopped);
    assert_eq!(
        registry.select_config(2),
        Err(AudioPortsConfigError::SwitchRejectedWhileActive { config_id: 2 })
    );

    let active_plan = registry.plan_main_bus_switch(2);
    assert!(active_plan.is_ok());
    if let Ok(plan) = active_plan {
        assert!(plan.requires_deactivate);
        assert_eq!(plan.prev_main_in_channels, 2);
        assert_eq!(plan.next_main_in_channels, 6);
    }

    registry.set_phase(ConfigSwitchPhase::Processing);
    assert_eq!(
        registry.select_config(2),
        Err(AudioPortsConfigError::SwitchRejectedWhileProcessing { config_id: 2 })
    );

    registry.set_phase(ConfigSwitchPhase::Inactive);
    assert!(registry.select_config(2).is_ok());
    assert_eq!(registry.active_config_id(), Some(2));
    assert_eq!(registry.history().len(), 2);
}

#[test]
fn silence_reset_clears_and_verifies_buffers() {
    let mut registry = AudioPortsConfigRegistry::new();
    assert!(registry.register_preset(stereo_preset(1, "立体声")).is_ok());
    assert!(registry.select_config(1).is_ok());
    assert!(registry.pending_reset());

    let mut inputs = BTreeMap::new();
    inputs.insert(1, vec![vec![0.25f32, -0.5f32], vec![0.1f32, 0.0f32]]);
    let mut outputs = BTreeMap::new();
    outputs.insert(10, vec![vec![0.0f32, 0.0f32], vec![0.0f32, 0.0f32]]);

    let fail = registry.verify_and_complete_silence_reset(&inputs, &outputs, 64, 1e-6);
    assert!(matches!(
        fail,
        Err(AudioPortsConfigError::BufferNotSilent {
            port_id: 1,
            channel: 0,
            ..
        })
    ));
    assert!(registry.pending_reset());

    let cleared = clear_buffers_in_place(&mut inputs) + clear_buffers_in_place(&mut outputs);
    assert_eq!(cleared, 4);

    let report = registry.verify_and_complete_silence_reset(&inputs, &outputs, 64, 1e-6);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.is_silent_verified);
        assert_eq!(r.cleared_channel_count, 4);
        assert_eq!(r.tail_frames_discarded, 64);
        assert!(r.cleared_input_ports.contains(&1));
        assert!(r.cleared_output_ports.contains(&10));
    }
    assert!(!registry.pending_reset());
}

#[test]
fn error_display_messages_are_chinese() {
    let msg = AudioPortsConfigError::PresetNotFound(42).to_string();
    assert!(msg.contains("未找到声道配置预设"));
    assert!(msg.contains("42"));
    let empty = AudioPortsConfigError::EmptyPresetList.to_string();
    assert!(empty.contains("不能为空"));
}
