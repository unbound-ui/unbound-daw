pub mod copy;
pub mod demo_projects;
pub mod hub_view;
pub mod recent_store;
pub mod state;
pub mod templates;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use demo_projects::{
    DemoSongDescriptor, DemoSongId, build_demo_song_project, demo_song_catalog,
    demo_song_descriptor,
};
pub use hub_view::{
    build_demo_waveform_preview_commands, build_hero_accent_banner_commands,
    build_template_accent_bar_commands, build_welcome_hub_view,
};
pub use recent_store::{
    MAX_RECENT_PROJECTS, RECENT_STORE_SCHEMA_VERSION, RecentProjectEntry, RecentProjectStore,
    RecentStoreLoadResult,
};
pub use state::{WelcomeHubState, apply_welcome_hub_action};
pub use templates::{
    ProjectTemplateDescriptor, ProjectTemplateId, TemplateCategory, TemplateTrackPreview,
    build_template_project, filter_templates, template_catalog, template_descriptor,
};
pub use types::{
    KEY_WELCOME_ACTION_BLANK, KEY_WELCOME_ACTION_DISMISS, KEY_WELCOME_ACTION_OPEN_LOCAL,
    KEY_WELCOME_CONTENT_SCROLL, KEY_WELCOME_DEMO_CARD_BASE, KEY_WELCOME_DEMO_OPEN_BASE,
    KEY_WELCOME_DEMO_PLAY_BASE, KEY_WELCOME_HERO_BANNER, KEY_WELCOME_NAV_RAIL,
    KEY_WELCOME_RECENT_CARD_BASE, KEY_WELCOME_RECENT_OPEN_BASE, KEY_WELCOME_RECENT_PIN_BASE,
    KEY_WELCOME_RECENT_PRUNE_BTN, KEY_WELCOME_RECENT_REMOVE_BASE, KEY_WELCOME_ROOT,
    KEY_WELCOME_SEARCH_CLEAR_BTN, KEY_WELCOME_STARTUP_TOGGLE, KEY_WELCOME_STATUS_LINE,
    KEY_WELCOME_TAB_BASE, KEY_WELCOME_TEMPLATE_CARD_BASE, KEY_WELCOME_TEMPLATE_CATEGORY_BASE,
    KEY_WELCOME_TEMPLATE_CREATE_BASE, WelcomeHubAction, WelcomeHubError, WelcomeHubEvent,
    WelcomeHubTab, WelcomeHubViewportMetrics, indexed_welcome_key, welcome_hub_key,
};
