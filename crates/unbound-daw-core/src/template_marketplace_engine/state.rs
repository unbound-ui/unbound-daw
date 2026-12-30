use std::collections::{BTreeMap, BTreeSet};

use super::catalog::InstallState;
use super::error::MarketplaceError;
use super::manifest::{parse_semver, validate_identifier, verify_package_digest};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarketplaceState {
    pub catalog_revision: u64,
    pub installed_versions: BTreeMap<String, String>,
    pub pinned_ids: BTreeSet<String>,
    pub install_states: BTreeMap<String, InstallState>,
    pub last_verified_sha256: BTreeMap<String, String>,
}

impl Default for MarketplaceState {
    fn default() -> Self {
        Self {
            catalog_revision: 0,
            installed_versions: BTreeMap::new(),
            pinned_ids: BTreeSet::new(),
            install_states: BTreeMap::new(),
            last_verified_sha256: BTreeMap::new(),
        }
    }
}

pub fn transition_install_state(
    state: &mut MarketplaceState,
    id: &str,
    next: InstallState,
) -> Result<(), MarketplaceError> {
    validate_identifier("id", id)?;
    let current = state
        .install_states
        .get(id)
        .copied()
        .unwrap_or(InstallState::Available);
    if !current.can_transition_to(next) {
        return Err(MarketplaceError::InvalidStateTransition {
            template_id: id.to_string(),
            from: current.label_zh(),
            to: next.label_zh(),
        });
    }
    state.install_states.insert(id.to_string(), next);
    Ok(())
}

pub fn record_verified_install(
    state: &mut MarketplaceState,
    id: &str,
    version: &str,
    expected_sha256: &str,
    actual_sha256: &str,
) -> Result<(), MarketplaceError> {
    validate_identifier("id", id)?;
    parse_semver("package_version", version)?;
    let current = state
        .install_states
        .get(id)
        .copied()
        .unwrap_or(InstallState::Available);
    if current != InstallState::Verifying {
        return Err(MarketplaceError::InvalidStateTransition {
            template_id: id.to_string(),
            from: current.label_zh(),
            to: InstallState::Installed.label_zh(),
        });
    }
    if let Err(err) = verify_package_digest(expected_sha256, actual_sha256) {
        state
            .install_states
            .insert(id.to_string(), InstallState::VerificationFailed);
        return Err(err);
    }
    state
        .install_states
        .insert(id.to_string(), InstallState::Installed);
    state
        .installed_versions
        .insert(id.to_string(), version.to_string());
    state
        .last_verified_sha256
        .insert(id.to_string(), actual_sha256.to_string());
    Ok(())
}

pub fn mark_update_available(
    state: &mut MarketplaceState,
    id: &str,
    latest_version: &str,
) -> Result<bool, MarketplaceError> {
    validate_identifier("id", id)?;
    let latest = parse_semver("latest_version", latest_version)?;
    let Some(installed_raw) = state.installed_versions.get(id) else {
        return Ok(false);
    };
    let installed = parse_semver("installed_version", installed_raw)?;
    if latest > installed {
        let current = state
            .install_states
            .get(id)
            .copied()
            .unwrap_or(InstallState::Installed);
        if current == InstallState::Installed {
            state
                .install_states
                .insert(id.to_string(), InstallState::UpdateAvailable);
        }
        return Ok(true);
    }
    Ok(false)
}

pub fn pin_template(state: &mut MarketplaceState, id: &str) -> Result<bool, MarketplaceError> {
    validate_identifier("id", id)?;
    Ok(state.pinned_ids.insert(id.to_string()))
}

pub fn unpin_template(state: &mut MarketplaceState, id: &str) -> Result<bool, MarketplaceError> {
    validate_identifier("id", id)?;
    Ok(state.pinned_ids.remove(id))
}
