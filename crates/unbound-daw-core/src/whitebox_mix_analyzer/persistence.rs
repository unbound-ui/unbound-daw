use crate::whitebox_mix_analyzer::error::MixAdvisorError;
use crate::whitebox_mix_analyzer::model::{
    MAX_DIAGNOSTIC_FINDINGS, MixAdvisorReport, WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
};

pub fn encode_advisor_report_json(report: &MixAdvisorReport) -> Result<String, MixAdvisorError> {
    if report.schema_version != WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION {
        return Err(MixAdvisorError::SchemaMismatch {
            expected: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
            found: report.schema_version,
        });
    }
    if report.findings.len() > MAX_DIAGNOSTIC_FINDINGS {
        return Err(MixAdvisorError::FindingLimitExceeded {
            max: MAX_DIAGNOSTIC_FINDINGS,
            actual: report.findings.len(),
        });
    }
    serde_json::to_string(report).map_err(|err| MixAdvisorError::CodecError(err.to_string()))
}

pub fn decode_advisor_report_json(raw: &str) -> Result<MixAdvisorReport, MixAdvisorError> {
    let report: MixAdvisorReport =
        serde_json::from_str(raw).map_err(|err| MixAdvisorError::CodecError(err.to_string()))?;
    if report.schema_version != WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION {
        return Err(MixAdvisorError::SchemaMismatch {
            expected: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
            found: report.schema_version,
        });
    }
    if report.findings.len() > MAX_DIAGNOSTIC_FINDINGS {
        return Err(MixAdvisorError::FindingLimitExceeded {
            max: MAX_DIAGNOSTIC_FINDINGS,
            actual: report.findings.len(),
        });
    }
    Ok(report)
}
