pub const SHA256_DIGEST_LEN: usize = 32;
pub const SHA256_HEX_LEN: usize = 64;

const INITIAL_STATE: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const ROUND_CONSTANTS: [u32; 64] = [
    0x428A_2F98,
    0x7137_4491,
    0xB5C0_FBCF,
    0xE9B5_DBA5,
    0x3956_C25B,
    0x59F1_11F1,
    0x923F_82A4,
    0xAB1C_5ED5,
    0xD807_AA98,
    0x1283_5B01,
    0x2431_85BE,
    0x550C_7DC3,
    0x72BE_5D74,
    0x80DE_B1FE,
    0x9BDC_06A7,
    0xC19B_F174,
    0xE49B_69C1,
    0xEFBE_4786,
    0x0FC1_9DC6,
    0x240C_A1CC,
    0x2DE9_2C6F,
    0x4A74_84AA,
    0x5CB0_A9DC,
    0x76F9_88DA,
    0x983E_5152,
    0xA831_C66D,
    0xB003_27C8,
    0xBF59_7FC7,
    0xC6E0_0BF3,
    0xD5A7_9147,
    0x06CA_6351,
    0x1429_2967,
    0x27B7_0A85,
    0x2E1B_2138,
    0x4D2C_6DFC,
    0x5338_0D13,
    0x650A_7354,
    0x766A_0ABB,
    0x81C2_C92E,
    0x9272_2C85,
    0xA2BF_E8A1,
    0xA81A_664B,
    0xC24B_8B70,
    0xC76C_51A3,
    0xD192_E819,
    0xD699_0624,
    0xF40E_3585,
    0x106A_A070,
    0x19A4_C116,
    0x1E37_6C08,
    0x2748_774C,
    0x34B0_BCB5,
    0x391C_0CB3,
    0x4ED8_AA4A,
    0x5B9C_CA4F,
    0x682E_6FF3,
    0x748F_82EE,
    0x78A5_636F,
    0x84C8_7814,
    0x8CC7_0208,
    0x90BE_FFFA,
    0xA450_6CEB,
    0xBEF9_A3F7,
    0xC671_78F2,
];

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamingDigest256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len_bits: u64,
}

impl Default for StreamingDigest256 {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingDigest256 {
    pub const fn new() -> Self {
        Self {
            state: INITIAL_STATE,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len_bits: 0,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.total_len_bits = self
            .total_len_bits
            .wrapping_add((bytes.len() as u64).wrapping_mul(8));

        let mut offset = 0usize;
        if self.buffer_len > 0 {
            let needed = 64 - self.buffer_len;
            if bytes.len() < needed {
                self.buffer[self.buffer_len..self.buffer_len + bytes.len()].copy_from_slice(bytes);
                self.buffer_len += bytes.len();
                return;
            }
            self.buffer[self.buffer_len..64].copy_from_slice(&bytes[..needed]);
            let block = self.buffer;
            compress_block(&mut self.state, &block);
            self.buffer_len = 0;
            offset = needed;
        }

        while offset + 64 <= bytes.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&bytes[offset..offset + 64]);
            compress_block(&mut self.state, &block);
            offset += 64;
        }

        let rem = bytes.len() - offset;
        if rem > 0 {
            self.buffer[..rem].copy_from_slice(&bytes[offset..]);
            self.buffer_len = rem;
        }
    }

    pub fn update_f32_le(&mut self, sample: f32) {
        self.update(&sample.to_bits().to_le_bytes());
    }

    pub fn update_f32_slice_le(&mut self, samples: &[f32]) {
        for &sample in samples {
            self.update(&sample.to_bits().to_le_bytes());
        }
    }

    pub fn finalize_bytes(mut self) -> [u8; SHA256_DIGEST_LEN] {
        let len_bits = self.total_len_bits;
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;

        if self.buffer_len > 56 {
            for slot in &mut self.buffer[self.buffer_len..64] {
                *slot = 0;
            }
            let block = self.buffer;
            compress_block(&mut self.state, &block);
            self.buffer_len = 0;
        }

        for slot in &mut self.buffer[self.buffer_len..56] {
            *slot = 0;
        }
        self.buffer[56..64].copy_from_slice(&len_bits.to_be_bytes());
        let final_block = self.buffer;
        compress_block(&mut self.state, &final_block);

        let mut out = [0u8; SHA256_DIGEST_LEN];
        for (idx, word) in self.state.iter().enumerate() {
            let start = idx * 4;
            out[start..start + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub fn finalize_hex_array(self) -> [u8; SHA256_HEX_LEN] {
        let bytes = self.finalize_bytes();
        let mut hex = [0u8; SHA256_HEX_LEN];
        for (idx, &byte) in bytes.iter().enumerate() {
            hex[idx * 2] = HEX_LOWER[(byte >> 4) as usize];
            hex[idx * 2 + 1] = HEX_LOWER[(byte & 0x0F) as usize];
        }
        hex
    }

    pub fn finalize_hex(self) -> String {
        let hex = self.finalize_hex_array();
        String::from_utf8_lossy(&hex).into_owned()
    }
}

fn compress_block(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    let mut i = 0usize;
    while i < 16 {
        let start = i * 4;
        w[i] = u32::from_be_bytes([
            block[start],
            block[start + 1],
            block[start + 2],
            block[start + 3],
        ]);
        i += 1;
    }

    while i < 64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
        i += 1;
    }

    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    let mut f = state[5];
    let mut g = state[6];
    let mut h = state[7];

    let mut round = 0usize;
    while round < 64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(ROUND_CONSTANTS[round])
            .wrapping_add(w[round]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
        round += 1;
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub fn digest256_bytes(bytes: &[u8]) -> [u8; SHA256_DIGEST_LEN] {
    let mut hasher = StreamingDigest256::new();
    hasher.update(bytes);
    hasher.finalize_bytes()
}

pub fn digest256_f32_le(samples: &[f32]) -> [u8; SHA256_DIGEST_LEN] {
    let mut hasher = StreamingDigest256::new();
    hasher.update_f32_slice_le(samples);
    hasher.finalize_bytes()
}

pub fn constant_time_eq_bytes(lhs: &[u8], rhs: &[u8]) -> bool {
    if lhs.len() != rhs.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in lhs.iter().zip(rhs.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}
