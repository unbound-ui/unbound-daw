use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use super::error::StreamingStemExportError;

const JOURNAL_HEADER: &str = "UNBOUND_STREAMING_EXPORT_CHECKPOINT_V1";

#[derive(Debug, Clone)]
pub struct ExportCancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl Default for ExportCancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl ExportCancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn reset(&self) {
        self.cancelled.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportStage {
    Preflight,
    Pass1LoudnessScan,
    Pass2StreamRender,
    Finalizing,
    Cancelled,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportProgressEvent {
    pub stage: ExportStage,
    pub stem_index: usize,
    pub total_stems: usize,
    pub stem_id: Option<String>,
    pub completed_frames: u64,
    pub total_frames: u64,
    pub progress_percent: f64,
    pub bytes_written: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCheckpointEntry {
    pub stem_id: String,
    pub output_path: PathBuf,
    pub sha256_hex: String,
    pub bytes_written: u64,
    pub frames_written: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCheckpointJournal {
    pub journal_path: PathBuf,
    pub entries: BTreeMap<String, ExportCheckpointEntry>,
}

impl ExportCheckpointJournal {
    pub fn new(journal_path: PathBuf) -> Self {
        Self {
            journal_path,
            entries: BTreeMap::new(),
        }
    }

    pub fn load_or_new(journal_path: PathBuf) -> Result<Self, StreamingStemExportError> {
        if !journal_path.exists() {
            return Ok(Self::new(journal_path));
        }
        let content = fs::read_to_string(&journal_path)?;
        Self::parse_from_str(journal_path, &content)
    }

    pub fn record_completed(&mut self, entry: ExportCheckpointEntry) {
        self.entries.insert(entry.stem_id.clone(), entry);
    }

    pub fn is_completed(&self, stem_id: &str) -> bool {
        self.entries.contains_key(stem_id)
    }

    pub fn get(&self, stem_id: &str) -> Option<&ExportCheckpointEntry> {
        self.entries.get(stem_id)
    }

    pub fn completed_count(&self) -> usize {
        self.entries.len()
    }

    pub fn format_to_string(&self) -> String {
        let mut out = String::from(JOURNAL_HEADER);
        out.push('\n');
        for entry in self.entries.values() {
            let escaped_id = escape_field(&entry.stem_id);
            let escaped_path = escape_field(&entry.output_path.to_string_lossy());
            let escaped_sha = escape_field(&entry.sha256_hex);
            out.push_str(&format!(
                "{escaped_id}\t{escaped_path}\t{escaped_sha}\t{}\t{}\n",
                entry.bytes_written, entry.frames_written
            ));
        }
        out
    }

    pub fn parse_from_str(
        journal_path: PathBuf,
        content: &str,
    ) -> Result<Self, StreamingStemExportError> {
        let mut lines = content.lines();
        let Some(header) = lines.next() else {
            return Err(StreamingStemExportError::CheckpointParse(String::from(
                "empty checkpoint journal",
            )));
        };
        if header.trim() != JOURNAL_HEADER {
            return Err(StreamingStemExportError::CheckpointParse(format!(
                "unexpected header '{header}'"
            )));
        }
        let mut entries = BTreeMap::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 5 {
                return Err(StreamingStemExportError::CheckpointParse(format!(
                    "expected 5 fields, got {}",
                    fields.len()
                )));
            }
            let stem_id = unescape_field(fields[0])?;
            let output_path = PathBuf::from(unescape_field(fields[1])?);
            let sha256_hex = unescape_field(fields[2])?;
            let bytes_written = fields[3].parse::<u64>().map_err(|e| {
                StreamingStemExportError::CheckpointParse(format!("invalid bytes_written: {e}"))
            })?;
            let frames_written = fields[4].parse::<u64>().map_err(|e| {
                StreamingStemExportError::CheckpointParse(format!("invalid frames_written: {e}"))
            })?;
            entries.insert(
                stem_id.clone(),
                ExportCheckpointEntry {
                    stem_id,
                    output_path,
                    sha256_hex,
                    bytes_written,
                    frames_written,
                },
            );
        }
        Ok(Self {
            journal_path,
            entries,
        })
    }

    pub fn persist_atomic(&self) -> Result<(), StreamingStemExportError> {
        if let Some(parent) = self.journal_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let tmp_path = temp_journal_path(&self.journal_path);
        {
            let mut file = File::create(&tmp_path)?;
            let serialized = self.format_to_string();
            file.write_all(serialized.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp_path, &self.journal_path)?;
        Ok(())
    }
}

fn temp_journal_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(value: &str) -> Result<String, StreamingStemExportError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let Some(next) = chars.next() else {
                return Err(StreamingStemExportError::CheckpointParse(String::from(
                    "dangling escape sequence",
                )));
            };
            match next {
                '\\' => out.push('\\'),
                't' => out.push('\t'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                other => {
                    return Err(StreamingStemExportError::CheckpointParse(format!(
                        "invalid escape '\\{other}'"
                    )));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}
