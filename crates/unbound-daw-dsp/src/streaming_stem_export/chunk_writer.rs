use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use unbound_daw_core::timebase::SampleRate;

use super::error::StreamingStemExportError;
use super::preflight::WAV_HEADER_BYTES;
use super::spec::StreamingBitDepth;

const IO_BUF_CAPACITY_BYTES: usize = 64 * 1024;
const STEREO_CHANNELS: u16 = 2;
const MAX_RIFF_DATA_BYTES: u64 = (u32::MAX as u64) - 36;

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

struct StreamingSha256 {
    state: [u32; 8],
    block: [u8; 64],
    block_len: usize,
    total_bytes: u64,
}

impl StreamingSha256 {
    const fn new() -> Self {
        Self {
            state: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            block: [0; 64],
            block_len: 0,
            total_bytes: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        if self.block_len > 0 {
            let need = 64 - self.block_len;
            let take = need.min(data.len());
            self.block[self.block_len..self.block_len + take].copy_from_slice(&data[..take]);
            self.block_len += take;
            data = &data[take..];
            if self.block_len == 64 {
                let blk = self.block;
                self.compress(&blk);
                self.block_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut blk = [0_u8; 64];
            blk.copy_from_slice(&data[..64]);
            self.compress(&blk);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.block[..data.len()].copy_from_slice(data);
            self.block_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.block[self.block_len] = 0x80;
        self.block_len += 1;
        if self.block_len > 56 {
            for b in &mut self.block[self.block_len..64] {
                *b = 0;
            }
            let blk = self.block;
            self.compress(&blk);
            self.block = [0; 64];
            self.block_len = 0;
        } else {
            for b in &mut self.block[self.block_len..56] {
                *b = 0;
            }
        }
        self.block[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let blk = self.block;
        self.compress(&blk);

        let mut hex = String::with_capacity(64);
        for word in self.state {
            for byte in word.to_be_bytes() {
                let hi = HEX_CHARS[(byte >> 4) as usize];
                let lo = HEX_CHARS[(byte & 0x0f) as usize];
                hex.push(hi as char);
                hex.push(lo as char);
            }
        }
        hex
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0_u32; 64];
        for (i, slot) in w.iter_mut().enumerate().take(16) {
            let base = i * 4;
            *slot = u32::from_be_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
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
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";

pub fn hash_file_sha256_streaming(path: &Path) -> Result<String, StreamingStemExportError> {
    let mut file = File::open(path)?;
    let mut buf = vec![0_u8; IO_BUF_CAPACITY_BYTES];
    let mut hasher = StreamingSha256::new();
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hasher.finalize_hex())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalizedWavFile {
    pub output_path: PathBuf,
    pub bytes_written: u64,
    pub frames_written: u64,
    pub sha256_hex: String,
}

pub struct StreamingWavWriter {
    output_path: PathBuf,
    temp_path: PathBuf,
    sample_rate: SampleRate,
    bit_depth: StreamingBitDepth,
    writer: Option<BufWriter<File>>,
    encode_buf: Vec<u8>,
    data_bytes_written: u64,
    frames_written: u64,
}

impl StreamingWavWriter {
    pub fn create(
        output_path: PathBuf,
        sample_rate: SampleRate,
        bit_depth: StreamingBitDepth,
        chunk_frames: usize,
    ) -> Result<Self, StreamingStemExportError> {
        if let Some(parent) = output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let temp_path = temp_path_for(&output_path);
        let file = File::create(&temp_path)?;
        let mut writer = BufWriter::with_capacity(IO_BUF_CAPACITY_BYTES, file);
        let header = build_wav_header(sample_rate, bit_depth, 0);
        writer.write_all(&header)?;
        let encode_capacity = chunk_frames
            .saturating_mul(usize::from(STEREO_CHANNELS))
            .saturating_mul(bit_depth.bytes_per_sample() as usize);
        Ok(Self {
            output_path,
            temp_path,
            sample_rate,
            bit_depth,
            writer: Some(writer),
            encode_buf: Vec::with_capacity(encode_capacity),
            data_bytes_written: 0,
            frames_written: 0,
        })
    }

    pub fn temp_path(&self) -> &Path {
        &self.temp_path
    }

    pub const fn bytes_written(&self) -> u64 {
        WAV_HEADER_BYTES.saturating_add(self.data_bytes_written)
    }

    pub fn buffer_capacity_bytes(&self) -> usize {
        IO_BUF_CAPACITY_BYTES.saturating_add(self.encode_buf.capacity())
    }

    pub fn write_f32_chunk(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<u64, StreamingStemExportError> {
        if self.bit_depth != StreamingBitDepth::Float32 {
            return Err(StreamingStemExportError::Wav(String::from(
                "write_f32_chunk requires Float32 bit depth",
            )));
        }
        let frames = left.len().min(right.len());
        let chunk_bytes = (frames as u64)
            .saturating_mul(u64::from(STEREO_CHANNELS))
            .saturating_mul(4);
        if self.data_bytes_written.saturating_add(chunk_bytes) > MAX_RIFF_DATA_BYTES {
            return Err(StreamingStemExportError::Wav(String::from(
                "wav data size exceeds 4 GiB RIFF limit",
            )));
        }
        self.encode_buf.clear();
        for i in 0..frames {
            let l = if left[i].is_finite() {
                left[i].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let r = if right[i].is_finite() {
                right[i].clamp(-1.0, 1.0)
            } else {
                0.0
            };
            self.encode_buf.extend_from_slice(&l.to_le_bytes());
            self.encode_buf.extend_from_slice(&r.to_le_bytes());
        }
        if let Some(writer) = self.writer.as_mut() {
            writer.write_all(&self.encode_buf)?;
        }
        self.data_bytes_written = self.data_bytes_written.saturating_add(chunk_bytes);
        self.frames_written = self.frames_written.saturating_add(frames as u64);
        Ok(chunk_bytes)
    }

    pub fn write_pcm_i32_chunk(
        &mut self,
        left: &[i32],
        right: &[i32],
    ) -> Result<u64, StreamingStemExportError> {
        if self.bit_depth == StreamingBitDepth::Float32 {
            return Err(StreamingStemExportError::Wav(String::from(
                "write_pcm_i32_chunk requires Pcm16 or Pcm24 bit depth",
            )));
        }
        let frames = left.len().min(right.len());
        let bytes_per_sample = self.bit_depth.bytes_per_sample();
        let chunk_bytes = (frames as u64)
            .saturating_mul(u64::from(STEREO_CHANNELS))
            .saturating_mul(bytes_per_sample);
        if self.data_bytes_written.saturating_add(chunk_bytes) > MAX_RIFF_DATA_BYTES {
            return Err(StreamingStemExportError::Wav(String::from(
                "wav data size exceeds 4 GiB RIFF limit",
            )));
        }
        self.encode_buf.clear();
        match self.bit_depth {
            StreamingBitDepth::Pcm16 => {
                for i in 0..frames {
                    let l = left[i].clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                    let r = right[i].clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
                    self.encode_buf.extend_from_slice(&l.to_le_bytes());
                    self.encode_buf.extend_from_slice(&r.to_le_bytes());
                }
            }
            StreamingBitDepth::Pcm24 => {
                for i in 0..frames {
                    let l = left[i].clamp(-8_388_608, 8_388_607).to_le_bytes();
                    let r = right[i].clamp(-8_388_608, 8_388_607).to_le_bytes();
                    self.encode_buf.extend_from_slice(&l[..3]);
                    self.encode_buf.extend_from_slice(&r[..3]);
                }
            }
            StreamingBitDepth::Float32 => {}
        }
        if let Some(writer) = self.writer.as_mut() {
            writer.write_all(&self.encode_buf)?;
        }
        self.data_bytes_written = self.data_bytes_written.saturating_add(chunk_bytes);
        self.frames_written = self.frames_written.saturating_add(frames as u64);
        Ok(chunk_bytes)
    }

    pub fn finalize(mut self) -> Result<FinalizedWavFile, StreamingStemExportError> {
        if let Some(mut writer) = self.writer.take() {
            writer.flush()?;
            let mut file = writer
                .into_inner()
                .map_err(|err| StreamingStemExportError::Io(err.into_error()))?;
            let data_size = u32::try_from(self.data_bytes_written).map_err(|_| {
                StreamingStemExportError::Wav(String::from("wav data size overflow"))
            })?;
            let header = build_wav_header(self.sample_rate, self.bit_depth, data_size);
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&header)?;
            file.sync_all()?;
        }
        let sha256_hex = hash_file_sha256_streaming(&self.temp_path)?;
        fs::rename(&self.temp_path, &self.output_path)?;
        Ok(FinalizedWavFile {
            output_path: self.output_path,
            bytes_written: WAV_HEADER_BYTES.saturating_add(self.data_bytes_written),
            frames_written: self.frames_written,
            sha256_hex,
        })
    }

    pub fn abort_and_cleanup(mut self) {
        let _ = self.writer.take();
        let _ = fs::remove_file(&self.temp_path);
    }
}

pub fn temp_path_for(output_path: &Path) -> PathBuf {
    let mut os = output_path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

fn build_wav_header(
    sample_rate: SampleRate,
    bit_depth: StreamingBitDepth,
    data_bytes: u32,
) -> [u8; 44] {
    let mut header = [0_u8; 44];
    let riff_size = 36_u32.saturating_add(data_bytes);
    let audio_format: u16 = match bit_depth {
        StreamingBitDepth::Pcm16 | StreamingBitDepth::Pcm24 => 1,
        StreamingBitDepth::Float32 => 3,
    };
    let bits_per_sample = bit_depth.bits_per_sample();
    let block_align = STEREO_CHANNELS.saturating_mul(bits_per_sample / 8);
    let byte_rate = sample_rate.get().saturating_mul(u32::from(block_align));

    header[0..4].copy_from_slice(b"RIFF");
    header[4..8].copy_from_slice(&riff_size.to_le_bytes());
    header[8..12].copy_from_slice(b"WAVE");
    header[12..16].copy_from_slice(b"fmt ");
    header[16..20].copy_from_slice(&16_u32.to_le_bytes());
    header[20..22].copy_from_slice(&audio_format.to_le_bytes());
    header[22..24].copy_from_slice(&STEREO_CHANNELS.to_le_bytes());
    header[24..28].copy_from_slice(&sample_rate.get().to_le_bytes());
    header[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    header[32..34].copy_from_slice(&block_align.to_le_bytes());
    header[34..36].copy_from_slice(&bits_per_sample.to_le_bytes());
    header[36..40].copy_from_slice(b"data");
    header[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    header
}
