use super::types::{AiJournalEntry, JournalError};

pub const DEFAULT_MAX_NDJSON_LINE_BYTES: usize = 1_048_576;
pub const DEFAULT_MAX_NDJSON_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NdjsonCodecLimits {
    pub max_line_bytes: usize,
    pub max_entries: usize,
}

impl Default for NdjsonCodecLimits {
    fn default() -> Self {
        Self {
            max_line_bytes: DEFAULT_MAX_NDJSON_LINE_BYTES,
            max_entries: DEFAULT_MAX_NDJSON_ENTRIES,
        }
    }
}

pub fn encode_ndjson(
    entries: &[AiJournalEntry],
    limits: NdjsonCodecLimits,
) -> Result<String, JournalError> {
    if entries.len() > limits.max_entries {
        return Err(JournalError::TooManyEntries {
            limit: limits.max_entries,
        });
    }
    let mut output = String::new();
    for (idx, entry) in entries.iter().enumerate() {
        let line = serde_json::to_string(entry)
            .map_err(|err| JournalError::Serialization(err.to_string()))?;
        if line.len() > limits.max_line_bytes {
            return Err(JournalError::LineTooLong {
                line_number: idx + 1,
                limit_bytes: limits.max_line_bytes,
            });
        }
        output.push_str(&line);
        output.push('\n');
    }
    Ok(output)
}

pub fn decode_ndjson(
    input: &str,
    limits: NdjsonCodecLimits,
) -> Result<Vec<AiJournalEntry>, JournalError> {
    let mut entries = Vec::new();
    for (idx, raw_line) in input.split('\n').enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.trim().is_empty() {
            continue;
        }
        let line_number = idx + 1;
        if line.len() > limits.max_line_bytes {
            return Err(JournalError::LineTooLong {
                line_number,
                limit_bytes: limits.max_line_bytes,
            });
        }
        if entries.len() >= limits.max_entries {
            return Err(JournalError::TooManyEntries {
                limit: limits.max_entries,
            });
        }
        let entry: AiJournalEntry =
            serde_json::from_str(line).map_err(|err| JournalError::MalformedNdjsonLine {
                line_number,
                message: err.to_string(),
            })?;
        entries.push(entry);
    }
    Ok(entries)
}
