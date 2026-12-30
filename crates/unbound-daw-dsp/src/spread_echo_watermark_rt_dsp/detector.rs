use super::{
    ECHO_RING_CAPACITY, ECHO_RING_MASK, MAX_CHIP_LEN, PN_WEIGHT_RATIO, TOTAL_WEIGHT_SQ_SUM,
    WatermarkDetectionMetrics, WatermarkDspConfig, fill_pn_sequence, flush_denormal_f32,
    resolve_chip_len, resolve_echo_delays,
};

const FRAME_LOCK_THRESHOLD: f32 = 0.70;
const LOCK_ATTACK_ALPHA: f32 = 0.85;
const LOCK_RELEASE_ALPHA: f32 = 0.25;
const EPSILON_ENERGY: f64 = 1.0e-18;

#[derive(Debug, Clone)]
pub struct BlindWatermarkDetector {
    config: WatermarkDspConfig,
    delay_zero: usize,
    delay_one: usize,
    max_delay: usize,
    chip_len: usize,
    pn_table: [f32; MAX_CHIP_LEN],
    ring_l: [f32; ECHO_RING_CAPACITY],
    ring_r: [f32; ECHO_RING_CAPACITY],
    ring_pos: usize,
    chip_pos: usize,
    prev1_l: f32,
    prev2_l: f32,
    prev1_r: f32,
    prev2_r: f32,
    prev1_pn: f32,
    prev2_pn: f32,
    total_samples: u64,
    lock_confidence: f32,
}

impl BlindWatermarkDetector {
    pub fn new(config: WatermarkDspConfig) -> Self {
        let (delay_zero, delay_one) = resolve_echo_delays(
            config.echo_delay_zero_samples,
            config.echo_delay_one_samples,
        );
        let chip_len = resolve_chip_len(config.chip_len);
        let mut pn_table = [0.0_f32; MAX_CHIP_LEN];
        fill_pn_sequence(config.seed, chip_len, &mut pn_table);

        Self {
            config,
            delay_zero,
            delay_one,
            max_delay: delay_zero.max(delay_one),
            chip_len,
            pn_table,
            ring_l: [0.0_f32; ECHO_RING_CAPACITY],
            ring_r: [0.0_f32; ECHO_RING_CAPACITY],
            ring_pos: 0,
            chip_pos: 0,
            prev1_l: 0.0,
            prev2_l: 0.0,
            prev1_r: 0.0,
            prev2_r: 0.0,
            prev1_pn: 0.0,
            prev2_pn: 0.0,
            total_samples: 0,
            lock_confidence: 0.0,
        }
    }

    pub fn config(&self) -> WatermarkDspConfig {
        self.config
    }

    pub fn analyze_block(&mut self, left: &[f32], right: &[f32]) -> WatermarkDetectionMetrics {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return WatermarkDetectionMetrics {
                decoded_bit: 0,
                correlation_score: 0.0,
                estimated_snr_db: 0.0,
                confidence_ratio: 0.0,
                frame_locked: false,
            };
        }

        let mut dot = 0.0_f64;
        let mut energy_r = 0.0_f64;
        let mut energy_pn = 0.0_f64;
        let mut energy_y = 0.0_f64;
        let mut ac0 = 0.0_f64;
        let mut ac1 = 0.0_f64;
        let echo_ready_threshold = (self.max_delay as u64).saturating_add(2);

        for i in 0..frames {
            let y_l = flush_denormal_f32(left[i]);
            let y_r = flush_denormal_f32(right[i]);
            let pn_curr = self.pn_table[self.chip_pos];

            energy_y += (y_l as f64) * (y_l as f64) + (y_r as f64) * (y_r as f64);

            if self.total_samples >= 2 {
                let r_l = y_l - 2.0 * self.prev1_l + self.prev2_l;
                let r_r = y_r - 2.0 * self.prev1_r + self.prev2_r;
                let pn_hp = pn_curr - 2.0 * self.prev1_pn + self.prev2_pn;

                dot += (r_l as f64) * (pn_hp as f64) + (r_r as f64) * (pn_hp as f64);
                energy_r += (r_l as f64) * (r_l as f64) + (r_r as f64) * (r_r as f64);
                energy_pn += 2.0 * (pn_hp as f64) * (pn_hp as f64);

                self.ring_l[self.ring_pos] = r_l;
                self.ring_r[self.ring_pos] = r_r;
                if self.total_samples >= echo_ready_threshold {
                    let d0_idx = self.ring_pos.wrapping_sub(self.delay_zero) & ECHO_RING_MASK;
                    let d1_idx = self.ring_pos.wrapping_sub(self.delay_one) & ECHO_RING_MASK;
                    ac0 += (r_l as f64) * (self.ring_l[d0_idx] as f64)
                        + (r_r as f64) * (self.ring_r[d0_idx] as f64);
                    ac1 += (r_l as f64) * (self.ring_l[d1_idx] as f64)
                        + (r_r as f64) * (self.ring_r[d1_idx] as f64);
                }
                self.ring_pos = (self.ring_pos + 1) & ECHO_RING_MASK;
            }

            self.prev2_l = self.prev1_l;
            self.prev1_l = y_l;
            self.prev2_r = self.prev1_r;
            self.prev1_r = y_r;
            self.prev2_pn = self.prev1_pn;
            self.prev1_pn = pn_curr;

            self.chip_pos = (self.chip_pos + 1) % self.chip_len;
            self.total_samples = self.total_samples.saturating_add(1);
        }

        let rho_pn = if energy_r > EPSILON_ENERGY && energy_pn > EPSILON_ENERGY {
            (dot / (energy_r * energy_pn).sqrt()).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        let echo_delta = if energy_r > EPSILON_ENERGY {
            ((ac1 - ac0) / energy_r).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        let correlation_score = (0.95 * rho_pn + 0.05 * echo_delta).clamp(-1.0, 1.0);
        let decoded_bit = if correlation_score >= 0.0 { 1 } else { 0 };

        let raw_conf = correlation_score.abs().clamp(0.0, 1.0);
        let alpha = if raw_conf >= self.lock_confidence {
            LOCK_ATTACK_ALPHA
        } else {
            LOCK_RELEASE_ALPHA
        };
        self.lock_confidence += (raw_conf - self.lock_confidence) * alpha;
        let confidence_ratio = raw_conf.max(self.lock_confidence).clamp(0.0, 1.0);
        let frame_locked = confidence_ratio >= FRAME_LOCK_THRESHOLD;

        let est_pn_amp = if energy_pn > EPSILON_ENERGY {
            (dot / energy_pn).abs()
        } else {
            0.0
        };
        let pn_ratio = PN_WEIGHT_RATIO as f64;
        let est_total_wm_power =
            (est_pn_amp * est_pn_amp) * (TOTAL_WEIGHT_SQ_SUM as f64) / (pn_ratio * pn_ratio);
        let host_power = energy_y / (2.0 * frames as f64);
        let estimated_snr_db = if host_power > EPSILON_ENERGY && est_total_wm_power > EPSILON_ENERGY
        {
            (10.0 * (host_power / est_total_wm_power).log10()) as f32
        } else {
            0.0
        };

        WatermarkDetectionMetrics {
            decoded_bit,
            correlation_score,
            estimated_snr_db,
            confidence_ratio,
            frame_locked,
        }
    }
}
