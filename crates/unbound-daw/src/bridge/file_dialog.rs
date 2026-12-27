use crate::views::file_dialog::FileDialogPort;
#[cfg(not(feature = "native-file-dialog"))]
use crate::views::file_dialog::HeadlessFileDialogStub;
#[cfg(feature = "native-file-dialog")]
use crate::views::file_dialog::{FileDialogOutcome, FileDialogRequest};

#[cfg(feature = "native-file-dialog")]
#[derive(Debug, Default, Clone, Copy)]
pub struct NativeRfdFileDialogAdapter;

#[cfg(feature = "native-file-dialog")]
impl FileDialogPort for NativeRfdFileDialogAdapter {
    fn pick_file(&mut self, request: &FileDialogRequest) -> FileDialogOutcome {
        let mut dialog = rfd::FileDialog::new()
            .set_title(&request.title)
            .add_filter(request.filter.label, request.filter.extensions);
        if let Some(dir) = &request.initial_dir
            && dir.is_dir()
        {
            dialog = dialog.set_directory(dir);
        }
        if let Some(name) = &request.default_file_name
            && !name.trim().is_empty()
        {
            dialog = dialog.set_file_name(name);
        }
        let chosen = if request.kind.is_save_dialog() {
            dialog.save_file()
        } else {
            dialog.pick_file()
        };
        match chosen {
            Some(path) => FileDialogOutcome::Selected(path),
            None => FileDialogOutcome::Cancelled,
        }
    }
}

pub fn default_file_dialog_port() -> Box<dyn FileDialogPort> {
    #[cfg(feature = "native-file-dialog")]
    {
        Box::new(NativeRfdFileDialogAdapter)
    }
    #[cfg(not(feature = "native-file-dialog"))]
    {
        Box::new(HeadlessFileDialogStub::new())
    }
}
