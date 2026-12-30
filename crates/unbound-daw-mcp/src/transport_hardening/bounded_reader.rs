use std::io::BufRead;

use super::TransportHardeningError;

pub const MIN_FRAME_LIMIT_BYTES: usize = 1_024;
pub const DEFAULT_FRAME_LIMIT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_FRAME_LIMIT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadFrameOutcome {
    Frame(String),
    Eof,
}

pub struct BoundedLineReader<R: BufRead> {
    reader: R,
    limit_bytes: usize,
    buffer: Vec<u8>,
}

impl<R: BufRead> BoundedLineReader<R> {
    pub fn new(reader: R, limit_bytes: usize) -> Result<Self, TransportHardeningError> {
        if !(MIN_FRAME_LIMIT_BYTES..=MAX_FRAME_LIMIT_BYTES).contains(&limit_bytes) {
            return Err(TransportHardeningError::InvalidFrameLimit {
                actual: limit_bytes,
                min: MIN_FRAME_LIMIT_BYTES,
                max: MAX_FRAME_LIMIT_BYTES,
            });
        }
        Ok(Self {
            reader,
            limit_bytes,
            buffer: Vec::new(),
        })
    }

    pub fn with_default_limit(reader: R) -> Self {
        Self {
            reader,
            limit_bytes: DEFAULT_FRAME_LIMIT_BYTES,
            buffer: Vec::new(),
        }
    }

    pub const fn limit_bytes(&self) -> usize {
        self.limit_bytes
    }

    pub fn buffer_capacity(&self) -> usize {
        self.buffer.capacity()
    }

    pub fn read_frame(&mut self) -> Result<ReadFrameOutcome, TransportHardeningError> {
        self.buffer.clear();
        let mut oversized = false;
        let mut saw_any_byte = false;

        loop {
            let chunk = self.reader.fill_buf()?;
            if chunk.is_empty() {
                if !saw_any_byte {
                    return Ok(ReadFrameOutcome::Eof);
                }
                if oversized {
                    self.buffer.clear();
                    return Err(TransportHardeningError::FrameTooLarge {
                        limit_bytes: self.limit_bytes,
                    });
                }
                break;
            }

            saw_any_byte = true;
            let newline_pos = chunk.iter().position(|&b| b == b'\n');
            let take_len = match newline_pos {
                Some(pos) => pos,
                None => chunk.len(),
            };

            if !oversized {
                if self.buffer.len().saturating_add(take_len) > self.limit_bytes {
                    oversized = true;
                    self.buffer.clear();
                } else {
                    self.buffer.extend_from_slice(&chunk[..take_len]);
                }
            }

            let consume_len = match newline_pos {
                Some(pos) => pos + 1,
                None => chunk.len(),
            };
            self.reader.consume(consume_len);

            if newline_pos.is_some() {
                if oversized {
                    self.buffer.clear();
                    return Err(TransportHardeningError::FrameTooLarge {
                        limit_bytes: self.limit_bytes,
                    });
                }
                break;
            }
        }

        if self.buffer.last() == Some(&b'\r') {
            self.buffer.pop();
        }
        let text = String::from_utf8(self.buffer.clone())
            .map_err(|err| TransportHardeningError::InvalidUtf8(err.to_string()))?;
        Ok(ReadFrameOutcome::Frame(text))
    }
}
