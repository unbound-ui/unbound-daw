use super::*;

fn stereo_preset(config_id: u32, name: &str) -> AudioPortsConfigPreset {
    let main_in = AudioPortSpec::new(
        10,
        "Main In",
        PortDirection::Input,
        AudioPortType::Stereo,
        2,
        true,
    )
    .with_in_place_pair(20);
    let main_out = AudioPortSpec::new(
        20,
        "Main Out",
        PortDirection::Output,
        AudioPortType::Stereo,
        2,
        true,
    )
    .with_in_place_pair(10);
    AudioPortsConfigPreset {
        config_id,
        name: name.to_string(),
        input_ports: vec![main_in],
        output_ports: vec![main_out],
        has_main_input: true,
        has_main_output: true,
        main_input_channel_count: 2,
        main_output_channel_count: 2,
        main_input_port_type: Some(AudioPortType::Stereo),
        main_output_port_type: Some(AudioPortType::Stereo),
    }
}

fn surround_51_preset(config_id: u32, name: &str) -> AudioPortsConfigPreset {
    let main_in = AudioPortSpec::new(
        10,
        "Main In",
        PortDirection::Input,
        AudioPortType::Stereo,
        2,
        true,
    );
    let sc_in = AudioPortSpec::new(
        11,
        "Sidechain",
        PortDirection::Input,
        AudioPortType::Mono,
        1,
        false,
    );
    let main_out = AudioPortSpec::new(
        20,
        "Main Out",
        PortDirection::Output,
        AudioPortType::Surround51,
        6,
        true,
    );
    AudioPortsConfigPreset {
        config_id,
        name: name.to_string(),
        input_ports: vec![main_in, sc_in],
        output_ports: vec![main_out],
        has_main_input: true,
        has_main_output: true,
        main_input_channel_count: 2,
        main_output_channel_count: 6,
        main_input_port_type: Some(AudioPortType::Stereo),
        main_output_port_type: Some(AudioPortType::Surround51),
    }
}

#[test]
fn register_enumerate_and_query_presets() {
    let mut catalog = match AudioPortsConfigCatalog::new(ConfigSelectionPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(catalog.register_preset(stereo_preset(1, "Stereo")).is_ok());
    assert!(
        catalog
            .register_preset(surround_51_preset(2, "Stereo to 5.1"))
            .is_ok()
    );
    let list = catalog.enumerate_presets();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].config_id, 1);
    assert_eq!(list[1].config_id, 2);
    assert!(catalog.find_by_name("Stereo to 5.1").is_some());
    let matched = catalog.find_by_main_channels(Some(2), Some(6));
    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].config_id, 2);
    let report = match catalog.build_report() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.preset_count, 2);
    assert_eq!(report.total_input_ports, 3);
    assert_eq!(report.total_output_ports, 2);
    assert_eq!(report.max_input_channels, 3);
    assert_eq!(report.max_output_channels, 6);
    assert_eq!(report.presets_with_main_input, 2);
    assert_eq!(report.presets_with_main_output, 2);
}

#[test]
fn reject_duplicate_id_and_name() {
    let mut catalog = match AudioPortsConfigCatalog::new(ConfigSelectionPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(catalog.register_preset(stereo_preset(1, "Stereo")).is_ok());
    let dup_id = catalog.register_preset(stereo_preset(1, "Other"));
    assert_eq!(
        dup_id,
        Err(AudioPortsConfigError::DuplicateConfigId { config_id: 1 })
    );
    let dup_name = catalog.register_preset(stereo_preset(2, "Stereo"));
    assert_eq!(
        dup_name,
        Err(AudioPortsConfigError::DuplicateConfigName {
            name: "Stereo".to_string()
        })
    );
}

#[test]
fn reject_invalid_main_port_and_channel_mismatch() {
    let catalog = match AudioPortsConfigCatalog::new(ConfigSelectionPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bad_type = stereo_preset(3, "BadType");
    bad_type.input_ports[0].channel_count = 4;
    assert_eq!(
        catalog.validate_preset(&bad_type),
        Err(AudioPortsConfigError::PortTypeChannelMismatch {
            config_id: 3,
            port_id: 10,
            port_type: AudioPortType::Stereo,
            expected: 2,
            actual: 4,
        })
    );

    let mut bad_main = stereo_preset(4, "BadMain");
    bad_main.main_output_channel_count = 6;
    assert_eq!(
        catalog.validate_preset(&bad_main),
        Err(AudioPortsConfigError::MainPortMetadataMismatch {
            config_id: 4,
            direction: PortDirection::Output,
            field: "main_channel_count",
        })
    );

    let mut multi_main = stereo_preset(5, "MultiMain");
    multi_main.input_ports.push(AudioPortSpec::new(
        12,
        "Second Main",
        PortDirection::Input,
        AudioPortType::Mono,
        1,
        true,
    ));
    assert_eq!(
        catalog.validate_preset(&multi_main),
        Err(AudioPortsConfigError::MultipleMainPorts {
            config_id: 5,
            direction: PortDirection::Input,
        })
    );
}

#[test]
fn reject_asymmetric_in_place_pair() {
    let catalog = match AudioPortsConfigCatalog::new(ConfigSelectionPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut bad_pair = stereo_preset(6, "Asymmetric");
    bad_pair.output_ports[0].in_place_pair_id = None;
    assert_eq!(
        catalog.validate_preset(&bad_pair),
        Err(AudioPortsConfigError::InPlacePairAsymmetric {
            config_id: 6,
            port_id: 10,
            pair_id: 20,
        })
    );
}

#[test]
fn host_switch_requires_inactive_and_tracks_revision() {
    let mut catalog = match AudioPortsConfigCatalog::new(ConfigSelectionPolicy::default()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(catalog.register_preset(stereo_preset(1, "Stereo")).is_ok());
    assert!(
        catalog
            .register_preset(surround_51_preset(2, "5.1"))
            .is_ok()
    );

    assert_eq!(
        catalog.validate_and_prepare_switch(PluginActivityState::ActiveProcessing, 1, true),
        Err(AudioPortsConfigError::PluginMustBeInactive {
            state: PluginActivityState::ActiveProcessing,
        })
    );
    assert_eq!(
        catalog.validate_and_prepare_switch(PluginActivityState::Inactive, 1, false),
        Err(AudioPortsConfigError::PluginSelectUnsupported)
    );

    let plan1 = match catalog.validate_and_prepare_switch(PluginActivityState::Inactive, 1, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(!plan1.is_noop);
    assert!(plan1.rescan_audio_ports);
    assert!(plan1.rebuild_audio_buffers);
    let entry1 = match catalog.commit_switch(&plan1, 1000) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(entry1.revision, 1);
    assert_eq!(catalog.current_config().map(|p| p.config_id), Some(1));

    let noop_plan =
        match catalog.validate_and_prepare_switch(PluginActivityState::Inactive, 1, true) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert!(noop_plan.is_noop);
    assert!(!noop_plan.rescan_audio_ports);

    assert_eq!(
        catalog.commit_switch(&plan1, 1001),
        Err(AudioPortsConfigError::RevisionMismatch {
            expected: 0,
            actual: 1,
        })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = AudioPortsConfigError::PluginMustBeInactive {
        state: PluginActivityState::ActiveStopped,
    };
    let text = err.to_string();
    assert!(text.contains("仅允许在插件未激活状态切换端口配置"));
    let err2 = AudioPortsConfigError::MissingRequiredMainOutput { config_id: 9 };
    assert!(err2.to_string().contains("缺少策略要求的主输出端口"));
}

#[test]
fn reject_invalid_policy_and_missing_required_main_output() {
    let bad_policy = ConfigSelectionPolicy {
        max_presets: 0,
        ..ConfigSelectionPolicy::default()
    };
    assert!(AudioPortsConfigCatalog::new(bad_policy).is_err());

    let strict_policy = ConfigSelectionPolicy {
        require_main_output: true,
        ..ConfigSelectionPolicy::default()
    };
    let mut catalog = match AudioPortsConfigCatalog::new(strict_policy) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let no_main_out = AudioPortsConfigPreset {
        config_id: 7,
        name: "InputOnly".to_string(),
        input_ports: vec![AudioPortSpec::new(
            1,
            "In",
            PortDirection::Input,
            AudioPortType::Mono,
            1,
            true,
        )],
        output_ports: Vec::new(),
        has_main_input: true,
        has_main_output: false,
        main_input_channel_count: 1,
        main_output_channel_count: 0,
        main_input_port_type: Some(AudioPortType::Mono),
        main_output_port_type: None,
    };
    assert_eq!(
        catalog.register_preset(no_main_out),
        Err(AudioPortsConfigError::MissingRequiredMainOutput { config_id: 7 })
    );
}
