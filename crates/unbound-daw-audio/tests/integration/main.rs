use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

mod cpal_and_adapter;
mod realtime_bridge_and_null_clock;
