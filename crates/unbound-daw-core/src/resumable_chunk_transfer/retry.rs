#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryBackoffPolicy {
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u8,
    pub jitter_seed: u64,
}

impl Default for RetryBackoffPolicy {
    fn default() -> Self {
        Self {
            base_delay_ms: 500,
            max_delay_ms: 30_000,
            max_attempts: 5,
            jitter_seed: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub fn schedule_retry_backoff(
    policy: &RetryBackoffPolicy,
    attempt: u8,
    now_unix_ms: u64,
) -> Option<u64> {
    if attempt >= policy.max_attempts {
        return None;
    }
    let cap = policy.max_delay_ms.max(policy.base_delay_ms);
    let shift = u32::from(attempt.min(62));
    let factor = 1u64.checked_shl(shift).unwrap_or(u64::MAX);
    let exp_delay = policy.base_delay_ms.saturating_mul(factor).min(cap);
    let jitter_window = exp_delay / 4;
    let jitter = if jitter_window == 0 || policy.jitter_seed == 0 {
        0
    } else {
        let mixed = splitmix64(policy.jitter_seed ^ u64::from(attempt));
        mixed % (jitter_window + 1)
    };
    let final_delay = exp_delay.saturating_add(jitter).min(cap);
    Some(now_unix_ms.saturating_add(final_delay))
}
