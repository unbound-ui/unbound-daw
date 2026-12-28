use std::path::PathBuf;

use unbound_daw::views::file_dialog::{
    FileDialogKind, FileDialogOutcome, FileDialogPort, FileDialogRequest, HeadlessFileDialogStub,
};
use unbound_daw::views::shortcuts::{
    DEFAULT_DAW_SHORTCUTS, ShortcutCommand, ShortcutContext, ShortcutKey, ShortcutModifiers,
    resolve_global_shortcut,
};

#[test]
fn shortcuts_and_file_dialog_stub_work_deterministically() {
    assert!(!DEFAULT_DAW_SHORTCUTS.is_empty());
    let ctx = ShortcutContext::default();
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::TogglePlayStop)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::ToggleRecord)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Undo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY_SHIFT, ctx),
        Some(ShortcutCommand::Redo)
    );
    let text_ctx = ShortcutContext {
        text_input_focused: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, text_ctx),
        None
    );

    let mut stub = HeadlessFileDialogStub::new();
    stub.push_selected("/tmp/sample.wav");
    stub.push_selected("/tmp/mixdown.wav");

    let open = stub.pick_file(&FileDialogRequest::for_kind(FileDialogKind::ImportAudio));
    assert_eq!(
        open,
        FileDialogOutcome::Selected(PathBuf::from("/tmp/sample.wav"))
    );
    let save = stub.pick_file(
        &FileDialogRequest::for_kind(FileDialogKind::ExportWav).with_default_file_name("mix.wav"),
    );
    assert_eq!(
        save,
        FileDialogOutcome::Selected(PathBuf::from("/tmp/mixdown.wav"))
    );
    assert_eq!(stub.history().len(), 2);
}
