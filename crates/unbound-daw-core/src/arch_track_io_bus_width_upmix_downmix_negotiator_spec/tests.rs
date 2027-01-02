use super::*;

#[test]
fn test_standard_layouts_and_roles_integrity() {
    let layouts = ChannelLayout::all_standard();
    assert_eq!(layouts.len(), 6);
    assert_eq!(ChannelLayout::Mono.channel_count(), 1);
    assert_eq!(ChannelLayout::Stereo.channel_count(), 2);
    assert_eq!(ChannelLayout::Lcr.channel_count(), 3);
    assert_eq!(ChannelLayout::Quad.channel_count(), 4);
    assert_eq!(ChannelLayout::Surround51.channel_count(), 6);
    assert_eq!(ChannelLayout::Atmos714.channel_count(), 12);
    assert!(ChannelLayout::Surround51.has_lfe());
    assert!(!ChannelLayout::Quad.has_lfe());
    assert!(ChannelLayout::Atmos714.has_height());
    assert_eq!(ChannelLayout::Atmos714.bed_channel_count(), 11);
    assert_eq!(max_supported_channel_count(), 12);

    for layout in layouts {
        let parsed = ChannelLayout::parse_short_name(layout.short_name());
        assert_eq!(parsed.ok(), Some(*layout));
        assert_ne!(layout.layout_signature(), 0);
    }
}

#[test]
fn test_capability_intersection_negotiation_preferences() {
    let src_id = match BusEndpointId::new("track-vocal") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let dst_id = match BusEndpointId::new("bus-master") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let src = match BusCapabilityProfile::symmetric(
        src_id,
        &[
            ChannelLayout::Mono,
            ChannelLayout::Stereo,
            ChannelLayout::Lcr,
            ChannelLayout::Surround51,
        ],
    ) {
        Ok(ep) => ep.with_preferred_layout(ChannelLayout::Lcr),
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let dst = match BusCapabilityProfile::symmetric(
        dst_id,
        &[
            ChannelLayout::Stereo,
            ChannelLayout::Lcr,
            ChannelLayout::Surround51,
            ChannelLayout::Atmos714,
        ],
    ) {
        Ok(ep) => ep.with_preferred_layout(ChannelLayout::Stereo),
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let max_q = negotiate_pair(&src, &dst, NegotiationPreference::MaximizeQuality);
    assert!(max_q.is_ok());
    if let Ok(d) = max_q {
        assert_eq!(d.source_layout, ChannelLayout::Surround51);
        assert_eq!(d.direction, MatrixDirection::Identity);
        assert!(d.used_intersection);
    }

    let min_bw = negotiate_pair(&src, &dst, NegotiationPreference::MinimizeBandwidth);
    assert!(min_bw.is_ok());
    if let Ok(d) = min_bw {
        assert_eq!(d.source_layout, ChannelLayout::Stereo);
    }

    let keep_src = negotiate_pair(&src, &dst, NegotiationPreference::PreserveSourceWidth);
    assert!(keep_src.is_ok());
    if let Ok(d) = keep_src {
        assert_eq!(d.source_layout, ChannelLayout::Lcr);
    }

    let keep_dst = negotiate_pair(&src, &dst, NegotiationPreference::PreferTargetLayout);
    assert!(keep_dst.is_ok());
    if let Ok(d) = keep_dst {
        assert_eq!(d.source_layout, ChannelLayout::Stereo);
    }
}

#[test]
fn test_chain_negotiation_with_downmix_and_lfe_guard() {
    let ep1 = match BusEndpointId::new("stem-atmos") {
        Ok(id) => match BusCapabilityProfile::symmetric(id, &[ChannelLayout::Atmos714]) {
            Ok(p) => p.with_flags(false, true, false, true),
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        },
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let ep2 = match BusEndpointId::new("bus-51") {
        Ok(id) => match BusCapabilityProfile::symmetric(id, &[ChannelLayout::Surround51]) {
            Ok(p) => p.with_flags(false, true, true, true),
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        },
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let ep3 = match BusEndpointId::new("out-stereo") {
        Ok(id) => match BusCapabilityProfile::symmetric(id, &[ChannelLayout::Stereo]) {
            Ok(p) => p.with_flags(false, false, false, false),
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        },
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let plan = negotiate_chain(&[ep1, ep2, ep3], NegotiationPreference::MaximizeQuality);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.link_count(), 2);
        assert_eq!(p.downmix_steps, 2);
        assert_eq!(p.upmix_steps, 0);
        assert!(p.has_conversions());
        let reports = audit_chain_matrices(&p, &MatrixAuditPolicy::downmix_audit());
        assert!(reports.is_ok());
        if let Ok(items) = reports {
            assert_eq!(items.len(), 2);
            for item in items {
                assert!(item.passed, "{}", item.summary_zh());
            }
        }
    }
}

#[test]
fn test_lfe_drop_blocked_when_disallowed() {
    let src_id = match BusEndpointId::new("src-51") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let dst_id = match BusEndpointId::new("dst-stereo") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let src = match BusCapabilityProfile::symmetric(src_id, &[ChannelLayout::Surround51]) {
        Ok(p) => p.with_flags(false, true, false, true),
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let dst = match BusCapabilityProfile::symmetric(dst_id, &[ChannelLayout::Stereo]) {
        Ok(p) => p.with_flags(false, true, false, true),
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let res = negotiate_pair(&src, &dst, NegotiationPreference::MaximizeQuality);
    assert!(res.is_err());
    if let Err(err) = res {
        assert_eq!(err.code_zh(), "声道布局不兼容");
    }
}

#[test]
fn test_equal_power_mono_stereo_roundtrip_and_energy_audit() {
    let up = match build_canonical_matrix(ChannelLayout::Mono, ChannelLayout::Stereo) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let down = match build_canonical_matrix(ChannelLayout::Stereo, ChannelLayout::Mono) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let up_report = audit_matrix(&up, &MatrixAuditPolicy::default());
    assert!(up_report.is_ok());
    if let Ok(r) = up_report {
        assert!(r.passed);
        assert!((r.frobenius_energy - 1.0).abs() < 1e-9);
    }

    let mut down_policy = MatrixAuditPolicy::downmix_audit();
    down_policy.enforce_row_unity = true;
    let down_report = audit_matrix(&down, &down_policy);
    assert!(down_report.is_ok());
    if let Ok(r) = down_report {
        assert!(r.passed, "{}", r.summary_zh());
    }

    let strict_reject = audit_matrix(&down, &MatrixAuditPolicy::strict_equal_power());
    assert!(strict_reject.is_ok());
    if let Ok(r) = strict_reject {
        assert!(!r.passed);
    }

    let id_51 = build_identity_matrix(ChannelLayout::Surround51);
    let id_report = audit_matrix(&id_51, &MatrixAuditPolicy::strict_equal_power());
    assert!(id_report.is_ok());
    if let Ok(r) = id_report {
        assert!(r.passed, "{}", r.summary_zh());
    }

    let mono_sample = [0.8_f64];
    let stereo = match up.apply_frame(&mono_sample) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mono_energy = mono_sample[0] * mono_sample[0];
    let stereo_energy = stereo[0] * stereo[0] + stereo[1] * stereo[1];
    assert!((mono_energy - stereo_energy).abs() < 1e-9);

    let composed = up.compose(&down);
    assert!(composed.is_ok());
    if let Ok(c) = composed {
        let out = c.apply_frame(&mono_sample);
        assert!(out.is_ok());
        if let Ok(v) = out {
            assert!((v[0] - 0.8).abs() < 1e-9);
        }
    }
}

#[test]
fn test_lfe_leakage_and_normalization_helpers() {
    let mut bad = match build_canonical_matrix(ChannelLayout::Surround51, ChannelLayout::Stereo) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(
        bad.set_by_roles(ChannelRole::Lfe, ChannelRole::Left, 0.25)
            .is_ok()
    );
    let report = audit_matrix(&bad, &MatrixAuditPolicy::downmix_audit());
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.passed);
        assert!(r.lfe_leakage_max >= 0.24);
        assert!(r.error_count() >= 1);
    }

    let canonical_714 = match build_canonical_matrix(ChannelLayout::Atmos714, ChannelLayout::Stereo)
    {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let norm_rows = match normalize_rows_equal_power(&canonical_714) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for row in 0..norm_rows.rows() {
        let p = norm_rows.row_power_sum(row);
        assert!(p.is_ok());
        if let Ok(val) = p {
            assert!((val - 1.0).abs() < 1e-9);
        }
    }

    let norm_cols = match normalize_columns_equal_power(&canonical_714) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    for col in 0..norm_cols.cols() {
        let role = ChannelLayout::Atmos714.channels()[col];
        let p = norm_cols.column_power_sum(col);
        assert!(p.is_ok());
        if let Ok(val) = p {
            if role.is_lfe() {
                assert!(val.abs() < 1e-9);
            } else {
                assert!((val - 1.0).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn test_manifest_roundtrip_and_tamper_detection() {
    let mut neg = BusWidthNegotiator::new();
    let id1 = match BusEndpointId::new("track-drum") {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let ep1 = match BusCapabilityProfile::symmetric(
        id1,
        &[
            ChannelLayout::Stereo,
            ChannelLayout::Quad,
            ChannelLayout::Surround51,
        ],
    ) {
        Ok(p) => p.with_preferred_layout(ChannelLayout::Surround51),
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(neg.register_endpoint(ep1).is_ok());

    let encoded = neg.encode_manifest();
    let decoded = BusWidthNegotiator::decode_manifest(&encoded);
    assert!(decoded.is_ok());
    if let Ok(d) = decoded {
        assert_eq!(d.endpoint_count(), 1);
    }

    let tampered = encoded.replace("track-drum", "track-bass");
    let failed = BusWidthNegotiator::decode_manifest(&tampered);
    assert!(failed.is_err());
    if let Err(err) = failed {
        assert_eq!(err.code_zh(), "清单校验和不匹配");
    }
}
