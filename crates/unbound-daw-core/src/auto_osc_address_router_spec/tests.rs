use super::{
    NormalizedValue, NumericRange, OscAddress, OscArg, OscPattern, OscRouteRule, OscRouter,
    OscRouterError, ParamSpec, build_type_tag_string, db_to_linear, denormalize_from_unit,
    linear_to_db, normalize_arg, normalize_to_unit,
};

fn track_star_gain() -> String {
    format!("/track/{}/gain", '*')
}

fn assert_zh_error(err: &OscRouterError) {
    let msg = err.to_string();
    assert!(!msg.is_empty());
    assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
}

#[test]
fn address_and_pattern_validation() {
    let root = OscAddress::parse("/");
    assert!(root.is_ok());
    if let Ok(addr) = root {
        assert!(addr.is_root());
        assert_eq!(addr.as_str(), "/");
    }

    let ok_addr = OscAddress::parse("/mixer/track1/gain");
    assert!(ok_addr.is_ok());
    if let Ok(addr) = ok_addr {
        assert_eq!(addr.segments(), &["mixer", "track1", "gain"]);
    }

    let double_slash = format!("/track/{}/gain", "");
    let star_gain = track_star_gain();
    let bad_inputs = [
        "",
        "track/1/gain",
        "/track/1/",
        double_slash.as_str(),
        star_gain.as_str(),
        "/track/a b/gain",
    ];
    for input in bad_inputs {
        let res = OscAddress::parse(input);
        assert!(res.is_err());
        if let Err(err) = res {
            assert_zh_error(&err);
        }
    }

    let bad_patterns = [
        "/track/[abc",
        "/track/[]/gain",
        "/track/[z-a]/gain",
        "/track/{a,b",
        "/track/{a,}/gain",
        "/track/{{a}}/gain",
        "/track/a]b/gain",
        "/track/a,b/gain",
    ];
    for pat in bad_patterns {
        let res = OscPattern::parse(pat);
        assert!(res.is_err());
        if let Err(err) = res {
            assert_zh_error(&err);
        }
    }
}

#[test]
fn wildcard_matching_rules() {
    let star_gain = track_star_gain();
    let star = OscPattern::parse(&star_gain);
    assert!(star.is_ok());
    if let Ok(p) = star {
        assert_eq!(p.matches_str("/track/1/gain"), Ok(true));
        assert_eq!(p.matches_str("/track/drums/gain"), Ok(true));
        assert_eq!(p.matches_str("/track/1/pan"), Ok(false));
        assert_eq!(p.matches_str("/track/1/fx/gain"), Ok(false));
    }

    let qmark = OscPattern::parse("/track/?/mute");
    assert!(qmark.is_ok());
    if let Ok(p) = qmark {
        assert_eq!(p.matches_str("/track/1/mute"), Ok(true));
        assert_eq!(p.matches_str("/track/10/mute"), Ok(false));
    }

    let cls = OscPattern::parse("/ch/[1-4][!0]/solo");
    assert!(cls.is_ok());
    if let Ok(p) = cls {
        assert_eq!(p.matches_str("/ch/15/solo"), Ok(true));
        assert_eq!(p.matches_str("/ch/10/solo"), Ok(false));
        assert_eq!(p.matches_str("/ch/55/solo"), Ok(false));
    }

    let alts = OscPattern::parse("/transport/{play,stop,record}");
    assert!(alts.is_ok());
    if let Ok(p) = alts {
        assert_eq!(p.matches_str("/transport/play"), Ok(true));
        assert_eq!(p.matches_str("/transport/record"), Ok(true));
        assert_eq!(p.matches_str("/transport/pause"), Ok(false));
    }
}

#[test]
fn wildcard_expansion_and_limits() {
    let pattern = OscPattern::parse("/{track,bus}/{1,2}/gain");
    assert!(pattern.is_ok());
    if let Ok(p) = pattern {
        let expanded = p.expand_brace_alternatives(16);
        assert_eq!(
            expanded,
            Ok(vec![
                "/bus/1/gain".to_owned(),
                "/bus/2/gain".to_owned(),
                "/track/1/gain".to_owned(),
                "/track/2/gain".to_owned(),
            ])
        );

        let too_small = p.expand_brace_alternatives(2);
        assert!(too_small.is_err());
        if let Err(err) = too_small {
            assert_zh_error(&err);
        }
    }

    let a1 = OscAddress::parse("/track/1/gain");
    let a2 = OscAddress::parse("/track/2/gain");
    let a3 = OscAddress::parse("/bus/master/gain");
    let star_gain = track_star_gain();
    let pat = OscPattern::parse(&star_gain);
    if let (Ok(x1), Ok(x2), Ok(x3), Ok(p)) = (a1, a2, a3, pat) {
        let res = p.expand_against(&[x3, x2.clone(), x1.clone()], 8);
        assert_eq!(res, Ok(vec![x1, x2]));
    }
}

#[test]
fn parameter_normalization_and_db_math() {
    let unit_ok = normalize_arg(
        &OscArg::Float(1.5),
        &ParamSpec::NormalizedUnit { clamp: true },
    );
    assert_eq!(unit_ok, Ok(NormalizedValue::Unit(1.0)));

    let unit_err = normalize_arg(
        &OscArg::Float(1.5),
        &ParamSpec::NormalizedUnit { clamp: false },
    );
    assert!(unit_err.is_err());
    if let Err(err) = unit_err {
        assert_zh_error(&err);
    }

    let nan_err = normalize_arg(
        &OscArg::Float(f32::NAN),
        &ParamSpec::NormalizedUnit { clamp: true },
    );
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert_zh_error(&err);
    }

    let toggle_on = normalize_arg(&OscArg::Text("ON".to_owned()), &ParamSpec::Toggle);
    assert_eq!(toggle_on, Ok(NormalizedValue::Bool(true)));
    let toggle_off = normalize_arg(&OscArg::Int(0), &ParamSpec::Toggle);
    assert_eq!(toggle_off, Ok(NormalizedValue::Bool(false)));

    let choice_ok = normalize_arg(&OscArg::Int(2), &ParamSpec::Choice { count: 4 });
    assert_eq!(choice_ok, Ok(NormalizedValue::Choice(2)));
    let choice_err = normalize_arg(&OscArg::Int(4), &ParamSpec::Choice { count: 4 });
    assert!(choice_err.is_err());

    let trigger_ok = normalize_arg(&OscArg::Impulse, &ParamSpec::Trigger);
    assert_eq!(trigger_ok, Ok(NormalizedValue::Trigger));

    let range = NumericRange {
        min: -12.0,
        max: 12.0,
        clamp: true,
    };
    let u = normalize_to_unit(&OscArg::Double(0.0), range);
    assert_eq!(u, Ok(0.5));
    let denorm = denormalize_from_unit(0.75, range);
    assert_eq!(denorm, Ok(6.0));

    let lin = db_to_linear(-6.0, -96.0);
    assert!(lin.is_ok());
    if let Ok(g) = lin {
        let back = linear_to_db(g, -96.0);
        assert!(back.is_ok());
        if let Ok(db_val) = back {
            assert!((db_val + 6.0).abs() < 1e-9);
        }
    }
    assert_eq!(db_to_linear(-100.0, -96.0), Ok(0.0));
    assert_eq!(linear_to_db(0.0, -96.0), Ok(-96.0));

    let tags = build_type_tag_string(&[
        OscArg::Int(1),
        OscArg::Float(0.5),
        OscArg::Text("ok".to_owned()),
        OscArg::Bool(true),
        OscArg::Impulse,
    ]);
    assert_eq!(tags, ",ifsTI");
}

#[test]
fn router_dispatch_priority_and_broadcast() {
    let mut router = OscRouter::new();
    let star_gain = track_star_gain();
    let r_wild = OscRouteRule::new(
        "track_any_gain",
        &star_gain,
        10,
        ParamSpec::NormalizedUnit { clamp: true },
        true,
    );
    let r_exact = OscRouteRule::new(
        "track_1_gain",
        "/track/1/gain",
        10,
        ParamSpec::NormalizedUnit { clamp: true },
        true,
    );
    let r_t2 = OscRouteRule::new(
        "track_2_gain",
        "/track/2/gain",
        5,
        ParamSpec::NormalizedUnit { clamp: true },
        true,
    );
    let r_no_bc = OscRouteRule::new(
        "track_3_gain",
        "/track/3/gain",
        5,
        ParamSpec::NormalizedUnit { clamp: true },
        false,
    );

    assert!(r_wild.is_ok());
    assert!(r_exact.is_ok());
    assert!(r_t2.is_ok());
    assert!(r_no_bc.is_ok());

    if let (Ok(w), Ok(e), Ok(t2), Ok(t3)) = (r_wild, r_exact, r_t2, r_no_bc) {
        assert!(router.register(w).is_ok());
        assert!(router.register(e).is_ok());
        assert!(router.register(t2).is_ok());
        assert!(router.register(t3).is_ok());
    }
    assert_eq!(router.len(), 4);

    let dup = OscRouteRule::new("track_1_gain", "/track/1/gain", 1, ParamSpec::Toggle, false);
    if let Ok(d) = dup {
        let res = router.register(d);
        assert!(res.is_err());
        if let Err(err) = res {
            assert_zh_error(&err);
        }
    }

    let first = router.route_first("/track/1/gain", &[OscArg::Float(0.75)]);
    assert!(first.is_ok());
    if let Ok(Some(hit)) = first {
        assert_eq!(hit.rule_id, "track_1_gain");
        assert_eq!(hit.normalized_args, vec![NormalizedValue::Unit(0.75)]);
    }

    let broadcast = router.route_message(&star_gain, &[OscArg::Float(0.5)]);
    assert!(broadcast.is_ok());
    if let Ok(hits) = broadcast {
        let ids: Vec<&str> = hits.iter().map(|m| m.rule_id.as_str()).collect();
        assert_eq!(ids, vec!["track_1_gain", "track_2_gain"]);
    }

    assert!(router.unregister("track_2_gain").is_some());
    assert_eq!(router.len(), 3);
}
