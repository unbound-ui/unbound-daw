use super::*;

fn param(id: u32, name: &str, unit: &str, val: f64, disp: &str, auto: bool) -> ParameterSnapshot {
    ParameterSnapshot {
        param_id: id,
        name: name.to_string(),
        unit: unit.to_string(),
        normalized_value: val,
        display_text: disp.to_string(),
        is_automatable: auto,
        is_bypass_param: false,
    }
}

fn rule(src: u32, dst: u32, curve: ParamCurveKind) -> ParamMappingRule {
    ParamMappingRule {
        source_param_id: src,
        target_param_id: dst,
        curve,
        source_min: 0.0,
        source_max: 1.0,
        target_min: 0.0,
        target_max: 1.0,
        default_fallback: 0.5,
        clamp_output: true,
        quantize_steps: 0,
    }
}

fn fx_desc(id: &str, name: &str, fmt: PluginFormat, ver: PluginVersion) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: id.to_string(),
        vendor: "AcousticaLab".to_string(),
        name: name.to_string(),
        format: fmt,
        kind: PluginKind::AudioEffect,
        version: ver,
        bus_layout: BusLayoutSpec {
            main_input: ChannelLayout::Stereo,
            main_output: ChannelLayout::Stereo,
            sidechain_inputs: 2,
            aux_outputs: 0,
            midi_inputs: 0,
            midi_outputs: 0,
        },
        param_count: 16,
        latency_samples: 256,
        supports_bypass: true,
        supports_state_chunk: true,
        original_path_hint: "plugins/eq_pro.vst3".to_string(),
    }
}

fn inst_desc(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: id.to_string(),
        vendor: "WaveSynth".to_string(),
        name: name.to_string(),
        format: PluginFormat::Clap,
        kind: PluginKind::Instrument,
        version: PluginVersion::new(2, 1, 0, 0),
        bus_layout: BusLayoutSpec::stereo_instrument(),
        param_count: 42,
        latency_samples: 128,
        supports_bypass: true,
        supports_state_chunk: true,
        original_path_hint: "plugins/poly_synth.clap".to_string(),
    }
}

fn make_entry(id: &str, trk: &str, idx: u32, payload: Vec<u8>) -> PlaceholderEntry {
    let desc = fx_desc(
        "com.acoustica.eq_pro",
        "EQ Pro",
        PluginFormat::Vst3,
        PluginVersion::new(1, 4, 2, 0),
    );
    let routing = RoutingContract::from_descriptor(&desc);
    let blob = StateBlob::new(StateEncoding::RawBinary, 1, desc.version, payload);
    PlaceholderEntry {
        placeholder_id: id.to_string(),
        original_descriptor: desc,
        missing_reason: MissingReason::BinaryNotInstalled,
        location: SlotLocation {
            track_id: trk.to_string(),
            insert_stage: InsertStage::PreFader,
            chain_index: idx,
        },
        lifecycle: PlaceholderLifecycle::ActivePlaceholder,
        state_blob: blob,
        parameter_snapshots: vec![
            param(1, "Gain", "dB", 0.5, "0.0 dB", true),
            param(2, "Freq", "Hz", 0.25, "250 Hz", true),
            param(3, "Q", "", 0.75, "4.0", false),
        ],
        automation_bindings: vec![AutomationBinding {
            binding_id: format!("auto_{id}_1"),
            param_id: 1,
            lane_id: format!("lane_{trk}_gain"),
            point_count: 12,
            preserved_during_placeholder: false,
        }],
        bypass_mode: BypassMode::HardPassThrough,
        routing_contract: routing,
        original_user_bypassed: false,
        original_user_wet_mix: 0.85,
        detected_at_tick: 100,
        last_probed_tick: 100,
        notes: "待恢复|包含=特殊字符\n第二行".to_string(),
        active_replacement_id: None,
        backup_state_blob: None,
        last_rollback_token: None,
    }
}

#[test]
fn plugin_version_parse_and_compatibility() {
    let v1 = PluginVersion::parse("1.4.2").unwrap_or(PluginVersion::new(0, 0, 0, 0));
    let v2 = PluginVersion::parse("1.5.0.3").unwrap_or(PluginVersion::new(0, 0, 0, 0));
    let v3 = PluginVersion::parse("2.0.0").unwrap_or(PluginVersion::new(0, 0, 0, 0));
    assert_eq!(v1.to_string(), "1.4.2");
    assert_eq!(v2.to_string(), "1.5.0.3");
    assert!(v2.is_backward_compatible_with(v1));
    assert!(!v1.is_backward_compatible_with(v2));
    assert!(!v3.is_backward_compatible_with(v1));
    assert!(PluginVersion::parse("").is_err());
    assert!(PluginVersion::parse("1.2.3.4.5").is_err());
    assert!(PluginVersion::parse("1.a.3").is_err());
}

#[test]
fn channel_layout_fold_and_compatibility() {
    assert!(ChannelLayout::Mono.is_lossless_compatible(ChannelLayout::Stereo));
    assert!(ChannelLayout::Stereo.is_lossless_compatible(ChannelLayout::Surround51));
    assert!(ChannelLayout::Surround51.requires_fold_down(ChannelLayout::Stereo));
    assert_eq!(ChannelLayout::Atmos714.channel_count(), 12);
    assert_eq!(ChannelLayout::Custom(16).as_str(), "custom:16");
    assert_eq!(ChannelLayout::from_count(6), ChannelLayout::Surround51);
}

#[test]
fn state_blob_integrity_and_chunk_round_trip() {
    let payload: Vec<u8> = (0..10_000).map(|i| (i % 251) as u8).collect();
    let blob = StateBlob::new(
        StateEncoding::Vst3ComponentController,
        2,
        PluginVersion::new(1, 2, 3, 0),
        payload.clone(),
    );
    assert!(blob.verify_integrity().is_ok());

    let chunks = blob.split_chunks(1024);
    assert_eq!(chunks.len(), 10);
    let rebuilt = StateBlob::reassemble_chunks(
        blob.encoding,
        blob.schema_version,
        blob.original_plugin_version,
        blob.digest,
        &chunks,
    );
    assert_eq!(rebuilt.ok().map(|b| b.bytes), Some(payload));

    let mut bad_order = chunks.clone();
    bad_order.swap(0, 1);
    assert!(matches!(
        StateBlob::reassemble_chunks(
            blob.encoding,
            blob.schema_version,
            blob.original_plugin_version,
            blob.digest,
            &bad_order
        ),
        Err(PlaceholderError::StateChunkOrderInvalid { .. })
    ));

    let missing = &chunks[..chunks.len() - 1];
    assert!(matches!(
        StateBlob::reassemble_chunks(
            blob.encoding,
            blob.schema_version,
            blob.original_plugin_version,
            blob.digest,
            missing
        ),
        Err(PlaceholderError::StateChunkMissing { .. })
    ));

    let mut tampered = blob;
    tampered.bytes[42] ^= 0xff;
    assert!(matches!(
        tampered.verify_integrity(),
        Err(PlaceholderError::StateDigestMismatch { .. })
    ));
}

#[test]
fn state_blob_empty_reassemble() {
    let blob = StateBlob::new(
        StateEncoding::RawBinary,
        1,
        PluginVersion::new(1, 0, 0, 0),
        Vec::new(),
    );
    let chunks = blob.split_chunks(512);
    assert!(chunks.is_empty());
    assert!(
        StateBlob::reassemble_chunks(
            blob.encoding,
            blob.schema_version,
            blob.original_plugin_version,
            blob.digest,
            &chunks,
        )
        .is_ok()
    );
}

#[test]
fn register_missing_validates_duplicates_and_limits() {
    let policy = PlaceholderPolicy {
        max_placeholders_per_project: 2,
        max_state_blob_bytes: 64,
        max_total_state_bytes: 100,
        ..PlaceholderPolicy::default()
    };
    let mut reg = PlaceholderRegistry::new(policy);

    assert!(
        reg.register_missing(make_entry("ph_1", "trk_1", 0, vec![1; 40]))
            .is_ok()
    );
    assert_eq!(reg.len(), 1);
    assert_eq!(
        reg.get("ph_1").map(|e| e.preserved_automation_count()),
        Some(1)
    );

    assert!(matches!(
        reg.register_missing(make_entry("ph_1", "trk_2", 0, vec![2; 10])),
        Err(PlaceholderError::DuplicatePlaceholder(_))
    ));
    assert!(matches!(
        reg.register_missing(make_entry("ph_2", "trk_1", 0, vec![2; 10])),
        Err(PlaceholderError::DuplicateSlotLocation(..))
    ));
    assert!(matches!(
        reg.register_missing(make_entry("ph_2", "trk_2", 0, vec![2; 80])),
        Err(PlaceholderError::StateBlobTooLarge { .. })
    ));
    assert!(matches!(
        reg.register_missing(make_entry("ph_2", "trk_2", 0, vec![2; 61])),
        Err(PlaceholderError::TotalStateQuotaExceeded { .. })
    ));
    assert!(
        reg.register_missing(make_entry("ph_2", "trk_2", 0, vec![2; 50]))
            .is_ok()
    );
    assert!(matches!(
        reg.register_missing(make_entry("ph_3", "trk_3", 0, vec![3; 5])),
        Err(PlaceholderError::PlaceholderLimitExceeded(_))
    ));
}

#[test]
fn bypass_evaluation_for_effect_and_instrument() {
    let mut fx = make_entry("ph_fx", "trk_fx", 0, vec![10, 20, 30]);
    fx.original_user_bypassed = true;
    fx.routing_contract.gain_trim_db = -6.0;
    let eval_hard = fx.evaluate_bypass();
    assert!(eval_hard.audio_pass_through);
    assert!(!eval_hard.output_silenced);
    assert!(eval_hard.sidechain_pass_through);
    assert!(eval_hard.user_bypass_preserved);
    assert_eq!(eval_hard.effective_latency_samples, 256);
    assert!((eval_hard.gain_linear - 0.50118723).abs() < 1e-4);

    fx.bypass_mode = BypassMode::MuteOutput;
    let eval_mute = fx.evaluate_bypass();
    assert!(!eval_mute.audio_pass_through);
    assert!(eval_mute.output_silenced);
    assert_eq!(eval_mute.gain_linear, 0.0);

    fx.bypass_mode = BypassMode::WetDryZeroLocked;
    assert!(fx.evaluate_bypass().audio_pass_through);

    let d = inst_desc("com.wavesynth.poly", "PolySynth");
    let mut inst = PlaceholderEntry {
        placeholder_id: "ph_inst".to_string(),
        original_descriptor: d.clone(),
        missing_reason: MissingReason::LicenseUnavailable,
        location: SlotLocation {
            track_id: "trk_midi".to_string(),
            insert_stage: InsertStage::PreFader,
            chain_index: 0,
        },
        lifecycle: PlaceholderLifecycle::ActivePlaceholder,
        state_blob: StateBlob::new(StateEncoding::FxpChunk, 1, d.version, vec![7, 8, 9]),
        parameter_snapshots: Vec::new(),
        automation_bindings: Vec::new(),
        bypass_mode: BypassMode::InstrumentSilencePassMidi,
        routing_contract: RoutingContract::from_descriptor(&d),
        original_user_bypassed: false,
        original_user_wet_mix: 1.0,
        detected_at_tick: 50,
        last_probed_tick: 50,
        notes: String::new(),
        active_replacement_id: None,
        backup_state_blob: None,
        last_rollback_token: None,
    };
    let ev = inst.evaluate_bypass();
    assert!(!ev.audio_pass_through && ev.output_silenced && ev.midi_thru);
    assert_eq!(ev.effective_latency_samples, 0);

    let mut reg = PlaceholderRegistry::new(PlaceholderPolicy::default());
    inst.bypass_mode = BypassMode::HardPassThrough;
    assert!(matches!(
        reg.register_missing(inst),
        Err(PlaceholderError::InvalidBypassMode { .. })
    ));
}

#[test]
fn lifecycle_transitions_enforce_state_machine() {
    let mut reg = PlaceholderRegistry::new(PlaceholderPolicy::default());
    assert!(
        reg.register_missing(make_entry("ph_life", "trk_1", 0, vec![1, 2, 3]))
            .is_ok()
    );
    assert!(
        reg.transition_lifecycle("ph_life", PlaceholderLifecycle::ProbePending, 110)
            .is_ok()
    );
    assert!(
        reg.transition_lifecycle("ph_life", PlaceholderLifecycle::CandidateMatched, 120)
            .is_ok()
    );
    assert!(matches!(
        reg.transition_lifecycle("ph_life", PlaceholderLifecycle::ReplacedByMapping, 130),
        Err(PlaceholderError::InvalidLifecycleTransition { .. })
    ));
    assert!(
        reg.transition_lifecycle("ph_life", PlaceholderLifecycle::PermanentlyRemoved, 140)
            .is_ok()
    );
    assert!(matches!(
        reg.transition_lifecycle("ph_life", PlaceholderLifecycle::ActivePlaceholder, 150),
        Err(PlaceholderError::InvalidLifecycleTransition { .. })
    ));
}

#[test]
fn candidate_matching_ranks_exact_upgrade_bridge_successor() {
    let mut reg = PlaceholderRegistry::new(PlaceholderPolicy::default());
    assert!(
        reg.register_missing(make_entry("ph_match", "trk_1", 0, vec![9, 9, 9]))
            .is_ok()
    );

    let catalog = vec![
        inst_desc("com.acoustica.synth", "Acoustica Synth"),
        fx_desc(
            "com.acoustica.eq_ultra",
            "EQ Ultra",
            PluginFormat::Vst3,
            PluginVersion::new(3, 0, 0, 0),
        ),
        fx_desc(
            "com.acoustica.eq_pro.clap",
            "EQ Pro",
            PluginFormat::Clap,
            PluginVersion::new(1, 4, 2, 0),
        ),
        fx_desc(
            "com.acoustica.eq_pro",
            "EQ Pro",
            PluginFormat::Vst3,
            PluginVersion::new(1, 8, 0, 0),
        ),
        fx_desc(
            "com.acoustica.eq_pro",
            "EQ Pro",
            PluginFormat::Vst3,
            PluginVersion::new(1, 4, 2, 0),
        ),
    ];
    let m = reg
        .find_candidates("ph_match", &catalog)
        .unwrap_or_default();
    assert_eq!(m.len(), 4);
    assert_eq!(m[0].confidence, MappingConfidence::ExactOriginal);
    assert_eq!(m[1].confidence, MappingConfidence::VersionUpgrade);
    assert_eq!(m[2].confidence, MappingConfidence::FormatBridge);
    assert_eq!(m[3].confidence, MappingConfidence::SameVendorSuccessor);
}

#[test]
fn param_mapping_curves_behave_accurately() {
    let linear = ParamMappingRule {
        source_param_id: 1,
        target_param_id: 10,
        curve: ParamCurveKind::Linear,
        source_min: 0.0,
        source_max: 1.0,
        target_min: -12.0,
        target_max: 12.0,
        default_fallback: 0.0,
        clamp_output: true,
        quantize_steps: 0,
    };
    assert!(linear.validate().is_ok());
    assert!((linear.map_value(0.5) - 0.0).abs() < 1e-9);
    assert!((linear.map_value(2.0) - 12.0).abs() < 1e-9);
    assert!((linear.map_value(f64::NAN) - 0.0).abs() < 1e-9);

    let inv = ParamMappingRule {
        curve: ParamCurveKind::Inverted,
        target_min: 0.0,
        target_max: 1.0,
        ..linear.clone()
    };
    assert!((inv.map_value(0.25) - 0.75).abs() < 1e-9);

    let exp_r = ParamMappingRule {
        curve: ParamCurveKind::Exponential,
        target_min: 0.0,
        target_max: 1.0,
        ..linear.clone()
    };
    assert!((exp_r.map_value(0.5) - 0.25).abs() < 1e-9);

    let log_r = ParamMappingRule {
        curve: ParamCurveKind::Logarithmic,
        target_min: 0.0,
        target_max: 1.0,
        ..linear.clone()
    };
    assert!(log_r.map_value(0.5) > 0.5);

    let step = ParamMappingRule {
        curve: ParamCurveKind::Stepped,
        target_min: 0.0,
        target_max: 1.0,
        quantize_steps: 4,
        ..linear
    };
    assert!((step.map_value(0.36) - 0.25).abs() < 1e-9);
}

#[test]
fn replacement_plan_commit_and_rollback_preserve_state_losslessly() {
    let orig = vec![0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03, 0x04];
    let mut reg = PlaceholderRegistry::new(PlaceholderPolicy::default());
    assert!(
        reg.register_missing(make_entry("ph_rep", "trk_1", 1, orig.clone()))
            .is_ok()
    );

    let src = fx_desc(
        "com.acoustica.eq_pro",
        "EQ Pro",
        PluginFormat::Vst3,
        PluginVersion::new(1, 4, 2, 0),
    );
    let mut dst = fx_desc(
        "com.acoustica.eq_pro.clap",
        "EQ Pro",
        PluginFormat::Clap,
        PluginVersion::new(1, 5, 0, 0),
    );
    dst.latency_samples = 512;

    let mapping = ReplacementMapping {
        mapping_id: "map_eq_1".to_string(),
        placeholder_id: "ph_rep".to_string(),
        source_descriptor: src,
        target_descriptor: dst,
        confidence: MappingConfidence::FormatBridge,
        state_transfer_mode: StateTransferMode::KeepBackupInSidecar,
        param_rules: vec![
            rule(1, 101, ParamCurveKind::Linear),
            rule(2, 102, ParamCurveKind::Exponential),
        ],
        channel_rules: vec![ChannelRemapRule {
            source_channel: 0,
            target_channel: 0,
        }],
        preserve_bypass_flag: true,
        preserve_wet_mix: true,
        require_latency_recompute: true,
        backup_original_state: true,
    };

    if let Ok(p) = reg.plan_replacement(&mapping) {
        assert_eq!(p.mapped_params.len(), 2);
        assert_eq!(p.unmapped_param_ids, vec![3]);
        assert_eq!(p.latency_delta_samples, 256);
        assert_eq!(p.preserved_automation_ids.len(), 1);
    } else {
        assert!(false);
    }

    let outcome = reg.commit_replacement(mapping, 200);
    let token = outcome
        .as_ref()
        .map(|o| o.rollback_token.clone())
        .unwrap_or_default();
    assert_eq!(
        reg.get("ph_rep").map(|e| e.lifecycle),
        Some(PlaceholderLifecycle::ReplacedByMapping)
    );
    assert!(matches!(
        reg.rollback_replacement("ph_rep", "wrong", 210),
        Err(PlaceholderError::RollbackTokenMismatch { .. })
    ));
    assert!(reg.rollback_replacement("ph_rep", &token, 220).is_ok());
    assert_eq!(
        reg.get("ph_rep").map(|e| e.state_blob.bytes.clone()),
        Some(orig)
    );
    assert!(reg.verify_all_states().is_ok());
}

#[test]
fn restore_original_and_snapshot_round_trip() {
    let payload = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0xaa, 0xbb, 0xcc];
    let mut reg = PlaceholderRegistry::new(PlaceholderPolicy::default());
    assert!(
        reg.register_missing(make_entry("ph_rt", "trk_vox", 2, payload.clone()))
            .is_ok()
    );

    let exported = reg.export_snapshot();
    let imported = PlaceholderRegistry::import_snapshot(PlaceholderPolicy::default(), &exported);
    assert!(imported.is_ok());
    if let Ok(mut restored) = imported {
        let e = restored.get("ph_rt");
        assert_eq!(e.map(|x| x.state_blob.bytes.clone()), Some(payload.clone()));
        assert_eq!(
            e.map(|x| x.notes.as_str()),
            Some("待恢复|包含=特殊字符\n第二行")
        );
        let found = fx_desc(
            "com.acoustica.eq_pro",
            "EQ Pro",
            PluginFormat::Vst3,
            PluginVersion::new(1, 4, 2, 0),
        );
        assert_eq!(
            restored
                .restore_original("ph_rt", &found, 300)
                .ok()
                .map(|b| b.bytes),
            Some(payload)
        );
        let sum = restored.summary();
        assert_eq!(sum.total_placeholders, 1);
        assert_eq!(sum.restored_count, 1);
        assert_eq!(sum.total_preserved_bytes, 8);
        assert_eq!(sum.total_preserved_automation, 1);
    }
}

#[test]
fn policy_forbids_lossy_channel_fold_and_missing_backup() {
    let src = fx_desc(
        "com.acoustica.eq_pro",
        "EQ Pro",
        PluginFormat::Vst3,
        PluginVersion::new(1, 4, 2, 0),
    );
    let mut dst_mono = fx_desc(
        "com.acoustica.eq_mono",
        "EQ Mono",
        PluginFormat::Vst3,
        PluginVersion::new(1, 0, 0, 0),
    );
    dst_mono.bus_layout.main_output = ChannelLayout::Mono;
    let mapping = ReplacementMapping {
        mapping_id: "map_fold".to_string(),
        placeholder_id: "ph_fold".to_string(),
        source_descriptor: src,
        target_descriptor: dst_mono,
        confidence: MappingConfidence::FunctionalEquivalent,
        state_transfer_mode: StateTransferMode::DropStateKeepParams,
        param_rules: Vec::new(),
        channel_rules: Vec::new(),
        preserve_bypass_flag: true,
        preserve_wet_mix: true,
        require_latency_recompute: true,
        backup_original_state: false,
    };
    assert!(matches!(
        mapping.validate(&PlaceholderPolicy::default()),
        Err(PlaceholderError::IncompatibleChannelLayout(..))
    ));
    let need_backup = PlaceholderPolicy {
        allow_lossy_channel_fold: true,
        require_backup_before_replace: true,
        ..PlaceholderPolicy::default()
    };
    assert!(matches!(
        mapping.validate(&need_backup),
        Err(PlaceholderError::PolicyViolation(_))
    ));
    let relaxed = PlaceholderPolicy {
        allow_lossy_channel_fold: true,
        require_backup_before_replace: false,
        ..PlaceholderPolicy::default()
    };
    assert!(mapping.validate(&relaxed).is_ok());
}

#[test]
fn error_display_messages_are_chinese_and_non_empty() {
    let errs = vec![
        PlaceholderError::EmptyField("plugin_id"),
        PlaceholderError::DuplicatePlaceholder("p1".to_string()),
        PlaceholderError::StateDigestMismatch {
            expected: 1,
            actual: 2,
        },
        PlaceholderError::InvalidLifecycleTransition {
            from: "a".to_string(),
            to: "b".to_string(),
        },
        PlaceholderError::BackupNotAvailable("p1".to_string()),
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
