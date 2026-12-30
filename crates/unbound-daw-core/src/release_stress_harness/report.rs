use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::release_stress_harness::sla::{RELEASE_CERT_SCHEMA_V1, StressScenarioProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CertGateVerdict {
    CertifiedPass,
    WarningDegraded,
    FailedBlocking,
}

impl CertGateVerdict {
    pub const fn stable_code(self) -> u8 {
        match self {
            Self::CertifiedPass => 1,
            Self::WarningDegraded => 2,
            Self::FailedBlocking => 3,
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::CertifiedPass => "通过发布门禁",
            Self::WarningDegraded => "存在降级告警",
            Self::FailedBlocking => "阻断发版",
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

impl ReleaseCertReport {
    pub fn build(
        verdict: CertGateVerdict,
        scenario_verdicts: BTreeMap<StressScenarioProfile, CertGateVerdict>,
        failed_reasons_zh: Vec<String>,
    ) -> Self {
        let mut report = Self {
            schema_version: RELEASE_CERT_SCHEMA_V1,
            verdict,
            scenario_verdicts,
            failed_reasons_zh,
            summary_fingerprint_u64: 0,
        };
        report.summary_fingerprint_u64 = report.compute_fingerprint();
        report
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut bytes = Vec::with_capacity(256);
        bytes.extend_from_slice(&self.schema_version.to_le_bytes());
        bytes.push(self.verdict.stable_code());
        let scenario_len = self.scenario_verdicts.len() as u64;
        bytes.extend_from_slice(&scenario_len.to_le_bytes());
        for (profile, scenario_verdict) in &self.scenario_verdicts {
            let id = profile.stable_id().as_bytes();
            bytes.extend_from_slice(&(id.len() as u32).to_le_bytes());
            bytes.extend_from_slice(id);
            bytes.push(scenario_verdict.stable_code());
        }
        let reason_len = self.failed_reasons_zh.len() as u64;
        bytes.extend_from_slice(&reason_len.to_le_bytes());
        for reason in &self.failed_reasons_zh {
            let raw = reason.as_bytes();
            bytes.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            bytes.extend_from_slice(raw);
        }
        fnv1a_64(&bytes)
    }

    pub fn verify_fingerprint(&self) -> bool {
        self.summary_fingerprint_u64 == self.compute_fingerprint()
    }

    pub const fn is_release_certified(&self) -> bool {
        matches!(self.verdict, CertGateVerdict::CertifiedPass)
    }
}
