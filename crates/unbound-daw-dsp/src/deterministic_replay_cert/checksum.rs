use crate::numeric_stability::sanitize_and_flush_f32;

pub const REPLAY_CERT_QUANTIZATION_STEP: f64 = 1e-5;
const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[inline]
pub fn quantize_sample_for_checksum(sample: f32) -> i64 {
    let clean = sanitize_and_flush_f32(sample);
    let scaled = (f64::from(clean) / REPLAY_CERT_QUANTIZATION_STEP).round();
    let clamped = scaled.clamp(-1_000_000_000.0, 1_000_000_000.0);
    clamped as i64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingGoldenChecksum {
    state: u64,
    frames_hashed: u64,
}

impl Default for StreamingGoldenChecksum {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingGoldenChecksum {
    pub const fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET,
            frames_hashed: 0,
        }
    }

    pub const fn frames_hashed(&self) -> u64 {
        self.frames_hashed
    }

    #[inline]
    pub fn update_frame(&mut self, left: f32, right: f32) {
        let ql = quantize_sample_for_checksum(left);
        let qr = quantize_sample_for_checksum(right);
        self.mix_bytes(&ql.to_le_bytes());
        self.mix_bytes(&qr.to_le_bytes());
        self.frames_hashed = self.frames_hashed.saturating_add(1);
    }

    #[inline]
    pub fn update_stereo_block(&mut self, left: &[f32], right: &[f32]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            self.update_frame(left[i], right[i]);
        }
    }

    #[inline]
    pub const fn finish(&self) -> u64 {
        self.state ^ self.frames_hashed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    #[inline]
    fn mix_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }
}

pub fn compute_stereo_golden_checksum(left: &[f32], right: &[f32]) -> u64 {
    let mut hasher = StreamingGoldenChecksum::new();
    hasher.update_stereo_block(left, right);
    hasher.finish()
}
