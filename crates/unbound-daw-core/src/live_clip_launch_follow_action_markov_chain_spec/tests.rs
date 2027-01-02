use super::FollowActionKind::*;
use super::LaunchQuantization::*;
use super::ManualPreemptionPolicy::*;
use super::PhaseContinuationMode::*;
use super::*;

fn add(
    d: &mut ClipDeckSpec,
    id: u32,
    len: u64,
    q: LaunchQuantization,
    p: PhaseContinuationMode,
    fa: DualChannelFollowAction,
) -> Result<(), MarkovSpecError> {
    d.insert_slot(ClipSlotSpec {
        slot_id: id,
        name: format!("片段{id}"),
        length_ticks: len,
        launch_quantization: q,
        phase_mode: p,
        follow_action: fa,
    })
}

fn fa(
    after: u64,
    a: FollowActionKind,
    wa: u32,
    b: FollowActionKind,
    wb: u32,
) -> DualChannelFollowAction {
    DualChannelFollowAction::new(after, a, wa, b, wb)
}

fn cmd(
    tick: u64,
    target: MarkovState,
    policy: ManualPreemptionPolicy,
    q: LaunchQuantization,
    p: PhaseContinuationMode,
    reason: &str,
) -> ManualPreemptionCommand {
    ManualPreemptionCommand {
        request_tick: tick,
        target,
        policy,
        quantization: q,
        phase_mode: p,
        reason_zh: reason.to_string(),
    }
}

fn build_live_deck() -> Result<ClipDeckSpec, MarkovSpecError> {
    let cfg = MarkovEngineConfig::default_live();
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let r = ResetToStart;
    let l = Legato;
    add(
        &mut d,
        0,
        bar * 2,
        OneBar,
        r,
        fa(bar, PlayNext, 70, PlayAny, 30),
    )?;
    add(
        &mut d,
        1,
        bar * 2,
        OneBar,
        l,
        fa(bar, PlayNext, 50, PlayOther, 50),
    )?;
    add(
        &mut d,
        2,
        bar,
        Quarter,
        l,
        fa(bar, PlayPrev, 40, JumpTo(3), 60),
    )?;
    add(
        &mut d,
        3,
        bar,
        FourBars,
        r,
        fa(bar, PlayFirst, 60, Stop, 40),
    )?;
    Ok(d)
}

#[test]
fn quantization_grids_and_legato_phase_exact() -> Result<(), MarkovSpecError> {
    let ppqn = default_ppqn();
    let sig = TimeSignature::new(4, 4)?;
    assert_eq!(Immediate.align_tick(123, ppqn, sig)?, 123);
    assert_eq!(Sixteenth.align_tick(241, ppqn, sig)?, 480);
    assert_eq!(Quarter.align_tick(961, ppqn, sig)?, 1920);
    assert_eq!(OneBar.align_tick(1, ppqn, sig)?, 3840);
    assert_eq!(FourBars.align_tick(3841, ppqn, sig)?, 15_360);
    assert_eq!(ResetToStart.compute_start_phase(5000, 3840), 0);
    assert_eq!(Legato.compute_start_phase(5000, 3840), 1160);
    assert_eq!(Legato.compute_start_phase(100, 0), 0);
    assert_eq!(OneBar.label_zh(), "1 小节量化网格");
    assert_eq!(Legato.label_zh(), "连奏相位延续");
    Ok(())
}

#[test]
fn transition_matrix_row_sums_and_probs() -> Result<(), MarkovSpecError> {
    let deck = build_live_deck()?;
    let m = deck.build_transition_matrix()?;
    for id in 0..4 {
        assert_eq!(m.row_sum_bps(MarkovState::PlayingClip(id)), 10_000);
    }
    assert_eq!(m.row_sum_bps(MarkovState::Stopped), 10_000);
    let p01 = m.transition_prob(MarkovState::PlayingClip(0), MarkovState::PlayingClip(1));
    assert_eq!(p01, RationalProb::new_reduced(31, 40));
    assert_eq!(p01.to_bps(), 7750);
    let p3s = m.transition_prob(MarkovState::PlayingClip(3), MarkovState::Stopped);
    assert_eq!(p3s, RationalProb::new_reduced(2, 5));
    assert_eq!(p3s.to_bps(), 4000);
    Ok(())
}

#[test]
fn deterministic_prng_and_identical_replay() -> Result<(), MarkovSpecError> {
    let deck = build_live_deck()?;
    let seed = 0x2027_0101_0071_ABCD;
    let mut p1 = DeterministicPrng::from_seed(seed);
    let mut p2 = DeterministicPrng::from_seed(seed);
    for _ in 0..24 {
        assert_eq!(p1.next_u64(), p2.next_u64());
        assert_eq!(p1.next_bounded(100), p2.next_bounded(100));
    }
    assert_eq!(p1.current_state(), p2.current_state());

    let manual = vec![cmd(
        7000,
        MarkovState::PlayingClip(1),
        CancelPendingAndQuantize,
        OneBar,
        Legato,
        "切入低音",
    )];
    assert!(LiveFollowActionEngine::verify_deterministic_replay(
        &deck, seed, 0, 20, &manual
    )?);
    let r1 = LiveFollowActionEngine::new(deck.clone(), seed)?.simulate(0, 20, &manual)?;
    let r2 = LiveFollowActionEngine::new(deck, seed + 1)?.simulate(0, 20, &manual)?;
    assert_ne!(r1.steps, r2.steps);
    let text = r1.render_summary_zh();
    assert!(text.contains("演进轨迹重放报告"));
    assert!(text.contains("切入低音"));
    Ok(())
}

#[test]
fn detect_unreachable_and_dead_loop_sccs() -> Result<(), MarkovSpecError> {
    let cfg = MarkovEngineConfig::default_live();
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let (r, q, noop) = (ResetToStart, OneBar, NoAction);
    add(&mut d, 0, bar, q, r, fa(bar, JumpTo(1), 100, noop, 0))?;
    add(&mut d, 1, bar, q, r, fa(bar, JumpTo(2), 100, noop, 0))?;
    add(&mut d, 2, bar, q, r, fa(bar, JumpTo(1), 100, noop, 0))?;
    add(&mut d, 3, bar, q, r, fa(bar, Stop, 100, noop, 0))?;

    let rep = d.analyze_graph(&[0])?;
    assert_eq!(rep.reachable_slots, BTreeSet::from([0, 1, 2]));
    assert_eq!(rep.unreachable_slots, BTreeSet::from([3]));
    assert_eq!(rep.can_reach_stop, BTreeSet::from([3]));
    assert_eq!(rep.dead_loop_sccs, vec![BTreeSet::from([1, 2])]);
    assert!(!rep.has_blocking_issues());
    let text = rep.render_report_zh();
    assert!(text.contains("UNREACHABLE_CLIP_SLOT"));
    assert!(text.contains("DEAD_LOOP_CLOSED_SCC"));
    Ok(())
}

#[test]
fn detect_zero_tick_cycle_and_same_tick_guardrail() -> Result<(), MarkovSpecError> {
    let mut cfg = MarkovEngineConfig::default_live();
    cfg.max_same_tick_hops = 3;
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let (r, q) = (ResetToStart, Immediate);
    add(&mut d, 0, bar, q, r, fa(0, JumpTo(1), 100, Stop, 0))?;
    add(&mut d, 1, bar, q, r, fa(0, JumpTo(0), 100, Stop, 0))?;

    let g = d.analyze_graph(&[0])?;
    assert_eq!(g.zero_tick_cycle_slots, BTreeSet::from([0, 1]));
    assert!(g.has_blocking_issues());
    assert!(g.render_report_zh().contains("ZERO_TICK_IMMEDIATE_CYCLE"));

    let sim = LiveFollowActionEngine::new(d, 42)?.simulate(0, 20, &[])?;
    assert_eq!(sim.guardrail_triggers, 1);
    assert_eq!(sim.final_state, MarkovState::Stopped);
    assert_eq!(
        sim.steps.last().map(|s| s.trigger),
        Some(TransitionTrigger::SameTickHopGuardrail)
    );
    Ok(())
}

#[test]
fn max_chain_depth_guardrail_stop_and_hold() -> Result<(), MarkovSpecError> {
    let mut cfg = MarkovEngineConfig::default_live();
    cfg.max_chain_depth = 4;
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg.clone())?;
    let (r, q, noop) = (ResetToStart, OneBar, NoAction);
    add(&mut d, 0, bar, q, r, fa(bar, PlayNext, 100, noop, 0))?;
    add(&mut d, 1, bar, q, r, fa(bar, PlayPrev, 100, noop, 0))?;

    let rs = LiveFollowActionEngine::new(d.clone(), 7)?.simulate(0, 16, &[])?;
    assert_eq!(rs.max_observed_chain_depth, 4);
    assert_eq!(rs.guardrail_triggers, 1);
    assert_eq!(rs.final_state, MarkovState::Stopped);

    cfg.guardrail_action = GuardrailAction::HoldCurrentClip;
    d.config = cfg;
    let rh = LiveFollowActionEngine::new(d, 7)?.simulate(0, 16, &[])?;
    assert_eq!(rh.guardrail_triggers, 1);
    assert_eq!(rh.final_state, MarkovState::PlayingClip(0));
    Ok(())
}

#[test]
fn manual_preemption_cancels_follow_and_resets_depth() -> Result<(), MarkovSpecError> {
    let mut cfg = MarkovEngineConfig::default_live();
    cfg.max_chain_depth = 3;
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let r = ResetToStart;
    for id in 0..3 {
        let f = fa(bar, PlayNext, 100, Stop, 0);
        add(&mut d, id, bar * 2, OneBar, r, f)?;
    }
    let cmds = vec![cmd(
        bar * 2 + 480,
        MarkovState::PlayingClip(0),
        CancelPendingAndQuantize,
        Quarter,
        Legato,
        "切回主段",
    )];
    let rep = LiveFollowActionEngine::new(d, 99)?.simulate(0, 8, &cmds)?;
    assert_eq!(rep.manual_preemptions, 1);
    let found = rep
        .steps
        .iter()
        .find(|s| s.trigger == TransitionTrigger::ManualPreemption);
    assert!(found.is_some());
    if let Some(s) = found {
        assert_eq!(s.effective_tick, bar * 2 + 960);
        assert!(s.canceled_pending_follow);
        assert_eq!(s.chain_depth_after, 0);
        assert_eq!(s.start_phase_ticks, 960);
    }
    Ok(())
}

#[test]
fn manual_preemption_immediate_and_deferred_priority() -> Result<(), MarkovSpecError> {
    let cfg = MarkovEngineConfig::default_live();
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let (r, q) = (ResetToStart, OneBar);
    add(&mut d, 0, bar, q, r, fa(bar, PlayNext, 100, Stop, 0))?;
    add(&mut d, 1, bar, q, r, DualChannelFollowAction::disabled())?;
    add(&mut d, 2, bar, q, r, DualChannelFollowAction::disabled())?;

    let p_def = DeferUntilQuantizedBoundary;
    let defer = vec![cmd(
        bar - 240,
        MarkovState::PlayingClip(2),
        p_def,
        q,
        r,
        "边界覆盖",
    )];
    let rd = LiveFollowActionEngine::new(d.clone(), 123)?.simulate(0, 6, &defer)?;
    assert_eq!(rd.final_state, MarkovState::PlayingClip(2));
    assert_eq!(rd.final_tick, bar);
    assert_eq!(rd.follow_transitions, 0);

    let p_imm = ImmediateOverride;
    let imm = vec![cmd(500, MarkovState::Stopped, p_imm, FourBars, r, "急停")];
    let ri = LiveFollowActionEngine::new(d, 123)?.simulate(0, 6, &imm)?;
    assert_eq!(ri.final_state, MarkovState::Stopped);
    assert_eq!(ri.final_tick, 500);
    Ok(())
}

#[test]
fn play_last_non_wrapping_and_override_legato() -> Result<(), MarkovSpecError> {
    let mut cfg = MarkovEngineConfig::default_live();
    cfg.wrap_around_edges = false;
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let r = ResetToStart;
    let mut f0 = fa(1200, PlayLast, 100, Stop, 0);
    f0.quantization_override = Some(Sixteenth);
    f0.phase_mode_override = Some(Legato);
    add(&mut d, 10, bar * 2, OneBar, r, f0)?;
    add(&mut d, 20, 960, OneBar, r, fa(bar, PlayNext, 100, Stop, 0))?;

    let rep = LiveFollowActionEngine::new(d, 55)?.simulate(10, 10, &[])?;
    assert_eq!(rep.total_steps, 3);
    assert_eq!(rep.steps[1].to_state, MarkovState::PlayingClip(20));
    assert_eq!(rep.steps[1].effective_tick, 1200);
    assert_eq!(rep.steps[1].start_phase_ticks, 240);
    assert_eq!(rep.final_state, MarkovState::Stopped);
    Ok(())
}

#[test]
fn no_action_pauses_until_manual_resumes() -> Result<(), MarkovSpecError> {
    let cfg = MarkovEngineConfig::default_live();
    let bar = cfg.time_signature.bar_ticks(cfg.ppqn)?;
    let mut d = ClipDeckSpec::new(cfg)?;
    let (r, q) = (ResetToStart, OneBar);
    add(&mut d, 0, bar, q, r, fa(bar, NoAction, 100, Stop, 0))?;
    add(&mut d, 1, bar, q, r, fa(bar, Stop, 100, NoAction, 0))?;
    let p_can = CancelPendingAndQuantize;
    let manual = vec![cmd(
        bar * 3,
        MarkovState::PlayingClip(1),
        p_can,
        q,
        r,
        "切入尾声",
    )];
    let rep = LiveFollowActionEngine::new(d, 88)?.simulate(0, 10, &manual)?;
    assert_eq!(rep.total_steps, 4);
    assert_eq!(rep.steps[1].chosen_action, Some(NoAction));
    assert_eq!(rep.steps[2].trigger, TransitionTrigger::ManualPreemption);
    assert_eq!(rep.final_state, MarkovState::Stopped);
    Ok(())
}

#[test]
fn validation_errors_and_healthy_graph_zh() -> Result<(), MarkovSpecError> {
    assert_eq!(default_ppqn(), 960);
    assert_eq!(default_max_chain_depth(), 32);
    assert!(matches!(
        TimeSignature::common_four_four().bar_ticks(10),
        Err(MarkovSpecError::InvalidPpqn(10))
    ));
    assert!(matches!(
        TimeSignature::new(0, 3),
        Err(MarkovSpecError::InvalidTimeSignature(0, 3))
    ));

    let mut bad = MarkovEngineConfig::default_live();
    bad.max_chain_depth = 0;
    assert!(matches!(
        ClipDeckSpec::new(bad),
        Err(MarkovSpecError::InvalidGuardrailLimit(_))
    ));

    let mut d = ClipDeckSpec::new(MarkovEngineConfig::default_live())?;
    let empty_err = d.validate();
    assert!(matches!(empty_err, Err(MarkovSpecError::EmptyTrackDeck)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("片段槽位列表为空"));
    }
    let (r, q) = (ResetToStart, OneBar);
    assert!(matches!(
        add(&mut d, 0, 0, q, r, DualChannelFollowAction::disabled()),
        Err(MarkovSpecError::ZeroClipLength(0))
    ));
    let zw = fa(3840, PlayNext, 0, Stop, 0);
    assert!(matches!(
        add(&mut d, 0, 3840, q, r, zw),
        Err(MarkovSpecError::InvalidFollowWeightSum(0))
    ));
    add(&mut d, 0, 3840, q, r, fa(3840, JumpTo(99), 100, Stop, 0))?;
    assert!(matches!(
        d.validate(),
        Err(MarkovSpecError::InvalidJumpTarget(0, 99))
    ));

    let live = build_live_deck()?;
    let g = live.analyze_graph(&[0])?;
    assert!(g.unreachable_slots.is_empty());
    assert!(g.render_report_zh().contains("MARKOV_GRAPH_HEALTHY"));
    let mut eng = LiveFollowActionEngine::new(live, 1001)?;
    assert!(matches!(
        eng.simulate(0, 0, &[]),
        Err(MarkovSpecError::SimulationStepLimitZero)
    ));
    let p_imm = ImmediateOverride;
    let bad_cmds = vec![
        cmd(4000, MarkovState::PlayingClip(1), p_imm, q, r, "甲"),
        cmd(2000, MarkovState::PlayingClip(2), p_imm, q, r, "乙"),
    ];
    assert!(matches!(
        eng.simulate(0, 10, &bad_cmds),
        Err(MarkovSpecError::UnsortedManualPreemption(4000, 2000))
    ));
    assert!(matches!(
        eng.simulate(999, 10, &[]),
        Err(MarkovSpecError::UnknownSlot(999))
    ));
    Ok(())
}
