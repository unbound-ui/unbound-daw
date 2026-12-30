use crate::keymap::types::{
    BindingTarget, BuiltinCommandId, KeyBindingEntry, KeyChord, KeyCode, KeyModifiers, KeyScope,
    KeymapPresetId,
};

fn entry(cmd: BuiltinCommandId, scope: KeyScope, chord: KeyChord) -> KeyBindingEntry {
    KeyBindingEntry {
        target: BindingTarget::Builtin(cmd),
        scope,
        chord: Some(chord),
    }
}

pub fn build_preset_bindings(preset: KeymapPresetId) -> Vec<KeyBindingEntry> {
    match preset {
        KeymapPresetId::Default => build_default_preset(),
        KeymapPresetId::ElectronicLive => build_electronic_live_preset(),
        KeymapPresetId::ArrangementRecording => build_arrangement_recording_preset(),
        KeymapPresetId::TraditionalMixing => build_traditional_mixing_preset(),
    }
}

fn build_default_preset() -> Vec<KeyBindingEntry> {
    vec![
        entry(
            BuiltinCommandId::TogglePlayStop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Space),
        ),
        entry(
            BuiltinCommandId::StopTransport,
            KeyScope::Global,
            KeyChord::new(KeyCode::Space, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ToggleRecord,
            KeyScope::Global,
            KeyChord::bare(KeyCode::KeyR),
        ),
        entry(
            BuiltinCommandId::ToggleLoop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::KeyL),
        ),
        entry(
            BuiltinCommandId::Undo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::Redo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::OpenCommandPalette,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyK, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::OpenShortcutCheatsheet,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F1),
        ),
        entry(
            BuiltinCommandId::OpenProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyO, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::SaveProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyS, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ImportMidi,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyM, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ImportAudio,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyI, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ExportWav,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyE, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::CancelActiveEdit,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Escape),
        ),
        entry(
            BuiltinCommandId::RenameSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F2),
        ),
        entry(
            BuiltinCommandId::DeleteSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Delete),
        ),
        entry(
            BuiltinCommandId::SplitAtPlayhead,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyS),
        ),
        entry(
            BuiltinCommandId::DuplicateClip,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyD, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ToggleAutomationOverlay,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyA),
        ),
        entry(
            BuiltinCommandId::ToggleSnapToGrid,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyG),
        ),
        entry(
            BuiltinCommandId::ZoomInTimeline,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::Plus, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomOutTimeline,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::Minus, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomReset,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::Digit0, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::AddMicroFade,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::PRIMARY_ALT),
        ),
        entry(
            BuiltinCommandId::NormalizeClipName,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyN, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ConsolidateClips,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyJ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::QuantizeNotes,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyQ),
        ),
        entry(
            BuiltinCommandId::LegatoNotes,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::KeyL, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveUp,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowUp, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveDown,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowDown, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ToggleScaleHighlight,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyH),
        ),
        entry(
            BuiltinCommandId::ToggleVelocityLane,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyV),
        ),
        entry(
            BuiltinCommandId::ToggleTrackMute,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyM),
        ),
        entry(
            BuiltinCommandId::ToggleTrackSolo,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyS, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ToggleTrackArm,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyR, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ResetFaderZeroDb,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::Digit0, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::ToggleMixerSendView,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyX),
        ),
        entry(
            BuiltinCommandId::CreateGroupBus,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyG, KeyModifiers::PRIMARY),
        ),
    ]
}

fn build_electronic_live_preset() -> Vec<KeyBindingEntry> {
    vec![
        entry(
            BuiltinCommandId::TogglePlayStop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Space),
        ),
        entry(
            BuiltinCommandId::StopTransport,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Enter),
        ),
        entry(
            BuiltinCommandId::ToggleRecord,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F9),
        ),
        entry(
            BuiltinCommandId::ToggleLoop,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyL, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::Undo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::Redo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyY, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::OpenCommandPalette,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::OpenShortcutCheatsheet,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F1),
        ),
        entry(
            BuiltinCommandId::OpenProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyO, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::SaveProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyS, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ImportMidi,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyM, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ImportAudio,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyI, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ExportWav,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyR, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::CancelActiveEdit,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Escape),
        ),
        entry(
            BuiltinCommandId::RenameSelection,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyR, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::DeleteSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Delete),
        ),
        entry(
            BuiltinCommandId::SplitAtPlayhead,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyE, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::DuplicateClip,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyD, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ToggleAutomationOverlay,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyA),
        ),
        entry(
            BuiltinCommandId::ToggleSnapToGrid,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::Digit4, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomInTimeline,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::Plus),
        ),
        entry(
            BuiltinCommandId::ZoomOutTimeline,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::Minus),
        ),
        entry(
            BuiltinCommandId::ZoomReset,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyW),
        ),
        entry(
            BuiltinCommandId::AddMicroFade,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::PRIMARY_ALT),
        ),
        entry(
            BuiltinCommandId::NormalizeClipName,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyN, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ConsolidateClips,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyJ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::QuantizeNotes,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::KeyU, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::LegatoNotes,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::KeyL, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveUp,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowUp, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveDown,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowDown, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ToggleScaleHighlight,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyB),
        ),
        entry(
            BuiltinCommandId::ToggleVelocityLane,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyV),
        ),
        entry(
            BuiltinCommandId::ToggleTrackMute,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::Digit0),
        ),
        entry(
            BuiltinCommandId::ToggleTrackSolo,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyS),
        ),
        entry(
            BuiltinCommandId::ToggleTrackArm,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyC),
        ),
        entry(
            BuiltinCommandId::ResetFaderZeroDb,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::Digit0, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::ToggleMixerSendView,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::Tab),
        ),
        entry(
            BuiltinCommandId::CreateGroupBus,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyG, KeyModifiers::PRIMARY),
        ),
    ]
}

fn build_arrangement_recording_preset() -> Vec<KeyBindingEntry> {
    vec![
        entry(
            BuiltinCommandId::TogglePlayStop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Space),
        ),
        entry(
            BuiltinCommandId::StopTransport,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Enter),
        ),
        entry(
            BuiltinCommandId::ToggleRecord,
            KeyScope::Global,
            KeyChord::bare(KeyCode::KeyR),
        ),
        entry(
            BuiltinCommandId::ToggleLoop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::KeyC),
        ),
        entry(
            BuiltinCommandId::Undo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::Redo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::OpenCommandPalette,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyK, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::OpenShortcutCheatsheet,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyK, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::OpenProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyO, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::SaveProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyS, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ImportMidi,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyM, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ImportAudio,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyI, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ExportWav,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyB, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::CancelActiveEdit,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Escape),
        ),
        entry(
            BuiltinCommandId::RenameSelection,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyN, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::DeleteSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Delete),
        ),
        entry(
            BuiltinCommandId::SplitAtPlayhead,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyT, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::DuplicateClip,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyR, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ToggleAutomationOverlay,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyA),
        ),
        entry(
            BuiltinCommandId::ToggleSnapToGrid,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyG, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomInTimeline,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::ArrowRight, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomOutTimeline,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::ArrowLeft, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ZoomReset,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyZ),
        ),
        entry(
            BuiltinCommandId::AddMicroFade,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::PRIMARY_ALT),
        ),
        entry(
            BuiltinCommandId::NormalizeClipName,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyN, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ConsolidateClips,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyJ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::QuantizeNotes,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyQ),
        ),
        entry(
            BuiltinCommandId::LegatoNotes,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::Slash, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveUp,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowUp, KeyModifiers::SHIFT_ALT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveDown,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowDown, KeyModifiers::SHIFT_ALT),
        ),
        entry(
            BuiltinCommandId::ToggleScaleHighlight,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyH),
        ),
        entry(
            BuiltinCommandId::ToggleVelocityLane,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyV),
        ),
        entry(
            BuiltinCommandId::ToggleTrackMute,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyM),
        ),
        entry(
            BuiltinCommandId::ToggleTrackSolo,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyS),
        ),
        entry(
            BuiltinCommandId::ToggleTrackArm,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyR, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ResetFaderZeroDb,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::Digit0, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::ToggleMixerSendView,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyX),
        ),
        entry(
            BuiltinCommandId::CreateGroupBus,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyD, KeyModifiers::PRIMARY_SHIFT),
        ),
    ]
}

fn build_traditional_mixing_preset() -> Vec<KeyBindingEntry> {
    vec![
        entry(
            BuiltinCommandId::TogglePlayStop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Space),
        ),
        entry(
            BuiltinCommandId::StopTransport,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Digit0),
        ),
        entry(
            BuiltinCommandId::ToggleRecord,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F8),
        ),
        entry(
            BuiltinCommandId::ToggleLoop,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Slash),
        ),
        entry(
            BuiltinCommandId::Undo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::Redo,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyZ, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::OpenCommandPalette,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyK, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::OpenShortcutCheatsheet,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F1),
        ),
        entry(
            BuiltinCommandId::OpenProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyO, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::SaveProject,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyS, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ImportMidi,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyM, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ImportAudio,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyI, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ExportWav,
            KeyScope::Global,
            KeyChord::new(KeyCode::KeyE, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::CancelActiveEdit,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Escape),
        ),
        entry(
            BuiltinCommandId::RenameSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::F2),
        ),
        entry(
            BuiltinCommandId::DeleteSelection,
            KeyScope::Global,
            KeyChord::bare(KeyCode::Delete),
        ),
        entry(
            BuiltinCommandId::SplitAtPlayhead,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyX, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::DuplicateClip,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyD, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::ToggleAutomationOverlay,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::F6),
        ),
        entry(
            BuiltinCommandId::ToggleSnapToGrid,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyJ),
        ),
        entry(
            BuiltinCommandId::ZoomInTimeline,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyH),
        ),
        entry(
            BuiltinCommandId::ZoomOutTimeline,
            KeyScope::Timeline,
            KeyChord::bare(KeyCode::KeyG),
        ),
        entry(
            BuiltinCommandId::ZoomReset,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::AddMicroFade,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyF, KeyModifiers::PRIMARY_ALT),
        ),
        entry(
            BuiltinCommandId::NormalizeClipName,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyN, KeyModifiers::PRIMARY_SHIFT),
        ),
        entry(
            BuiltinCommandId::ConsolidateClips,
            KeyScope::Timeline,
            KeyChord::new(KeyCode::KeyB, KeyModifiers::PRIMARY),
        ),
        entry(
            BuiltinCommandId::QuantizeNotes,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyQ),
        ),
        entry(
            BuiltinCommandId::LegatoNotes,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::KeyL, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveUp,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowUp, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::TransposeOctaveDown,
            KeyScope::PianoRoll,
            KeyChord::new(KeyCode::ArrowDown, KeyModifiers::SHIFT),
        ),
        entry(
            BuiltinCommandId::ToggleScaleHighlight,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyK),
        ),
        entry(
            BuiltinCommandId::ToggleVelocityLane,
            KeyScope::PianoRoll,
            KeyChord::bare(KeyCode::KeyV),
        ),
        entry(
            BuiltinCommandId::ToggleTrackMute,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyM),
        ),
        entry(
            BuiltinCommandId::ToggleTrackSolo,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyS),
        ),
        entry(
            BuiltinCommandId::ToggleTrackArm,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::KeyR),
        ),
        entry(
            BuiltinCommandId::ResetFaderZeroDb,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::Digit0, KeyModifiers::ALT),
        ),
        entry(
            BuiltinCommandId::ToggleMixerSendView,
            KeyScope::Mixer,
            KeyChord::bare(KeyCode::F3),
        ),
        entry(
            BuiltinCommandId::CreateGroupBus,
            KeyScope::Mixer,
            KeyChord::new(KeyCode::KeyG, KeyModifiers::PRIMARY),
        ),
    ]
}
