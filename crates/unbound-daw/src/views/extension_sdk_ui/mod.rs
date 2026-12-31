pub mod copy;
pub mod layout;
pub mod view_model;

#[cfg(test)]
mod tests;

pub use crate::views::extension_sdk_ui::copy::UI_COPY_CATALOG;
pub use crate::views::extension_sdk_ui::layout::{
    EXTENSION_SDK_UI_MAX_PRIMITIVES, PanelColors, RenderStats, render_extension_sdk_panel,
    render_extension_sdk_panel_with_stats,
};
pub use crate::views::extension_sdk_ui::view_model::{
    ExtensionCardStatus, ExtensionCardView, ExtensionPanelAction, ExtensionPanelTab,
    ExtensionSdkPanelViewModel,
};

pub type Draw2dPrimitive = unbound_ui::widgets::Draw2dCommand;
