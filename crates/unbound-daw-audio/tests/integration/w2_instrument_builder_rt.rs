use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{InstrumentBuilderRtCommand, create_instrument_builder_rt_channel};
use unbound_daw_dsp::nodes::multisample_builder::MultisampleBuilderProcessor;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

#[test]
fn rt_lock_free_rtrb_and_triple_buffer_zero_alloc_64_voice_stress() {
    let proc = MultisampleBuilderProcessor::new(48_000.0, RenderSeed::new(101));
    let (mut rt, mut ui_handle) = create_instrument_builder_rt_channel(proc);

    for offset in 0..64u8 {
        let key = 36 + (offset % 60);
        assert!(ui_handle.push_command(InstrumentBuilderRtCommand::NoteOn {
            midi_key: key,
            velocity: 100,
        }));
    }

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..32 {
            rt.process_rt_block(&mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt.published_frames(), 32);
    assert_eq!(ui_handle.dropped_commands(), 0);
    let telemetry = ui_handle.pull_latest_telemetry();
    assert_eq!(telemetry.published_frames, 32);
    assert_eq!(telemetry.processed_commands, 64);
    assert!(telemetry.voice.active_voice_count > 0);
    assert!(telemetry.voice.peak_left_linear.is_finite());
    assert!(telemetry.voice.peak_right_linear.is_finite());
}
