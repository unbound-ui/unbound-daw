use super::{
    ECHO_RING_CAPACITY, ECHO_RING_MASK, ECHO_WEIGHT_RATIO, MAX_CHIP_LEN, PN_WEIGHT_RATIO,
    WatermarkDspConfig, db_to_linear, fill_pn_sequence, flush_denormal_f32, resolve_chip_len,
    resolve_echo_delays,
};

const ENV_FLOOR_RMS: f32 = 1.0e-6;
const ENV_BLOCK_SMOOTH: f32 = 0.35;

#[derive(Debug, Clone)]
pub struct SpreadEchoWatermarkEmbedder {
    config: WatermarkDspConfig,
    alpha_pn: f32,
    alpha_echo: f32,
    delay_zero: usize,
    delay_one: usize,
    chip_len: usize,
    pn_table: [f32; MAX_CHIP_LEN],
    ring_l: [f32; ECHO_RING_CAPACITY],
    ring_r: [f32; ECHO_RING_CAPACITY],
    ring_pos: usize,
    chip_pos: usize,
    env_rms: f32,
    env_initialized: bool,
}

impl SpreadEchoWatermarkEmbedder {
    pub fn new(config: WatermarkDspConfig) -> Self {
        let strength_db = if config.strength_db.is_finite() {
            config.strength_db.clamp(-96.0, -6.0)
        } else {
            -28.0
        };
        let alpha_total = db_to_linear(strength_db);
        let (delay_zero, delay_one) = resolve_echo_delays(
            config.echo_delay_zero_samples,
            config.echo_delay_one_samples,
        );
        let chip_len = resolve_chip_len(config.chip_len);
        let mut pn_table = [0.0_f32; MAX_CHIP_LEN];
        fill_pn_sequence(config.seed, chip_len, &mut pn_table);

        Self {
            config,
            alpha_pn: alpha_total * PN_WEIGHT_RATIO,
            alpha_echo: alpha_total * ECHO_WEIGHT_RATIO,
            delay_zero,
            delay_one,
            chip_len,
            pn_table,
            ring_l: [0.0_f32; ECHO_RING_CAPACITY],
            ring_r: [0.0_f32; ECHO_RING_CAPACITY],
            ring_pos: 0,
            chip_pos: 0,
            env_rms: 0.0,
            env_initialized: false,
        }
    }

    pub fn config(&self) -> WatermarkDspConfig {
        self.config
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        bit_stream: &[u8],
    ) {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return;
        }

        let mut energy = 0.0_f64;
        for i in 0..frames {
            let l = flush_denormal_f32(left[i]) as f64;
            let r = flush_denormal_f32(right[i]) as f64;
            energy += l * l + r * r;
        }
        let block_rms = (energy / (2.0 * frames as f64)).sqrt() as f32;
        if block_rms > ENV_FLOOR_RMS {
            if !self.env_initialized {
                self.env_rms = block_rms;
                self.env_initialized = true;
            } else {
                self.env_rms += (block_rms - self.env_rms) * ENV_BLOCK_SMOOTH;
            }
        } else {
            self.env_rms = 0.0;
        }

        let has_bits = !bit_stream.is_empty();
        for i in 0..frames {
            let dry_l = flush_denormal_f32(left[i]);
            let dry_r = flush_denormal_f32(right[i]);
            self.ring_l[self.ring_pos] = dry_l;
            self.ring_r[self.ring_pos] = dry_r;

            if has_bits {
                let bit_idx = (i / self.chip_len) % bit_stream.len();
                let bit = bit_stream[bit_idx] & 1;
                let polarity = if bit == 1 { 1.0_f32 } else { -1.0_f32 };
                let delay = if bit == 1 {
                    self.delay_one
                } else {
                    self.delay_zero
                };
                let read_idx = self.ring_pos.wrapping_sub(delay) & ECHO_RING_MASK;
                let echo_l = self.ring_l[read_idx] * self.alpha_echo;
                let echo_r = self.ring_r[read_idx] * self.alpha_echo;
                let pn = self.pn_table[self.chip_pos] * polarity * self.alpha_pn * self.env_rms;

                left[i] = flush_denormal_f32(dry_l + pn + echo_l);
                right[i] = flush_denormal_f32(dry_r + pn + echo_r);
            } else {
                left[i] = dry_l;
                right[i] = dry_r;
            }

            self.ring_pos = (self.ring_pos + 1) & ECHO_RING_MASK;
            self.chip_pos = (self.chip_pos + 1) % self.chip_len;
        }
    }
}
