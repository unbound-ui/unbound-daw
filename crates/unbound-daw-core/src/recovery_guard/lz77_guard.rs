use super::{RecoveryGuardError, RecoveryGuardPolicy};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lz77Budget {
    pub max_uncompressed_bytes: usize,
    pub max_expansion_ratio: usize,
    pub ratio_check_min_output_bytes: usize,
}

impl From<RecoveryGuardPolicy> for Lz77Budget {
    fn from(policy: RecoveryGuardPolicy) -> Self {
        Self {
            max_uncompressed_bytes: policy.max_uncompressed_frame_bytes,
            max_expansion_ratio: policy.max_expansion_ratio,
            ratio_check_min_output_bytes: policy.ratio_check_min_output_bytes,
        }
    }
}

impl Default for Lz77Budget {
    fn default() -> Self {
        Self::from(RecoveryGuardPolicy::default())
    }
}

pub fn check_frame_section_limits(
    header_len: usize,
    compressed_len: usize,
    policy: RecoveryGuardPolicy,
) -> Result<(), RecoveryGuardError> {
    if header_len > policy.max_header_bytes {
        return Err(RecoveryGuardError::HeaderSizeLimitExceeded {
            actual: header_len,
            max_bytes: policy.max_header_bytes,
        });
    }
    if compressed_len > policy.max_compressed_frame_bytes {
        return Err(RecoveryGuardError::CompressedSizeLimitExceeded {
            actual: compressed_len,
            max_bytes: policy.max_compressed_frame_bytes,
        });
    }
    Ok(())
}

pub fn validate_lz77_budget_prealloc(
    declared_uncompressed: u64,
    compressed_input_bytes: usize,
    budget: Lz77Budget,
) -> Result<usize, RecoveryGuardError> {
    let expected = usize::try_from(declared_uncompressed).map_err(|_| {
        RecoveryGuardError::DecompressionSizeLimitExceeded {
            declared_or_actual: declared_uncompressed,
            max_bytes: budget.max_uncompressed_bytes,
        }
    })?;
    if expected > budget.max_uncompressed_bytes {
        return Err(RecoveryGuardError::DecompressionSizeLimitExceeded {
            declared_or_actual: declared_uncompressed,
            max_bytes: budget.max_uncompressed_bytes,
        });
    }
    if expected >= budget.ratio_check_min_output_bytes {
        let max_by_ratio = compressed_input_bytes.saturating_mul(budget.max_expansion_ratio);
        if expected > max_by_ratio {
            return Err(RecoveryGuardError::ExpansionRatioExceeded {
                input_bytes: compressed_input_bytes,
                output_bytes: expected,
                max_ratio: budget.max_expansion_ratio,
            });
        }
    }
    Ok(expected)
}

pub fn validate_lz77_step_budget(
    next_output_len: usize,
    compressed_input_bytes: usize,
    budget: Lz77Budget,
) -> Result<(), RecoveryGuardError> {
    if next_output_len > budget.max_uncompressed_bytes {
        return Err(RecoveryGuardError::DecompressionSizeLimitExceeded {
            declared_or_actual: next_output_len as u64,
            max_bytes: budget.max_uncompressed_bytes,
        });
    }
    if next_output_len >= budget.ratio_check_min_output_bytes {
        let max_by_ratio = compressed_input_bytes.saturating_mul(budget.max_expansion_ratio);
        if next_output_len > max_by_ratio {
            return Err(RecoveryGuardError::ExpansionRatioExceeded {
                input_bytes: compressed_input_bytes,
                output_bytes: next_output_len,
                max_ratio: budget.max_expansion_ratio,
            });
        }
    }
    Ok(())
}
