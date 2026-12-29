use crate::views::content_browser::copy::{
    COPY_DROP_HINT_MASTER_INSERT, COPY_DROP_HINT_NEW_INSTRUMENT, COPY_DROP_HINT_PROJECT_WORKSPACE,
    COPY_DROP_HINT_TRACK_INSERT, COPY_DROP_HINT_TRACK_INSTRUMENT, COPY_DROP_INCOMPATIBLE_DEMO,
    COPY_DROP_INCOMPATIBLE_FX, COPY_DROP_INCOMPATIBLE_INSTRUMENT,
    COPY_DROP_INCOMPATIBLE_MASTERING,
};
use crate::views::content_browser::types::{
    BrowserDragPayload, BrowserDropTarget, BrowserItem, BrowserItemKind, ContentBrowserError,
    EmittedBrowserEvent, QuickLoadContext,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropCompatibility {
    Compatible { hint: &'static str },
    Incompatible { reason: &'static str },
}

impl DropCompatibility {
    pub const fn is_compatible(self) -> bool {
        matches!(self, Self::Compatible { .. })
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::Compatible { hint } => hint,
            Self::Incompatible { reason } => reason,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDragSession {
    pub payload: BrowserDragPayload,
    pub hovered_target: Option<BrowserDropTarget>,
    pub compatibility: Option<DropCompatibility>,
}

impl ActiveDragSession {
    pub fn from_item(item: &BrowserItem) -> Self {
        Self {
            payload: BrowserDragPayload {
                item_id: item.id.clone(),
                item_name: item.name.clone(),
                kind: item.kind,
                category_path: item.category_path.clone(),
            },
            hovered_target: None,
            compatibility: None,
        }
    }

    pub fn hover(&mut self, target: Option<BrowserDropTarget>) {
        self.hovered_target = target;
        self.compatibility = target.map(|t| validate_drop_compatibility(self.payload.kind, t));
    }
}

pub const fn validate_drop_compatibility(
    kind: BrowserItemKind,
    target: BrowserDropTarget,
) -> DropCompatibility {
    match (kind, target) {
        (
            BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset,
            BrowserDropTarget::TrackInstrument(_),
        ) => DropCompatibility::Compatible {
            hint: COPY_DROP_HINT_TRACK_INSTRUMENT,
        },
        (
            BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset,
            BrowserDropTarget::NewInstrumentTrack,
        ) => DropCompatibility::Compatible {
            hint: COPY_DROP_HINT_NEW_INSTRUMENT,
        },
        (BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset, _) => {
            DropCompatibility::Incompatible {
                reason: COPY_DROP_INCOMPATIBLE_INSTRUMENT,
            }
        }
        (BrowserItemKind::FxChainPreset, BrowserDropTarget::TrackInsertSlot { .. }) => {
            DropCompatibility::Compatible {
                hint: COPY_DROP_HINT_TRACK_INSERT,
            }
        }
        (BrowserItemKind::FxChainPreset, BrowserDropTarget::MasterInsertSlot { .. }) => {
            DropCompatibility::Compatible {
                hint: COPY_DROP_HINT_MASTER_INSERT,
            }
        }
        (BrowserItemKind::FxChainPreset, _) => DropCompatibility::Incompatible {
            reason: COPY_DROP_INCOMPATIBLE_FX,
        },
        (BrowserItemKind::MasteringStripPreset, BrowserDropTarget::MasterInsertSlot { .. }) => {
            DropCompatibility::Compatible {
                hint: COPY_DROP_HINT_MASTER_INSERT,
            }
        }
        (BrowserItemKind::MasteringStripPreset, _) => DropCompatibility::Incompatible {
            reason: COPY_DROP_INCOMPATIBLE_MASTERING,
        },
        (BrowserItemKind::DemoSong, BrowserDropTarget::ProjectWorkspace) => {
            DropCompatibility::Compatible {
                hint: COPY_DROP_HINT_PROJECT_WORKSPACE,
            }
        }
        (BrowserItemKind::DemoSong, _) => DropCompatibility::Incompatible {
            reason: COPY_DROP_INCOMPATIBLE_DEMO,
        },
    }
}

pub fn resolve_drop_action(
    item_id: &str,
    kind: BrowserItemKind,
    target: BrowserDropTarget,
) -> Result<EmittedBrowserEvent, ContentBrowserError> {
    if !validate_drop_compatibility(kind, target).is_compatible() {
        return Err(ContentBrowserError::IncompatibleDropTarget {
            item_id: item_id.to_string(),
            target,
        });
    }
    let id = item_id.to_string();
    let event = match (kind, target) {
        (
            BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset,
            BrowserDropTarget::TrackInstrument(track_id),
        ) => EmittedBrowserEvent::LoadInstrumentToTrack {
            item_id: id,
            track_id,
        },
        (
            BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset,
            BrowserDropTarget::NewInstrumentTrack,
        ) => EmittedBrowserEvent::LoadInstrumentToNewTrack { item_id: id },
        (
            BrowserItemKind::FxChainPreset,
            BrowserDropTarget::TrackInsertSlot {
                track_id,
                slot_index,
            },
        ) => EmittedBrowserEvent::LoadFxToTrackInsert {
            item_id: id,
            track_id,
            slot_index,
        },
        (BrowserItemKind::FxChainPreset, BrowserDropTarget::MasterInsertSlot { slot_index }) => {
            EmittedBrowserEvent::LoadFxToMasterInsert {
                item_id: id,
                slot_index,
            }
        }
        (
            BrowserItemKind::MasteringStripPreset,
            BrowserDropTarget::MasterInsertSlot { slot_index },
        ) => EmittedBrowserEvent::LoadMasteringToMasterInsert {
            item_id: id,
            slot_index,
        },
        (BrowserItemKind::DemoSong, BrowserDropTarget::ProjectWorkspace) => {
            EmittedBrowserEvent::OpenDemoSong { item_id: id }
        }
        _ => {
            return Err(ContentBrowserError::IncompatibleDropTarget {
                item_id: id,
                target,
            });
        }
    };
    Ok(event)
}

pub fn resolve_quick_load_action(
    item: &BrowserItem,
    ctx: QuickLoadContext,
) -> EmittedBrowserEvent {
    let item_id = item.id.clone();
    match item.kind {
        BrowserItemKind::InstrumentPreset | BrowserItemKind::DrumKitPreset => {
            if let Some(track_id) = ctx.selected_track_id {
                EmittedBrowserEvent::LoadInstrumentToTrack { item_id, track_id }
            } else {
                EmittedBrowserEvent::LoadInstrumentToNewTrack { item_id }
            }
        }
        BrowserItemKind::FxChainPreset => {
            if let Some(track_id) = ctx.selected_track_id {
                EmittedBrowserEvent::LoadFxToTrackInsert {
                    item_id,
                    track_id,
                    slot_index: ctx.selected_insert_slot,
                }
            } else {
                EmittedBrowserEvent::LoadFxToMasterInsert {
                    item_id,
                    slot_index: ctx.master_insert_slot,
                }
            }
        }
        BrowserItemKind::MasteringStripPreset => EmittedBrowserEvent::LoadMasteringToMasterInsert {
            item_id,
            slot_index: ctx.master_insert_slot,
        },
        BrowserItemKind::DemoSong => EmittedBrowserEvent::OpenDemoSong { item_id },
    }
}
