const CRC32C_POLYNOMIAL_REVERSED: u32 = 0x82F6_3B78;

const fn build_crc32c_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0usize;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32C_POLYNOMIAL_REVERSED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_crc32c_table();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkCrc32c {
    state: u32,
}

impl Default for ChunkCrc32c {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkCrc32c {
    pub const fn new() -> Self {
        Self { state: !0u32 }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.state;
        for &byte in bytes {
            let idx = ((crc ^ u32::from(byte)) & 0xFF) as usize;
            crc = (crc >> 8) ^ CRC32C_TABLE[idx];
        }
        self.state = crc;
    }

    pub fn update_f32_le(&mut self, sample: f32) {
        self.update(&sample.to_bits().to_le_bytes());
    }

    pub fn update_f32_slice_le(&mut self, samples: &[f32]) {
        for &sample in samples {
            self.update(&sample.to_bits().to_le_bytes());
        }
    }

    pub const fn finalize(self) -> u32 {
        !self.state
    }
}

pub fn crc32c_bytes(bytes: &[u8]) -> u32 {
    let mut hasher = ChunkCrc32c::new();
    hasher.update(bytes);
    hasher.finalize()
}

pub fn crc32c_f32_le(samples: &[f32]) -> u32 {
    let mut hasher = ChunkCrc32c::new();
    hasher.update_f32_slice_le(samples);
    hasher.finalize()
}
