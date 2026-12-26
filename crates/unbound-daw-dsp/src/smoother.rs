pub const DENORMAL_FLUSH_THRESHOLD: f64 = 1e-18;

#[inline]
pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub const fn param_key_hash(key: &str) -> u64 {
    let bytes = key.as_bytes();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
        i += 1;
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl ParamSmoother {
    pub fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = if initial.is_finite() { initial } else { 0.0 };
        let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
        let alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        Self {
            current: safe_initial,
            target: safe_initial,
            alpha,
        }
    }

    pub fn reset(&mut self, value: f64) {
        let safe = if value.is_finite() { value } else { 0.0 };
        self.current = safe;
        self.target = safe;
    }

    pub fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    pub const fn current(&self) -> f64 {
        self.current
    }

    pub const fn target(&self) -> f64 {
        self.target
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= 1e-12
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() <= 1e-12 {
            self.current = self.target;
        } else {
            self.current = flush_denormal(self.current + diff * self.alpha);
        }
        self.current
    }
}
