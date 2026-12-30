pub mod model;
pub mod persistence;
pub mod registry;

#[cfg(test)]
mod tests;

pub use model::{
    ActiveStudioSlotId, CommercialPerspectiveId, DrawerDomainId, PerspectiveError, PerspectiveSpec,
    SidebarPolicy, StudioDescriptor, WorkspacePerspectiveState,
};
pub use persistence::{
    WORKSPACE_PERSPECTIVE_EXTENSION_KEY, WORKSPACE_PERSPECTIVE_SCHEMA_VERSION,
    WorkspacePerspectiveEnvelope, build_workspace_perspective_envelope,
    compute_workspace_perspective_checksum_hex, compute_workspace_perspective_checksum_u64,
    decode_workspace_perspective_json, encode_workspace_perspective_json,
    load_workspace_perspective_from_project, load_workspace_perspective_or_default,
    save_workspace_perspective_to_project,
};
pub use registry::{DefaultPerspectiveRegistry, PerspectiveRegistryPort};
