pub mod canvas;
pub mod copy;
pub mod state;
pub mod view;

pub use canvas::{
    MAX_DUCKING_SCOPE_DRAW_COMMANDS, MAX_FILTER_CURVE_DRAW_COMMANDS, build_ducking_scope_commands,
    build_sidechain_filter_curve_commands,
};
pub use copy::UI_COPY_CATALOG;
pub use state::{
    BusEndpointInfo, SidechainRoutingAction, SidechainRoutingViewState, TrackEndpointInfo,
};
pub use view::{
    KEY_DUCKING_SCOPE_CANVAS, KEY_FILTER_CURVE_CANVAS, KEY_PARALLEL_WIZARD_CARD,
    KEY_ROUTING_MATRIX_CARD, KEY_SIDECHAIN_SELECTOR_CARD, KEY_SIDECHAIN_WORKBENCH_ROOT,
    SidechainRoutingHarnessApp, build_sidechain_routing_workbench,
};
