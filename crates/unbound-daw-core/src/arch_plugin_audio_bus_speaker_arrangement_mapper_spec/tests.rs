use super::*;

#[test]
fn test_smpte_film_dts_51_and_71_permutations_and_roundtrip() {
    let smpte_to_film = ZeroCopyChannelMap::from_preset_standards(
        LayoutPreset::Surround51,
        ChannelOrderStandard::Smpte,
        ChannelOrderStandard::Film,
    );
    assert!(smpte_to_film.is_ok());
    let map = match smpte_to_film {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(map.is_bijection());
    assert!(!map.is_identity());
    assert_eq!(
        map.src_to_dst_slice(),
        &[Some(0), Some(2), Some(1), Some(5), Some(3), Some(4)]
    );

    let src = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0];
    let mut film = [0.0_f32; 6];
    assert!(map.route_interleaved(&src, &mut film, 0.0).is_ok());
    assert_eq!(film, [1.0, 3.0, 2.0, 5.0, 6.0, 4.0]);

    let inv = map.inverse();
    let mut restored = [0.0_f32; 6];
    assert!(inv.route_interleaved(&film, &mut restored, 0.0).is_ok());
    assert_eq!(restored, src);

    let dts_map = match ZeroCopyChannelMap::from_preset_standards(
        LayoutPreset::Surround71,
        ChannelOrderStandard::Smpte,
        ChannelOrderStandard::Dts,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(dts_map.is_bijection());
    assert_eq!(dts_map.map_src_index(2), Some(0));
    assert_eq!(dts_map.map_src_index(0), Some(1));
    assert_eq!(dts_map.map_src_index(1), Some(2));
    assert_eq!(dts_map.map_src_index(3), Some(7));
}

#[test]
fn test_vst3_au_clap_bitmask_bidirectional_lossless_714() {
    let policy = TranslationPolicy::default();
    let vst3_to_au = translate_preset_bitmask(
        LayoutPreset::Atmos714,
        PluginBusFormat::Vst3,
        PluginBusFormat::Au,
        policy,
    );
    let report_va = match vst3_to_au {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report_va.is_lossless());
    assert_eq!(report_va.coverage_bps(), 10_000);
    assert_eq!(report_va.mapped_positions.len(), 12);

    let au_to_clap = translate_bitmask(
        PluginBusFormat::Au,
        PluginBusFormat::Clap,
        report_va.target_mask,
        policy,
    );
    let report_ac = match au_to_clap {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report_ac.is_lossless());
    assert_eq!(report_ac.target_bit_count(), 12);

    let clap_to_vst3 = translate_bitmask(
        PluginBusFormat::Clap,
        PluginBusFormat::Vst3,
        report_ac.target_mask,
        policy,
    );
    let report_cv = match clap_to_vst3 {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report_cv.is_lossless());
    assert_eq!(report_cv.target_mask, report_va.source_mask);
}

#[test]
fn test_bit_position_divergence_between_vst3_lfe2_and_clap_tsl() {
    let vst3_lfe2_mask = match SpeakerPosition::Lfe2.bit_in_format(PluginBusFormat::Vst3) {
        Some(b) => b,
        None => return,
    };
    assert_eq!(vst3_lfe2_mask, 1_u64 << 18);

    let report = match translate_bitmask(
        PluginBusFormat::Vst3,
        PluginBusFormat::Clap,
        vst3_lfe2_mask,
        TranslationPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(!report.is_lossless());
    assert_eq!(report.target_mask, 0);
    assert_eq!(report.coverage_bps(), 0);
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(
        report.warnings[0].kind,
        WarningKind::UnsupportedInTargetFormat
    );
    assert!(report.warnings[0].message_zh.contains("第二低频效果"));

    let clap_tsl_mask = match SpeakerPosition::TopSideLeft.bit_in_format(PluginBusFormat::Clap) {
        Some(b) => b,
        None => return,
    };
    assert_eq!(clap_tsl_mask, 1_u64 << 18);
    let clap_to_vst3 = match translate_bitmask(
        PluginBusFormat::Clap,
        PluginBusFormat::Vst3,
        clap_tsl_mask,
        TranslationPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(clap_to_vst3.is_lossless());
    assert_eq!(clap_to_vst3.target_mask, 1_u64 << 26);
}

#[test]
fn test_unknown_bit_warning_and_strict_mode_rejection() {
    let mask_with_unknown = (1_u64 << 0) | (1_u64 << 1) | (1_u64 << 45);
    let lenient = match translate_bitmask(
        PluginBusFormat::Vst3,
        PluginBusFormat::Au,
        mask_with_unknown,
        TranslationPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(lenient.mapped_positions.len(), 2);
    assert_eq!(lenient.warnings.len(), 1);
    assert_eq!(lenient.warnings[0].kind, WarningKind::UnknownSourceBit);
    assert_eq!(lenient.warnings[0].bit_index, Some(45));
    assert_eq!(lenient.coverage_bps(), 6666);

    let strict_res = translate_bitmask(
        PluginBusFormat::Vst3,
        PluginBusFormat::Au,
        mask_with_unknown,
        TranslationPolicy {
            allow_mono_to_center_fallback: false,
            strict_reject_unmappable: true,
        },
    );
    assert!(matches!(
        strict_res,
        Err(MapperError::StrictUnmappableChannel { .. })
    ));
}

#[test]
fn test_mono_fallback_to_center_for_clap() {
    let mono_mask = match SpeakerPosition::Mono.bit_in_format(PluginBusFormat::Vst3) {
        Some(b) => b,
        None => return,
    };
    let no_fallback = match translate_bitmask(
        PluginBusFormat::Vst3,
        PluginBusFormat::Clap,
        mono_mask,
        TranslationPolicy::default(),
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(no_fallback.target_mask, 0);
    assert_eq!(
        no_fallback.warnings[0].kind,
        WarningKind::UnsupportedInTargetFormat
    );

    let with_fallback = match translate_bitmask(
        PluginBusFormat::Vst3,
        PluginBusFormat::Clap,
        mono_mask,
        TranslationPolicy {
            allow_mono_to_center_fallback: true,
            strict_reject_unmappable: false,
        },
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(
        with_fallback.target_mask,
        match SpeakerPosition::Center.bit_in_format(PluginBusFormat::Clap) {
            Some(mask) => mask,
            None => 0,
        }
    );
    assert_eq!(
        with_fallback.warnings[0].kind,
        WarningKind::MonoCollapsedToCenter
    );
}

#[test]
fn test_zero_copy_planar_routing_and_partial_silence_fill() {
    let src_layout = [
        SpeakerPosition::Left,
        SpeakerPosition::Right,
        SpeakerPosition::Lfe,
    ];
    let dst_layout = [
        SpeakerPosition::Left,
        SpeakerPosition::Center,
        SpeakerPosition::Right,
        SpeakerPosition::Lfe,
    ];
    let map = match ZeroCopyChannelMap::from_orders(&src_layout, &dst_layout) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(map.unmapped_src_count(), 0);
    assert_eq!(map.unmapped_dst_count(), 1);

    let l = [10_i16, 11, 12];
    let r = [20_i16, 21, 22];
    let lfe = [30_i16, 31, 32];
    let src_planes: [&[i16]; 3] = [&l, &r, &lfe];

    let mut out0 = [99_i16; 3];
    let mut out1 = [99_i16; 3];
    let mut out2 = [99_i16; 3];
    let mut out3 = [99_i16; 3];
    let mut dst_planes: [&mut [i16]; 4] = [&mut out0, &mut out1, &mut out2, &mut out3];

    let copied = match map.route_planar(&src_planes, &mut dst_planes, 0) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert_eq!(copied, 3);
    assert_eq!(out0, [10, 11, 12]);
    assert_eq!(out1, [0, 0, 0]);
    assert_eq!(out2, [20, 21, 22]);
    assert_eq!(out3, [30, 31, 32]);
}

#[test]
fn test_registry_portability_and_roundtrip_audit() {
    let mut registry = ArrangementRegistry::new();
    assert!(
        registry
            .register_layout(
                "surround_51_smpte",
                ChannelOrderStandard::Smpte,
                LayoutPreset::Surround51.channel_order(ChannelOrderStandard::Smpte),
            )
            .is_ok()
    );
    assert!(
        registry
            .register_layout(
                "surround_51_film",
                ChannelOrderStandard::Film,
                LayoutPreset::Surround51.channel_order(ChannelOrderStandard::Film),
            )
            .is_ok()
    );
    assert!(
        registry
            .register_layout(
                "atmos_512_smpte",
                ChannelOrderStandard::Smpte,
                LayoutPreset::Atmos512.channel_order(ChannelOrderStandard::Smpte),
            )
            .is_ok()
    );

    let portable = registry.portable_layout_names();
    assert!(portable.contains("surround_51_smpte"));
    assert!(portable.contains("surround_51_film"));
    assert!(!portable.contains("atmos_512_smpte"));

    let ok_51 = registry.audit_roundtrip(
        "surround_51_smpte",
        PluginBusFormat::Vst3,
        PluginBusFormat::Clap,
        TranslationPolicy::default(),
    );
    assert!(matches!(ok_51, Ok(true)));

    let ok_512_au = registry.audit_roundtrip(
        "atmos_512_smpte",
        PluginBusFormat::Vst3,
        PluginBusFormat::Au,
        TranslationPolicy::default(),
    );
    assert!(matches!(ok_512_au, Ok(false)));

    let map_res = registry.build_zero_copy_map("surround_51_smpte", "surround_51_film");
    assert!(map_res.is_ok());
    if let Ok(m) = map_res {
        assert_ne!(m.checksum_fnv1a64(), 0);
    }

    assert!(matches!(
        registry.register_layout(" ", ChannelOrderStandard::Smpte, &[SpeakerPosition::Left]),
        Err(MapperError::EmptyLayoutName)
    ));
    assert!(matches!(
        registry.register_layout(
            "surround_51_smpte",
            ChannelOrderStandard::Smpte,
            &[SpeakerPosition::Left]
        ),
        Err(MapperError::DuplicateLayoutName { .. })
    ));
}

#[test]
fn test_decode_bitmask_and_error_messages_zh() {
    let mask = (1_u64 << 0) | (1_u64 << 2) | (1_u64 << 60);
    let (decoded, warnings) = decode_bitmask(PluginBusFormat::Au, mask);
    assert_eq!(
        decoded,
        vec![SpeakerPosition::Left, SpeakerPosition::Center]
    );
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].message_zh.contains("未知扬声器位索引"));

    let dup_err = encode_bitmask(
        PluginBusFormat::Vst3,
        &[SpeakerPosition::Left, SpeakerPosition::Left],
    );
    assert!(matches!(dup_err, Err(MapperError::DuplicateSpeaker { .. })));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复声道"));
    }
}
