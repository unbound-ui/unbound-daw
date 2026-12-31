use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::catalog::{TemplateDependency, TemplateListing};
use super::error::MarketplaceError;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SemverVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

pub fn parse_semver(field: &'static str, raw: &str) -> Result<SemverVersion, MarketplaceError> {
    let mut parts = raw.split('.');
    let major_str = parts
        .next()
        .ok_or_else(|| MarketplaceError::InvalidSemver {
            field,
            value: raw.to_string(),
        })?;
    let minor_str = parts
        .next()
        .ok_or_else(|| MarketplaceError::InvalidSemver {
            field,
            value: raw.to_string(),
        })?;
    let patch_str = parts
        .next()
        .ok_or_else(|| MarketplaceError::InvalidSemver {
            field,
            value: raw.to_string(),
        })?;
    if parts.next().is_some() {
        return Err(MarketplaceError::InvalidSemver {
            field,
            value: raw.to_string(),
        });
    }
    let major = parse_numeric_part(field, raw, major_str)?;
    let minor = parse_numeric_part(field, raw, minor_str)?;
    let patch = parse_numeric_part(field, raw, patch_str)?;
    Ok(SemverVersion {
        major,
        minor,
        patch,
    })
}

fn parse_numeric_part(
    field: &'static str,
    full: &str,
    part: &str,
) -> Result<u32, MarketplaceError> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(MarketplaceError::InvalidSemver {
            field,
            value: full.to_string(),
        });
    }
    part.parse::<u32>()
        .map_err(|_| MarketplaceError::InvalidSemver {
            field,
            value: full.to_string(),
        })
}

pub fn compare_semver(left: &str, right: &str) -> Result<Ordering, MarketplaceError> {
    let lhs = parse_semver("left_version", left)?;
    let rhs = parse_semver("right_version", right)?;
    Ok(lhs.cmp(&rhs))
}

pub fn check_app_version_compatibility(
    min_app_version: &str,
    current_app_version: &str,
) -> Result<(), MarketplaceError> {
    let required = parse_semver("min_app_version", min_app_version)?;
    let current = parse_semver("current_app_version", current_app_version)?;
    if current < required {
        return Err(MarketplaceError::IncompatibleAppVersion {
            required: min_app_version.to_string(),
            current: current_app_version.to_string(),
        });
    }
    Ok(())
}

pub fn validate_identifier(field: &'static str, value: &str) -> Result<(), MarketplaceError> {
    if value.is_empty() {
        return Err(MarketplaceError::EmptyField { field });
    }
    let valid = value.bytes().all(|byte| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || byte == b'-'
            || byte == b'_'
            || byte == b'.'
    });
    if !valid {
        return Err(MarketplaceError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn validate_slug(value: &str) -> Result<(), MarketplaceError> {
    if value.is_empty() || value.starts_with('-') || value.ends_with('-') {
        return Err(MarketplaceError::InvalidSlug {
            value: value.to_string(),
        });
    }
    let mut previous_hyphen = false;
    for byte in value.bytes() {
        if byte == b'-' {
            if previous_hyphen {
                return Err(MarketplaceError::InvalidSlug {
                    value: value.to_string(),
                });
            }
            previous_hyphen = true;
        } else if byte.is_ascii_lowercase() || byte.is_ascii_digit() {
            previous_hyphen = false;
        } else {
            return Err(MarketplaceError::InvalidSlug {
                value: value.to_string(),
            });
        }
    }
    Ok(())
}

pub fn validate_sha256_hex(value: &str) -> Result<(), MarketplaceError> {
    if value.len() != 64 {
        return Err(MarketplaceError::InvalidSha256Format {
            value: value.to_string(),
        });
    }
    let valid = value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !valid {
        return Err(MarketplaceError::InvalidSha256Format {
            value: value.to_string(),
        });
    }
    Ok(())
}

pub fn verify_package_digest(
    expected_sha256: &str,
    actual_sha256: &str,
) -> Result<(), MarketplaceError> {
    validate_sha256_hex(expected_sha256)?;
    validate_sha256_hex(actual_sha256)?;
    let expected_bytes = expected_sha256.as_bytes();
    let actual_bytes = actual_sha256.as_bytes();
    let mut diff = 0u8;
    for (lhs, rhs) in expected_bytes.iter().zip(actual_bytes.iter()) {
        diff |= lhs ^ rhs;
    }
    if diff != 0 {
        return Err(MarketplaceError::DigestMismatch {
            expected: expected_sha256.to_string(),
            actual: actual_sha256.to_string(),
        });
    }
    Ok(())
}

pub fn validate_listing(listing: &TemplateListing) -> Result<(), MarketplaceError> {
    validate_identifier("id", &listing.id)?;
    validate_slug(&listing.slug)?;
    if listing.title.trim().is_empty() {
        return Err(MarketplaceError::EmptyField { field: "title" });
    }
    if listing.author.trim().is_empty() {
        return Err(MarketplaceError::EmptyField { field: "author" });
    }
    if listing.rating_milli > 5000 {
        return Err(MarketplaceError::InvalidRating {
            rating_milli: listing.rating_milli,
        });
    }
    if !(20..=400).contains(&listing.bpm) {
        return Err(MarketplaceError::InvalidBpm { bpm: listing.bpm });
    }
    parse_semver("min_app_version", &listing.min_app_version)?;
    parse_semver("package_version", &listing.package_version)?;
    validate_sha256_hex(&listing.sha256_hex)?;

    let mut seen_deps = BTreeSet::new();
    for dep in &listing.dependencies {
        validate_identifier("dependency.id", &dep.id)?;
        if dep.display_name.trim().is_empty() {
            return Err(MarketplaceError::EmptyField {
                field: "dependency.display_name",
            });
        }
        parse_semver("dependency.min_version", &dep.min_version)?;
        if !seen_deps.insert(dep.id.clone()) {
            return Err(MarketplaceError::DuplicateDependencyId {
                dependency_id: dep.id.clone(),
            });
        }
    }
    Ok(())
}

#[must_use]
pub fn detect_missing_dependencies(
    listing: &TemplateListing,
    available: &BTreeMap<String, String>,
) -> Vec<TemplateDependency> {
    let mut missing = Vec::new();
    for dep in &listing.dependencies {
        let Some(installed_version) = available.get(&dep.id) else {
            missing.push(dep.clone());
            continue;
        };
        let satisfied = match (
            parse_semver("dependency.min_version", &dep.min_version),
            parse_semver("installed_version", installed_version),
        ) {
            (Ok(min_ver), Ok(inst_ver)) => inst_ver >= min_ver,
            _ => false,
        };
        if !satisfied {
            missing.push(dep.clone());
        }
    }
    missing.sort_by(|lhs, rhs| lhs.id.cmp(&rhs.id));
    missing
}

#[must_use]
pub fn compute_local_checksum_u64(payload: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in payload {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
    }
    hash
}
