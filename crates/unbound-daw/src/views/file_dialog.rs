use std::collections::VecDeque;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileDialogKind {
    OpenProject,
    SaveProject,
    ImportMidi,
    ExportMidi,
    ImportAudio,
    ExportWav,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileDialogFilter {
    pub label: &'static str,
    pub extensions: &'static [&'static str],
}

pub const FILTER_PROJECT: FileDialogFilter = FileDialogFilter {
    label: "工程文件",
    extensions: &["udaw"],
};

pub const FILTER_MIDI: FileDialogFilter = FileDialogFilter {
    label: "MIDI 乐谱文件",
    extensions: &["mid", "midi"],
};

pub const FILTER_WAV: FileDialogFilter = FileDialogFilter {
    label: "WAV 音频文件",
    extensions: &["wav"],
};

impl FileDialogKind {
    pub const fn title(self) -> &'static str {
        match self {
            Self::OpenProject => "打开工程",
            Self::SaveProject => "保存工程",
            Self::ImportMidi => "导入 MIDI 乐谱",
            Self::ExportMidi => "导出 MIDI 乐谱",
            Self::ImportAudio => "导入 WAV 音频",
            Self::ExportWav => "导出 WAV 音频",
        }
    }

    pub const fn filter(self) -> FileDialogFilter {
        match self {
            Self::OpenProject | Self::SaveProject => FILTER_PROJECT,
            Self::ImportMidi | Self::ExportMidi => FILTER_MIDI,
            Self::ImportAudio | Self::ExportWav => FILTER_WAV,
        }
    }

    pub const fn is_save_dialog(self) -> bool {
        matches!(self, Self::SaveProject | Self::ExportMidi | Self::ExportWav)
    }

    pub const fn default_extension(self) -> &'static str {
        match self {
            Self::OpenProject | Self::SaveProject => "udaw",
            Self::ImportMidi | Self::ExportMidi => "mid",
            Self::ImportAudio | Self::ExportWav => "wav",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogRequest {
    pub kind: FileDialogKind,
    pub title: String,
    pub filter: FileDialogFilter,
    pub initial_dir: Option<PathBuf>,
    pub default_file_name: Option<String>,
}

impl FileDialogRequest {
    pub fn for_kind(kind: FileDialogKind) -> Self {
        Self {
            kind,
            title: kind.title().to_string(),
            filter: kind.filter(),
            initial_dir: None,
            default_file_name: None,
        }
    }

    pub fn with_initial_dir(mut self, dir: PathBuf) -> Self {
        self.initial_dir = Some(dir);
        self
    }

    pub fn with_default_file_name(mut self, name: impl Into<String>) -> Self {
        self.default_file_name = Some(name.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialogOutcome {
    Selected(PathBuf),
    Cancelled,
    Unavailable(String),
}

pub trait FileDialogPort: Send {
    fn pick_file(&mut self, request: &FileDialogRequest) -> FileDialogOutcome;
}

#[derive(Debug, Clone, Default)]
pub struct HeadlessFileDialogStub {
    queued_outcomes: VecDeque<FileDialogOutcome>,
    history: Vec<FileDialogRequest>,
}

impl HeadlessFileDialogStub {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_outcome(&mut self, outcome: FileDialogOutcome) {
        self.queued_outcomes.push_back(outcome);
    }

    pub fn push_selected(&mut self, path: impl Into<PathBuf>) {
        self.queued_outcomes
            .push_back(FileDialogOutcome::Selected(path.into()));
    }

    pub fn history(&self) -> &[FileDialogRequest] {
        &self.history
    }

    pub fn remaining_count(&self) -> usize {
        self.queued_outcomes.len()
    }
}

impl FileDialogPort for HeadlessFileDialogStub {
    fn pick_file(&mut self, request: &FileDialogRequest) -> FileDialogOutcome {
        self.history.push(request.clone());
        self.queued_outcomes
            .pop_front()
            .unwrap_or(FileDialogOutcome::Cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_stub_returns_fifo_outcomes_and_records_history() {
        let mut stub = HeadlessFileDialogStub::new();
        stub.push_selected("demo.udaw");
        stub.push_outcome(FileDialogOutcome::Cancelled);

        let req1 = FileDialogRequest::for_kind(FileDialogKind::OpenProject);
        let req2 = FileDialogRequest::for_kind(FileDialogKind::ExportWav)
            .with_default_file_name("mixdown.wav");

        assert_eq!(
            stub.pick_file(&req1),
            FileDialogOutcome::Selected(PathBuf::from("demo.udaw"))
        );
        assert_eq!(stub.pick_file(&req2), FileDialogOutcome::Cancelled);
        assert_eq!(stub.pick_file(&req1), FileDialogOutcome::Cancelled);
        assert_eq!(stub.history().len(), 3);
        assert_eq!(stub.history()[0].filter, FILTER_PROJECT);
        assert_eq!(stub.history()[1].filter, FILTER_WAV);
        assert!(stub.history()[1].kind.is_save_dialog());
    }
}
