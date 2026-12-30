use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::crash_telemetry_bundle::breadcrumb::{BreadcrumbEvent, BreadcrumbRing};
use crate::crash_telemetry_bundle::error::TelemetryBundleError;
use crate::crash_telemetry_bundle::integrity::{compute_bundle_checksums, derive_bundle_id};
use crate::crash_telemetry_bundle::redactor::{
    RedactionAuditReport, RedactionPolicy, scrub_map, scrub_text,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TelemetryConsentState {
    Denied,
    LocalExportOnly,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CrashTelemetryBundle {
    pub bundle_id: String,
    pub app_version: String,
    pub platform_label: String,
    pub error_class: String,
    pub breadcrumbs: Vec<BreadcrumbEvent>,
    pub dsp_digest: BTreeMap<String, String>,
    pub ui_digest: BTreeMap<String, String>,
    pub redaction_audit: RedactionAuditReport,
    pub crc32c_checksum: u32,
    pub fnv64_checksum: u64,
}

pub fn export_offline_diagnostic_bundle(
    consent: TelemetryConsentState,
    ring: &BreadcrumbRing,
    policy: &RedactionPolicy,
    dsp_digest: BTreeMap<String, String>,
    ui_digest: BTreeMap<String, String>,
    error_class: &str,
) -> Result<CrashTelemetryBundle, TelemetryBundleError> {
    if consent != TelemetryConsentState::LocalExportOnly {
        return Err(TelemetryBundleError::ConsentDenied);
    }
    if error_class.trim().is_empty() {
        return Err(TelemetryBundleError::EmptyErrorClass);
    }

    let mut audit = RedactionAuditReport::default();
    let scrubbed_error_class = scrub_text(error_class, policy, &mut audit);

    let mut scrubbed_breadcrumbs = Vec::with_capacity(ring.len());
    for event in ring.snapshot() {
        scrubbed_breadcrumbs.push(BreadcrumbEvent {
            seq: event.seq,
            elapsed_ms: event.elapsed_ms,
            subsystem: scrub_text(&event.subsystem, policy, &mut audit),
            action_code: scrub_text(&event.action_code, policy, &mut audit),
            detail_redacted: scrub_text(&event.detail_redacted, policy, &mut audit),
        });
    }

    let scrubbed_dsp = scrub_map(dsp_digest, policy, &mut audit);
    let scrubbed_ui = scrub_map(ui_digest, policy, &mut audit);

    let mut bundle = CrashTelemetryBundle {
        bundle_id: String::new(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform_label: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        error_class: scrubbed_error_class,
        breadcrumbs: scrubbed_breadcrumbs,
        dsp_digest: scrubbed_dsp,
        ui_digest: scrubbed_ui,
        redaction_audit: audit,
        crc32c_checksum: 0,
        fnv64_checksum: 0,
    };

    bundle.bundle_id = derive_bundle_id(&bundle);
    let (crc, fnv) = compute_bundle_checksums(&bundle);
    bundle.crc32c_checksum = crc;
    bundle.fnv64_checksum = fnv;
    Ok(bundle)
}
