pub const TAP_TEMPO_MIN_BPM_MILLI: u32 = 20_000;
pub const TAP_TEMPO_MAX_BPM_MILLI: u32 = 300_000;
pub const TAP_TEMPO_TIMEOUT_MS: u64 = 2_500;
pub const TAP_TEMPO_WINDOW_CAPACITY: usize = 8;

const MICROS_PER_MINUTE: u128 = 60_000_000;
const PULSE_DECAY_PER_SEC: f32 = 2.8;

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEngine {
    timestamps_ms: [u64; TAP_TEMPO_WINDOW_CAPACITY],
    head: usize,
    len: usize,
    candidate_bpm_milli: Option<u32>,
    pulse_strength: f32,
    last_tap_ms: Option<u64>,
}

impl Default for TapTempoEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TapTempoEngine {
    pub const fn new() -> Self {
        Self {
            timestamps_ms: [0; TAP_TEMPO_WINDOW_CAPACITY],
            head: 0,
            len: 0,
            candidate_bpm_milli: None,
            pulse_strength: 0.0,
            last_tap_ms: None,
        }
    }

    pub fn register_tap(&mut self, now_ms: u64) -> Option<u32> {
        if let Some(prev) = self.last_tap_ms
            && (now_ms <= prev || now_ms.saturating_sub(prev) > TAP_TEMPO_TIMEOUT_MS)
        {
            self.clear_window();
        }

        self.push_timestamp(now_ms);
        self.last_tap_ms = Some(now_ms);
        self.pulse_strength = 1.0;
        self.candidate_bpm_milli = self.compute_filtered_bpm_milli();
        self.candidate_bpm_milli
    }

    pub fn tick_decay(&mut self, now_ms: u64, dt_secs: f32) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        self.pulse_strength = (self.pulse_strength - dt * PULSE_DECAY_PER_SEC).max(0.0);

        if let Some(last) = self.last_tap_ms
            && now_ms.saturating_sub(last) > TAP_TEMPO_TIMEOUT_MS
        {
            self.clear_window();
        }
    }

    pub fn confirm_candidate(&mut self) -> Option<u32> {
        let bpm = self.candidate_bpm_milli?;
        self.clear_window();
        self.candidate_bpm_milli = None;
        self.pulse_strength = 0.0;
        Some(bpm)
    }

    pub fn reset(&mut self) {
        self.clear_window();
        self.candidate_bpm_milli = None;
        self.pulse_strength = 0.0;
    }

    pub const fn candidate_bpm_milli(&self) -> Option<u32> {
        self.candidate_bpm_milli
    }

    pub const fn pulse_strength(&self) -> f32 {
        self.pulse_strength
    }

    pub const fn tap_count(&self) -> usize {
        self.len
    }

    pub const fn is_active(&self) -> bool {
        self.len > 0 || self.candidate_bpm_milli.is_some()
    }

    fn clear_window(&mut self) {
        self.timestamps_ms = [0; TAP_TEMPO_WINDOW_CAPACITY];
        self.head = 0;
        self.len = 0;
        self.last_tap_ms = None;
    }

    fn push_timestamp(&mut self, ts_ms: u64) {
        if self.len < TAP_TEMPO_WINDOW_CAPACITY {
            let idx = (self.head + self.len) % TAP_TEMPO_WINDOW_CAPACITY;
            self.timestamps_ms[idx] = ts_ms;
            self.len += 1;
        } else {
            self.timestamps_ms[self.head] = ts_ms;
            self.head = (self.head + 1) % TAP_TEMPO_WINDOW_CAPACITY;
        }
    }

    fn ordered_timestamps(&self) -> Vec<u64> {
        let mut out = Vec::with_capacity(self.len);
        for offset in 0..self.len {
            let idx = (self.head + offset) % TAP_TEMPO_WINDOW_CAPACITY;
            out.push(self.timestamps_ms[idx]);
        }
        out
    }

    fn compute_filtered_bpm_milli(&self) -> Option<u32> {
        if self.len < 2 {
            return None;
        }
        let ordered = self.ordered_timestamps();
        let mut intervals: Vec<u64> = ordered
            .windows(2)
            .filter_map(|pair| pair[1].checked_sub(pair[0]).filter(|&dt| dt > 0))
            .collect();
        if intervals.is_empty() {
            return None;
        }

        intervals.sort_unstable();
        let median = median_u64(&intervals);
        let filtered: Vec<u64> = if intervals.len() >= 3 {
            let low = (u128::from(median) * 65) / 100;
            let high = (u128::from(median) * 135) / 100;
            let inliers: Vec<u64> = intervals
                .iter()
                .copied()
                .filter(|&dt| {
                    let v = u128::from(dt);
                    v >= low && v <= high
                })
                .collect();
            if inliers.is_empty() {
                intervals
            } else {
                inliers
            }
        } else {
            intervals
        };

        let representative_ms = median_u64(&filtered).max(1);
        let raw_bpm_milli =
            (MICROS_PER_MINUTE + u128::from(representative_ms) / 2) / u128::from(representative_ms);
        let clamped = raw_bpm_milli.clamp(
            u128::from(TAP_TEMPO_MIN_BPM_MILLI),
            u128::from(TAP_TEMPO_MAX_BPM_MILLI),
        ) as u32;
        Some(clamped)
    }
}

fn median_u64(sorted: &[u64]) -> u64 {
    let n = sorted.len();
    if n == 0 {
        return 0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        let a = u128::from(sorted[n / 2 - 1]);
        let b = u128::from(sorted[n / 2]);
        (a + b).div_ceil(2) as u64
    }
}
