#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandwidthBudget {
    pub max_bytes_per_sec: u64,
    pub burst_bytes: u64,
    pub available_tokens: u64,
    pub last_refill_unix_ms: u64,
}

impl BandwidthBudget {
    pub fn new(max_bytes_per_sec: u64, burst_bytes: u64, now_unix_ms: u64) -> Self {
        Self {
            max_bytes_per_sec,
            burst_bytes,
            available_tokens: burst_bytes,
            last_refill_unix_ms: now_unix_ms,
        }
    }
}

pub fn refill_and_consume_tokens(
    budget: &mut BandwidthBudget,
    request_bytes: u64,
    now_unix_ms: u64,
) -> u64 {
    if now_unix_ms > budget.last_refill_unix_ms {
        let elapsed_ms = now_unix_ms - budget.last_refill_unix_ms;
        let refill_u128 = (u128::from(budget.max_bytes_per_sec)
            .saturating_mul(u128::from(elapsed_ms)))
            / 1000u128;
        let refill = refill_u128.min(u128::from(u64::MAX)) as u64;
        budget.available_tokens = budget
            .available_tokens
            .saturating_add(refill)
            .min(budget.burst_bytes);
        budget.last_refill_unix_ms = now_unix_ms;
    }
    let granted = request_bytes.min(budget.available_tokens);
    budget.available_tokens -= granted;
    granted
}
