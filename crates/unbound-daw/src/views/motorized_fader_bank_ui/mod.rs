pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::build_fader_bank_commands;
pub use state::{
    FADER_14BIT_MAX, FADER_BANK_PRIMITIVE_BUDGET, FADER_BANK_STRIP_COUNT, FaderBankDrawBudget,
    FaderBankHitKind, FaderBankRect, FaderBankViewState, FaderStripViewItem, VPOT_LED_COUNT,
    default_demo_state, estimate_fader_bank_primitives, fader_14bit_to_norm, fader_norm_to_14bit,
    hit_test_fader_bank, layout_fader_bank_hit_rects,
};
