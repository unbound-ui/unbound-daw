pub mod copy;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use layout::ConsoleLayoutMetrics;
pub use render::{
    AcousticCalibrationConsoleView, KEY_ACOUSTIC_CAL_CANVAS, KEY_ACOUSTIC_CAL_ROOT,
    build_room_console_scene, render_room_console_commands,
};
pub use state::{
    Draw2dPrimitiveCount, MAX_CONSOLE_CURVE_POINTS, MAX_CONSOLE_ROWS, MAX_FOOTER_PRIMITIVES,
    MAX_HEADER_PRIMITIVES, MAX_PHASE_TABLE_PRIMITIVES, MAX_POINTS_LIST_PRIMITIVES,
    MAX_RESPONSE_CURVE_PRIMITIVES, MAX_ROOM_CONSOLE_PRIMITIVES, RoomCalibrationConsoleRow,
    RoomCalibrationConsoleState, RoomCalibrationIntent, RoomConsoleTab, SectionPrimitiveBreakdown,
};
pub use theme_bridge::AcousticCalibrationColors;
