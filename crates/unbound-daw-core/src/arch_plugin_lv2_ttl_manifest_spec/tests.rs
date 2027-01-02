use super::*;

fn sample_uri(suffix: &str) -> Result<Lv2Uri, Lv2ManifestError> {
    Lv2Uri::parse(&format!("urn:unbound-daw:lv2:{suffix}"))
}

fn sample_host() -> Lv2HostCapabilities {
    let mut supported_features = BTreeSet::new();
    supported_features.insert(String::from("urn:lv2:feature:urid-map"));
    supported_features.insert(String::from("urn:lv2:feature:bounded-block-length"));
    Lv2HostCapabilities {
        supported_features,
        max_ports: 64,
        allow_unstable_version: false,
        allow_atom_ports: true,
        allow_cv_ports: true,
    }
}

fn sample_bundle_and_plugin() -> Result<(Lv2Manifest, Lv2PluginDescriptor), Lv2ManifestError> {
    let bundle_uri = sample_uri("bundle:demo")?;
    let plugin_uri = sample_uri("plugin:gain")?;
    let mut manifest = Lv2Manifest::new(bundle_uri);
    let mut see_also_files = BTreeSet::new();
    see_also_files.insert(String::from("gain.ttl"));
    manifest.insert_entry(Lv2BundleEntry {
        plugin_uri: plugin_uri.clone(),
        binary_path: String::from("gain.so"),
        see_also_files,
        version: Lv2Version {
            minor_version: 2,
            micro_version: 4,
        },
    })?;
    let descriptor = Lv2PluginDescriptor {
        uri: plugin_uri,
        name: String::from("增益处理器"),
        binary_path: String::from("gain.so"),
        version: Lv2Version {
            minor_version: 2,
            micro_version: 4,
        },
        ports: vec![
            Lv2PortSpec {
                index: 1,
                symbol: String::from("audio_out"),
                name: String::from("音频输出"),
                direction: Lv2PortDirection::Output,
                class: Lv2PortClass::Audio,
                control_bounds: None,
            },
            Lv2PortSpec {
                index: 0,
                symbol: String::from("audio_in"),
                name: String::from("音频输入"),
                direction: Lv2PortDirection::Input,
                class: Lv2PortClass::Audio,
                control_bounds: None,
            },
            Lv2PortSpec {
                index: 2,
                symbol: String::from("gain_db"),
                name: String::from("增益"),
                direction: Lv2PortDirection::Input,
                class: Lv2PortClass::Control,
                control_bounds: Some(Lv2ControlBounds {
                    minimum: -24.0,
                    maximum: 24.0,
                    default_value: 0.0,
                }),
            },
        ],
        features: vec![
            Lv2FeatureDecl {
                uri: Lv2Uri::parse("urn:lv2:feature:urid-map")?,
                required: true,
            },
            Lv2FeatureDecl {
                uri: Lv2Uri::parse("urn:lv2:feature:thread-safe-restore")?,
                required: false,
            },
        ],
    };
    Ok((manifest, descriptor))
}

#[test]
fn valid_manifest_and_descriptor_pass() -> Result<(), Lv2ManifestError> {
    let (manifest, descriptor) = sample_bundle_and_plugin()?;
    let host = sample_host();
    let report = validate_plugin_against_manifest(&manifest, &descriptor, &host)?;
    assert_eq!(report.port_count, 3);
    assert_eq!(report.input_ports, 2);
    assert_eq!(report.output_ports, 1);
    assert_eq!(report.port_counts_by_class.get("AudioPort"), Some(&2));
    assert_eq!(report.port_counts_by_class.get("ControlPort"), Some(&1));
    assert_eq!(report.required_features.len(), 1);
    assert_eq!(report.optional_features.len(), 1);
    assert_eq!(report.missing_optional_features.len(), 1);
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].severity, Lv2DiagnosticSeverity::Info);
    assert_eq!(report.diagnostics[0].code, "LV2_FEATURE_OPTIONAL_MISSING");
    assert_ne!(report.fingerprint_fnv1a64, 0);
    Ok(())
}

#[test]
fn uri_parsing_accepts_and_rejects_correctly() {
    let http_uri = format!("{}{}", concat!("http:", "/", "/"), "example.org/lv2/eq");
    assert!(Lv2Uri::parse(&http_uri).is_ok());
    let https_uri = format!("{}{}", concat!("https:", "/", "/"), "example.org/lv2/comp");
    assert!(Lv2Uri::parse(&https_uri).is_ok());
    assert!(Lv2Uri::parse("urn:unbound-daw:lv2:delay").is_ok());
    assert!(matches!(Lv2Uri::parse(""), Err(Lv2ManifestError::EmptyUri)));
    assert!(matches!(
        Lv2Uri::parse("ftp:example.org/plugin"),
        Err(Lv2ManifestError::UnsupportedUriScheme { .. })
    ));
    assert!(matches!(
        Lv2Uri::parse("urn:bad"),
        Err(Lv2ManifestError::MalformedUri { .. })
    ));
    assert!(matches!(
        Lv2Uri::parse("urn:bad:has space"),
        Err(Lv2ManifestError::MalformedUri { .. })
    ));
}

#[test]
fn manifest_binding_rejects_missing_entry_and_traversal() -> Result<(), Lv2ManifestError> {
    let (manifest, mut descriptor) = sample_bundle_and_plugin()?;
    let host = sample_host();

    let mut bad_manifest = Lv2Manifest::new(sample_uri("bundle:bad")?);
    let err = bad_manifest.insert_entry(Lv2BundleEntry {
        plugin_uri: sample_uri("plugin:bad")?,
        binary_path: String::from("../escape.so"),
        see_also_files: BTreeSet::new(),
        version: Lv2Version {
            minor_version: 0,
            micro_version: 2,
        },
    });
    assert!(matches!(
        err,
        Err(Lv2ManifestError::BinaryPathInvalid { .. })
    ));

    descriptor.binary_path = String::from("other.so");
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::BinaryPathMismatch { .. })
    ));

    descriptor.uri = sample_uri("plugin:unregistered")?;
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::MissingManifestEntry { .. })
    ));
    Ok(())
}

#[test]
fn version_mismatch_and_unstable_policy() -> Result<(), Lv2ManifestError> {
    let (mut manifest, mut descriptor) = sample_bundle_and_plugin()?;
    let mut host = sample_host();

    descriptor.version = Lv2Version {
        minor_version: 2,
        micro_version: 6,
    };
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::VersionMismatch { .. })
    ));

    let unstable = Lv2Version {
        minor_version: 1,
        micro_version: 2,
    };
    descriptor.version = unstable;
    if let Some(entry) = manifest.entries.get_mut(descriptor.uri.as_str()) {
        entry.version = unstable;
    }
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::UnstableVersionRejected { .. })
    ));

    host.allow_unstable_version = true;
    let report = validate_plugin_against_manifest(&manifest, &descriptor, &host)?;
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.code == "LV2_VERSION_UNSTABLE"
                && d.severity == Lv2DiagnosticSeverity::Warning)
    );
    Ok(())
}

#[test]
fn port_contiguity_duplicate_symbol_and_bounds_checks() -> Result<(), Lv2ManifestError> {
    let (manifest, mut descriptor) = sample_bundle_and_plugin()?;
    let host = sample_host();

    descriptor.ports[2].index = 5;
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::PortIndexNotContiguous {
            want: 2,
            actual: 5,
            ..
        })
    ));

    descriptor.ports[2].index = 1;
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::DuplicatePortIndex { index: 1, .. })
    ));

    descriptor.ports[2].index = 2;
    descriptor.ports[2].symbol = String::from("audio_in");
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::DuplicatePortSymbol { .. })
    ));

    descriptor.ports[2].symbol = String::from("9bad-symbol");
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::InvalidPortSymbol { .. })
    ));

    descriptor.ports[2].symbol = String::from("gain_db");
    descriptor.ports[2].control_bounds = Some(Lv2ControlBounds {
        minimum: 10.0,
        maximum: 5.0,
        default_value: 7.0,
    });
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::InvalidControlBounds { .. })
    ));
    Ok(())
}

#[test]
fn feature_conflict_and_missing_required_rejected() -> Result<(), Lv2ManifestError> {
    let (manifest, mut descriptor) = sample_bundle_and_plugin()?;
    let host = sample_host();

    descriptor.features.push(Lv2FeatureDecl {
        uri: Lv2Uri::parse("urn:lv2:feature:urid-map")?,
        required: false,
    });
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::ConflictingFeatureDeclaration { .. })
    ));

    descriptor.features.pop();
    descriptor.features.push(Lv2FeatureDecl {
        uri: Lv2Uri::parse("urn:lv2:feature:missing-req")?,
        required: true,
    });
    assert!(matches!(
        validate_plugin_against_manifest(&manifest, &descriptor, &host),
        Err(Lv2ManifestError::MissingRequiredFeature { .. })
    ));
    Ok(())
}

#[test]
fn registry_audit_and_fingerprint_determinism() -> Result<(), Lv2ManifestError> {
    let (manifest, descriptor_a) = sample_bundle_and_plugin()?;
    let host = sample_host();
    let report_a = validate_plugin_against_manifest(&manifest, &descriptor_a, &host)?;

    let mut descriptor_b = descriptor_a.clone();
    descriptor_b.ports.reverse();
    let report_b = validate_plugin_against_manifest(&manifest, &descriptor_b, &host)?;
    assert_eq!(report_a.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);

    let mut registry = Lv2ManifestRegistry::new(manifest.bundle_uri.clone());
    registry.register(descriptor_a)?;
    let bad_uri = sample_uri("plugin:orphan")?;
    registry.register(Lv2PluginDescriptor {
        uri: bad_uri.clone(),
        name: String::from("未登记插件"),
        binary_path: String::from("orphan.so"),
        version: Lv2Version {
            minor_version: 0,
            micro_version: 2,
        },
        ports: Vec::new(),
        features: Vec::new(),
    })?;

    let audit = registry.audit(&manifest, &host)?;
    assert_eq!(audit.total_plugins, 2);
    assert_eq!(audit.accepted_plugins, 1);
    assert_eq!(audit.rejected_plugins, 1);
    assert!(audit.errors.contains_key(bad_uri.as_str()));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_have_codes() {
    let err = Lv2ManifestError::EmptyUri;
    assert_eq!(err.code(), "LV2_URI_EMPTY");
    let rendered = err.to_string();
    assert!(rendered.contains("LV2_URI_EMPTY"));
    assert!(rendered.contains("不能为空"));
}
