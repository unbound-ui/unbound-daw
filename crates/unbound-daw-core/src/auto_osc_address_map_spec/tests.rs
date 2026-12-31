use super::*;

fn sample_mapping(
    address: &str,
    param_id: &str,
    tags: &str,
    range: ParameterRange,
    hz: u32,
    burst: u32,
) -> Result<OscParameterMapping, OscAddressMapError> {
    Ok(OscParameterMapping {
        address: address.to_owned(),
        param_id: param_id.to_owned(),
        type_tags: validate_type_tags(tags)?,
        range,
        budget: RateLimitBudget::new(hz, burst)?,
    })
}

fn contains_han(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn valid_osc_address_segments() -> Result<(), OscAddressMapError> {
    let segs = validate_osc_address("/track/1/volume_db")?;
    assert_eq!(segs, vec!["track", "1", "volume_db"]);
    Ok(())
}

#[test]
fn invalid_osc_addresses_rejected_with_chinese() {
    let double_slash = concat!("/track/", "/vol");
    let wildcard_star = concat!("/track/", "*", "/vol");
    let cases = [
        "",
        "track/1/vol",
        "/track/1/",
        double_slash,
        wildcard_star,
        "/track/?/vol",
        "/track/[12]/vol",
        "/track/{a,b}/vol",
        "/track/1/vol ue",
        "/a/b/c/d/e/f/g/h/i",
    ];
    for case in cases {
        let err = validate_osc_address(case);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(contains_han(&e.to_string()));
        }
    }
}

#[test]
fn valid_and_ambiguous_patterns() -> Result<(), OscAddressMapError> {
    let segs = validate_osc_pattern("/track/{1,2}/pan")?;
    assert_eq!(segs.len(), 3);
    let segs2 = validate_osc_pattern("/mixer/[12]/mute")?;
    assert_eq!(segs2.len(), 3);

    let root_wild = concat!("/", "*", "/volume");
    let double_wild = concat!("/track/", "**", "/volume");
    let star_q = concat!("/track/", "*?", "/volume");
    let q_star = concat!("/track/", "?*", "/volume");
    let bad_patterns = [
        root_wild,
        double_wild,
        star_q,
        q_star,
        "/track/{a,}/volume",
        "/track/[abc/volume",
        "/track/{a,{b,c}}/volume",
        "/track/[[a]]/volume",
    ];
    for pat in bad_patterns {
        let err = validate_osc_pattern(pat);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(contains_han(&e.to_string()));
        }
    }
    Ok(())
}

#[test]
fn type_tags_strict_validation() -> Result<(), OscAddressMapError> {
    let tags = validate_type_tags("fisTF")?;
    assert_eq!(
        tags,
        vec![
            OscTypeTag::Float32,
            OscTypeTag::Int32,
            OscTypeTag::String,
            OscTypeTag::True,
            OscTypeTag::False,
        ]
    );
    assert!(OscTypeTag::True.is_bool_tag());
    assert!(!OscTypeTag::Float32.is_bool_tag());

    for bad in ["", "b", "d", "h", ",f", "fffffffff"] {
        let err = validate_type_tags(bad);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(contains_han(&e.to_string()));
        }
    }
    Ok(())
}

#[test]
fn bidirectional_linear_log_exp_ranges() -> Result<(), OscAddressMapError> {
    let lin = ParameterRange::new(-60.0, 6.0, MappingCurve::Linear, true)?;
    let n = lin.normalize(-27.0)?;
    assert!((n - 0.5).abs() < 1e-6);
    let r = lin.denormalize(n)?;
    assert!((r - (-27.0)).abs() < 1e-6);
    assert_eq!(lin.normalize(100.0)?, 1.0);
    assert_eq!(lin.denormalize(-2.0)?, -60.0);

    let log_r = ParameterRange::new(20.0, 20000.0, MappingCurve::Logarithmic, false)?;
    let mid_norm = log_r.normalize((20.0_f64 * 20000.0_f64).sqrt())?;
    assert!((mid_norm - 0.5).abs() < 1e-6);
    let restored = log_r.denormalize(mid_norm)?;
    assert!((restored - (20.0_f64 * 20000.0_f64).sqrt()).abs() < 1e-4);
    assert!(log_r.normalize(10.0).is_err());

    let exp_r = ParameterRange::new(
        0.0,
        100.0,
        MappingCurve::Exponential { exponent: 2.0 },
        false,
    )?;
    let e_norm = exp_r.normalize(25.0)?;
    assert!((e_norm - 0.5).abs() < 1e-6);
    let e_raw = exp_r.denormalize(e_norm)?;
    assert!((e_raw - 25.0).abs() < 1e-6);

    assert!(ParameterRange::new(0.0, 100.0, MappingCurve::Logarithmic, true).is_err());
    assert!(ParameterRange::new(10.0, 5.0, MappingCurve::Linear, true).is_err());
    assert!(
        ParameterRange::new(0.0, 1.0, MappingCurve::Exponential { exponent: 0.0 }, true).is_err()
    );
    Ok(())
}

#[test]
fn rate_limit_budget_refill_and_errors() -> Result<(), OscAddressMapError> {
    let mut budget = RateLimitBudget::new(10, 2)?;
    assert!(budget.try_acquire(1000, 1)?);
    assert!(budget.try_acquire(1000, 1)?);
    assert!(!budget.try_acquire(1000, 1)?);
    assert!(budget.try_acquire(1100, 1)?);
    assert!(!budget.try_acquire(1150, 1)?);
    assert!(budget.try_acquire(1099, 1).is_err());
    assert!(budget.try_acquire(1200, 0).is_err());
    budget.reset(1200);
    assert!((budget.remaining_tokens() - 2.0).abs() < 1e-6);
    assert!(RateLimitBudget::new(0, 1).is_err());
    assert!(RateLimitBudget::new(10, 0).is_err());
    Ok(())
}

#[test]
fn registry_route_and_encode_round_trip() -> Result<(), OscAddressMapError> {
    let mut reg = OscAddressMapRegistry::new();
    let fader_range = ParameterRange::new(0.0, 1.0, MappingCurve::Linear, true)?;
    let mapping = sample_mapping("/track/1/fader", "track.1.fader", "f", fader_range, 20, 2)?;
    reg.register(mapping)?;
    assert_eq!(reg.len(), 1);
    assert!(!reg.is_empty());

    let dup = sample_mapping("/track/1/fader", "track.1.other", "f", fader_range, 20, 2)?;
    assert!(reg.register(dup).is_err());

    let routed = reg.route_message("/track/1/fader", "f", &[OscValue::Float32(0.75)], 100)?;
    assert_eq!(routed.param_id, "track.1.fader");
    assert_eq!(routed.normalized, Some(0.75));

    let encoded = reg.encode_normalized("track.1.fader", 0.25)?;
    assert_eq!(encoded.address, "/track/1/fader");
    assert_eq!(encoded.type_tags, "f");
    assert_eq!(encoded.value, OscValue::Float32(0.25));

    let bad_tag = reg.route_message("/track/1/fader", "i", &[OscValue::Int32(1)], 200);
    assert!(bad_tag.is_err());

    let nan_val = reg.route_message("/track/1/fader", "f", &[OscValue::Float32(f32::NAN)], 300);
    assert!(nan_val.is_err());

    let _ = reg.route_message("/track/1/fader", "f", &[OscValue::Float32(0.5)], 100)?;
    let limited = reg.route_message("/track/1/fader", "f", &[OscValue::Float32(0.5)], 100);
    assert!(limited.is_err());
    if let Err(e) = limited {
        assert!(contains_han(&e.to_string()));
    }
    Ok(())
}

#[test]
fn registry_bool_and_string_handling() -> Result<(), OscAddressMapError> {
    let mut reg = OscAddressMapRegistry::new();
    let unit = ParameterRange::new(0.0, 1.0, MappingCurve::Linear, true)?;
    reg.register(sample_mapping(
        "/track/1/mute",
        "track.1.mute",
        "T",
        unit,
        50,
        4,
    )?)?;
    reg.register(sample_mapping(
        "/track/1/name",
        "track.1.name",
        "s",
        unit,
        50,
        4,
    )?)?;

    let enc_on = reg.encode_normalized("track.1.mute", 1.0)?;
    assert_eq!(enc_on.value, OscValue::True);
    let enc_off = reg.encode_normalized("track.1.mute", 0.0)?;
    assert_eq!(enc_off.value, OscValue::False);

    let routed_str = reg.route_message(
        "/track/1/name",
        "s",
        &[OscValue::String("Lead".to_owned())],
        10,
    )?;
    assert_eq!(routed_str.normalized, None);
    let enc_str = reg.encode_normalized("track.1.name", 0.5);
    assert!(enc_str.is_err());
    Ok(())
}
