use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::release_stress_harness::sla::StressScenarioProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CertGateVerdict {
    CertifiedPass,
    WarningDegraded,
    FailedBlocking,
}

impl CertGateVerdict {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::CertifiedPass => "通过发布门禁",
            Self::WarningDegraded => "存在降级告警",
            Self::FailedBlocking => "阻断发版",
        }
    }

    #[must_use]
    pub const fn merge_worst(self, other: Self) -> Self {
        match (self, other) {
            (Self::FailedBlocking, _) | (_, Self::FailedBlocking) => Self::FailedBlocking,
            (Self::WarningDegraded, _) | (_, Self::WarningDegraded) => Self::WarningDegraded,
            (Self::CertifiedPass, Self::CertifiedPass) => Self::CertifiedPass,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseCertReport {
    pub schema_version: u32,
    pub verdict: CertGateVerdict,
    pub scenario_verdicts: BTreeMap<StressScenarioProfile, CertGateVerdict>,
    pub failed_reasons_zh: Vec<String>,
    pub summary_fingerprint_u64: u64,
}

#[derive(Serialize)]
struct ReportFingerprintPayload<'a> {
    schema_version: u32,
    verdict: CertGateVerdict,
    scenario_verdicts: &'a BTreeMap<StressScenarioProfile, CertGateVerdict>,
    failed_reasons_zh: &'a [String],
}

impl ReleaseCertReport {
    #[must_use]
    pub fn compute_summary_fingerprint(
        schema_version: u32,
        verdict: CertGateVerdict,
        scenario_verdicts: &BTreeMap<StressScenarioProfile, CertGateVerdict>,
        failed_reasons_zh: &[String],
    ) -> u64 {
        let payload = ReportFingerprintPayload {
            schema_version,
            verdict,
            scenario_verdicts,
            failed_reasons_zh,
        };
        match serde_json::to_vec(&payload) {
            Ok(bytes) => fnv1a_64(&bytes),
            Err(_) => 0,
        }
    }

    #[must_use]
    pub fn verify_fingerprint(&self) -> bool {
        let expected = Self::compute_summary_fingerprint(
            self.schema_version,
            self.verdict,
            &self.scenario_verdicts,
            &self.failed_reasons_zh,
        );
        self.summary_fingerprint_u64 == expected
    }

    #[must_use]
    pub const fn is_certified_pass(&self) -> bool {
        matches!(self.verdict, CertGateVerdict::CertifiedPass)
    }

    #[must_use]
    pub const fn is_blocking(&self) -> bool {
        matches!(self.verdict, CertGateVerdict::FailedBlocking)
    }
}
