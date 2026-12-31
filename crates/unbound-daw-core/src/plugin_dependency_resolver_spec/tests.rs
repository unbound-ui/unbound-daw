use super::{
    AbiCompatibility, ConflictKind, DependencyCatalog, DependencyEdge, DependencyRequest,
    DependencyResolverError, ExtensionDependencyResolver, ExtensionRelease, ExtensionSemVer,
    VersionConstraint, VersionRange, validate_extension_id,
};
use std::collections::BTreeMap;

fn ver(major: u32, minor: u32, patch: u32) -> ExtensionSemVer {
    ExtensionSemVer::new(major, minor, patch)
}

fn abi(major: u32, minor: u32) -> AbiCompatibility {
    AbiCompatibility::new(major, minor)
}

#[test]
fn semver_parse_and_ordering() -> Result<(), DependencyResolverError> {
    let alpha1 = ExtensionSemVer::parse("1.2.3-alpha.1")?;
    let alpha2 = ExtensionSemVer::parse("1.2.3-alpha.2")?;
    let alpha10 = ExtensionSemVer::parse("1.2.3-alpha.10")?;
    let beta = ExtensionSemVer::parse("1.2.3-beta")?;
    let stable = ExtensionSemVer::parse("1.2.3+build.42")?;
    let next = ExtensionSemVer::parse("1.2.4")?;

    assert!(alpha1.is_prerelease());
    assert!(!stable.is_prerelease());
    assert!(alpha1 < alpha2);
    assert!(alpha2 < alpha10);
    assert!(alpha10 < beta);
    assert!(beta < stable);
    assert!(stable < next);
    assert_eq!(stable.to_string(), "1.2.3");
    assert_eq!(alpha1.to_string(), "1.2.3-alpha.1");
    Ok(())
}

#[test]
fn semver_rejects_invalid_formats() {
    for bad in ["", "1.2", "1.2.3.4", "01.2.3", "1.02.3", "1.2.3-", "1.2.3+"] {
        assert!(ExtensionSemVer::parse(bad).is_err());
    }
    assert!(ExtensionSemVer::with_prerelease(1, 0, 0, "01").is_err());
}

#[test]
fn version_constraint_caret_tilde_and_ranges() -> Result<(), DependencyResolverError> {
    let caret_major = VersionConstraint::parse("^1.2.3")?;
    assert!(caret_major.matches(&ver(1, 2, 3)));
    assert!(caret_major.matches(&ver(1, 9, 0)));
    assert!(!caret_major.matches(&ver(2, 0, 0)));
    assert!(!caret_major.matches(&ver(1, 2, 2)));

    let caret_zero_minor = VersionConstraint::parse("^0.2.3")?;
    assert!(caret_zero_minor.matches(&ver(0, 2, 9)));
    assert!(!caret_zero_minor.matches(&ver(0, 3, 0)));

    let caret_zero_patch = VersionConstraint::parse("^0.0.3")?;
    assert!(caret_zero_patch.matches(&ver(0, 0, 3)));
    assert!(!caret_zero_patch.matches(&ver(0, 0, 4)));

    let tilde = VersionConstraint::parse("~1.2.3")?;
    assert!(tilde.matches(&ver(1, 2, 9)));
    assert!(!tilde.matches(&ver(1, 3, 0)));

    let range = VersionRange::parse(">=1.0.0, <2.0.0")?;
    assert!(range.matches(&ver(1, 5, 0)));
    assert!(!range.matches(&ver(0, 9, 9)));
    assert!(!range.matches(&ver(2, 0, 0)));
    assert!(VersionRange::parse("  ").is_err());
    assert!(VersionRange::parse(">=1.0.0, ").is_err());

    let other = VersionRange::parse(">=1.4.0, <1.8.0")?;
    let candidates = [ver(1, 2, 0), ver(1, 5, 0), ver(2, 1, 0)];
    assert!(range.is_compatible_with(&other, &candidates));
    Ok(())
}

#[test]
fn extension_id_validation() {
    assert!(validate_extension_id("audio.eq-pro_v2").is_ok());
    for bad in [
        "", ".bad", "bad.", "-bad", "bad-", "a..b", "BadUpper", "a/b",
    ] {
        assert!(validate_extension_id(bad).is_err());
    }
}

#[test]
fn catalog_rejects_duplicate_release() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(ExtensionRelease::new("ext.core", ver(1, 0, 0), abi(1, 0))?)?;
    let err = catalog.register_release(ExtensionRelease::new("ext.core", ver(1, 0, 0), abi(1, 0))?);
    assert!(matches!(
        err,
        Err(DependencyResolverError::DuplicateRelease { .. })
    ));
    assert_eq!(catalog.release_count(), 1);
    Ok(())
}

#[test]
fn resolve_diamond_dependencies_and_order() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(ExtensionRelease::new("ext.core", ver(1, 2, 0), abi(1, 0))?)?;
    catalog.register_release(ExtensionRelease::new("ext.core", ver(1, 4, 0), abi(1, 0))?)?;
    catalog.register_release(ExtensionRelease::new("ext.core", ver(2, 0, 0), abi(1, 0))?)?;
    catalog.register_release(
        ExtensionRelease::new("ext.eq", ver(1, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::required("ext.core", VersionRange::parse("^1.2.0")?)?,
        ),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.comp", ver(1, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::required("ext.core", VersionRange::parse(">=1.0.0, <1.5.0")?)?,
        ),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.suite", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required(
                "ext.eq",
                VersionRange::parse("^1.0.0")?,
            )?)
            .with_dependency(DependencyEdge::required(
                "ext.comp",
                VersionRange::parse("^1.0.0")?,
            )?),
    )?;

    let request = DependencyRequest::new(
        vec![DependencyEdge::required(
            "ext.suite",
            VersionRange::parse("^1.0.0")?,
        )?],
        abi(1, 2),
    );
    let plan = ExtensionDependencyResolver::resolve(&catalog, &request)?;
    let core_entry = plan.selected.get("ext.core");
    assert_eq!(core_entry.map(|e| e.version.clone()), Some(ver(1, 4, 0)));
    let pos_core = plan.install_order.iter().position(|id| id == "ext.core");
    let pos_eq = plan.install_order.iter().position(|id| id == "ext.eq");
    let pos_comp = plan.install_order.iter().position(|id| id == "ext.comp");
    let pos_suite = plan.install_order.iter().position(|id| id == "ext.suite");
    assert!(pos_core < pos_eq);
    assert!(pos_core < pos_comp);
    assert!(pos_eq < pos_suite);
    assert!(pos_comp < pos_suite);
    Ok(())
}

#[test]
fn resolve_backtracks_for_transitive_compatibility() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(ExtensionRelease::new(
        "ext.shared",
        ver(1, 0, 0),
        abi(1, 0),
    )?)?;
    catalog.register_release(ExtensionRelease::new(
        "ext.shared",
        ver(2, 0, 0),
        abi(1, 0),
    )?)?;
    catalog.register_release(
        ExtensionRelease::new("ext.a", ver(2, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::required("ext.shared", VersionRange::parse("^2.0.0")?)?,
        ),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.a", ver(1, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::required("ext.shared", VersionRange::parse("^1.0.0")?)?,
        ),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.b", ver(1, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::required("ext.shared", VersionRange::parse("^1.0.0")?)?,
        ),
    )?;

    let request = DependencyRequest::new(
        vec![
            DependencyEdge::required("ext.a", VersionRange::any())?,
            DependencyEdge::required("ext.b", VersionRange::any())?,
        ],
        abi(1, 0),
    );
    let plan = ExtensionDependencyResolver::resolve(&catalog, &request)?;
    assert_eq!(
        plan.selected.get("ext.a").map(|e| e.version.clone()),
        Some(ver(1, 0, 0))
    );
    assert_eq!(
        plan.selected.get("ext.shared").map(|e| e.version.clone()),
        Some(ver(1, 0, 0))
    );
    assert!(plan.backtracks_used >= 1);
    Ok(())
}

#[test]
fn resolve_detects_missing_and_incompatible_abi() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(ExtensionRelease::new(
        "ext.future",
        ver(1, 0, 0),
        abi(2, 0),
    )?)?;

    let missing_req = DependencyRequest::new(
        vec![DependencyEdge::required(
            "ext.unknown",
            VersionRange::any(),
        )?],
        abi(1, 0),
    );
    match ExtensionDependencyResolver::resolve(&catalog, &missing_req) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::MissingExtension)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }

    let abi_req = DependencyRequest::new(
        vec![DependencyEdge::required("ext.future", VersionRange::any())?],
        abi(1, 5),
    );
    match ExtensionDependencyResolver::resolve(&catalog, &abi_req) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::IncompatibleAbi)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }
    Ok(())
}

#[test]
fn resolve_detects_mutual_exclusion() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(
        ExtensionRelease::new("ext.alpha", ver(1, 0, 0), abi(1, 0))?.with_conflict("ext.beta")?,
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.beta", ver(1, 0, 0), abi(1, 0))?.with_conflict("ext.alpha")?,
    )?;

    let request = DependencyRequest::new(
        vec![
            DependencyEdge::required("ext.alpha", VersionRange::any())?,
            DependencyEdge::required("ext.beta", VersionRange::any())?,
        ],
        abi(1, 0),
    );
    match ExtensionDependencyResolver::resolve(&catalog, &request) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::MutualExclusion)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }
    Ok(())
}

#[test]
fn resolve_detects_circular_dependency() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(
        ExtensionRelease::new("ext.one", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required("ext.two", VersionRange::any())?),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.two", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required("ext.one", VersionRange::any())?),
    )?;

    let request = DependencyRequest::new(
        vec![DependencyEdge::required("ext.one", VersionRange::any())?],
        abi(1, 0),
    );
    match ExtensionDependencyResolver::resolve(&catalog, &request) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::CircularDependency)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }
    Ok(())
}

#[test]
fn resolve_yanked_pin_and_optional() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(
        ExtensionRelease::new("ext.reverb", ver(1, 0, 0), abi(1, 0))?.with_yanked(true),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.delay", ver(1, 0, 0), abi(1, 0))?.with_dependency(
            DependencyEdge::optional("ext.missing-opt", VersionRange::any())?,
        ),
    )?;

    let blocked_req = DependencyRequest::new(
        vec![DependencyEdge::required("ext.reverb", VersionRange::any())?],
        abi(1, 0),
    );
    match ExtensionDependencyResolver::resolve(&catalog, &blocked_req) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(conflicts.iter().any(|c| c.kind == ConflictKind::YankedOnly));
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }

    let allowed_req = blocked_req.with_allow_yanked(true);
    let plan = ExtensionDependencyResolver::resolve(&catalog, &allowed_req)?;
    assert!(!plan.warnings.is_empty());

    let pin_mismatch = DependencyRequest::new(
        vec![DependencyEdge::required(
            "ext.delay",
            VersionRange::parse("^2.0.0")?,
        )?],
        abi(1, 0),
    )
    .with_pin("ext.delay", ver(1, 0, 0))?;
    match ExtensionDependencyResolver::resolve(&catalog, &pin_mismatch) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::PinnedMismatch)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }

    let opt_req = DependencyRequest::new(
        vec![DependencyEdge::required("ext.delay", VersionRange::any())?],
        abi(1, 0),
    );
    let opt_plan = ExtensionDependencyResolver::resolve(&catalog, &opt_req)?;
    assert!(opt_plan.selected.contains_key("ext.delay"));
    assert!(!opt_plan.selected.contains_key("ext.missing-opt"));
    assert_eq!(opt_plan.warnings.len(), 1);
    Ok(())
}

#[test]
fn resolve_enforces_limits_and_empty_request() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(
        ExtensionRelease::new("ext.l1", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required("ext.l2", VersionRange::any())?),
    )?;
    catalog.register_release(
        ExtensionRelease::new("ext.l2", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required("ext.l3", VersionRange::any())?),
    )?;
    catalog.register_release(ExtensionRelease::new("ext.l3", ver(1, 0, 0), abi(1, 0))?)?;

    let empty = DependencyRequest::new(Vec::new(), abi(1, 0));
    assert!(matches!(
        ExtensionDependencyResolver::resolve(&catalog, &empty),
        Err(DependencyResolverError::EmptyRequest)
    ));

    let shallow = DependencyRequest::new(
        vec![DependencyEdge::required("ext.l1", VersionRange::any())?],
        abi(1, 0),
    )
    .with_limits(1, 16);
    match ExtensionDependencyResolver::resolve(&catalog, &shallow) {
        Err(DependencyResolverError::ResolutionFailed { conflicts }) => {
            assert!(
                conflicts
                    .iter()
                    .any(|c| c.kind == ConflictKind::DepthLimitExceeded)
            );
        }
        other => assert!(matches!(
            other,
            Err(DependencyResolverError::ResolutionFailed { .. })
        )),
    }

    let zero_limit = DependencyRequest::new(
        vec![DependencyEdge::required("ext.l1", VersionRange::any())?],
        abi(1, 0),
    )
    .with_limits(0, 16);
    assert!(matches!(
        ExtensionDependencyResolver::resolve(&catalog, &zero_limit),
        Err(DependencyResolverError::InvalidLimit { .. })
    ));
    Ok(())
}

#[test]
fn detect_conflicts_and_diff_plans() -> Result<(), DependencyResolverError> {
    let mut catalog = DependencyCatalog::new();
    catalog.register_release(ExtensionRelease::new("ext.base", ver(1, 0, 0), abi(1, 0))?)?;
    catalog.register_release(ExtensionRelease::new("ext.base", ver(2, 0, 0), abi(1, 0))?)?;
    catalog.register_release(
        ExtensionRelease::new("ext.top", ver(1, 0, 0), abi(1, 0))?
            .with_dependency(DependencyEdge::required(
                "ext.base",
                VersionRange::parse("^2.0.0")?,
            )?)
            .with_conflict("ext.alt")?,
    )?;
    catalog.register_release(ExtensionRelease::new("ext.alt", ver(1, 0, 0), abi(2, 0))?)?;

    let mut installed = BTreeMap::new();
    installed.insert("ext.base".to_owned(), ver(1, 0, 0));
    installed.insert("ext.top".to_owned(), ver(1, 0, 0));
    installed.insert("ext.alt".to_owned(), ver(1, 0, 0));

    let found = ExtensionDependencyResolver::detect_conflicts(&catalog, &installed, &abi(1, 0));
    assert!(
        found
            .iter()
            .any(|c| c.kind == ConflictKind::VersionConflict)
    );
    assert!(
        found
            .iter()
            .any(|c| c.kind == ConflictKind::MutualExclusion)
    );
    assert!(
        found
            .iter()
            .any(|c| c.kind == ConflictKind::IncompatibleAbi)
    );

    let before = ExtensionDependencyResolver::resolve(
        &catalog,
        &DependencyRequest::new(
            vec![DependencyEdge::required(
                "ext.base",
                VersionRange::parse("^1.0.0")?,
            )?],
            abi(1, 0),
        ),
    )?;
    let after = ExtensionDependencyResolver::resolve(
        &catalog,
        &DependencyRequest::new(
            vec![DependencyEdge::required(
                "ext.top",
                VersionRange::parse("^1.0.0")?,
            )?],
            abi(1, 0),
        ),
    )?;
    let diff = ExtensionDependencyResolver::diff_plans(&before, &after);
    assert_eq!(diff.added, vec!["ext.top".to_owned()]);
    assert!(diff.removed.is_empty());
    assert_eq!(diff.upgraded.len(), 1);
    assert_eq!(diff.upgraded[0].from, ver(1, 0, 0));
    assert_eq!(diff.upgraded[0].to, ver(2, 0, 0));
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = DependencyResolverError::EmptyRequest;
    let msg = err.to_string();
    assert!(!msg.is_empty());
    assert!(msg.chars().all(|ch| !ch.is_ascii_alphabetic()));

    let limit_err = DependencyResolverError::InvalidLimit {
        field: "最大解析深度".to_owned(),
    };
    assert!(
        limit_err
            .to_string()
            .chars()
            .all(|ch| !ch.is_ascii_alphabetic())
    );
}
