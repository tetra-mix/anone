use super::*;

const fn at(seconds: u64) -> Duration {
    Duration::from_secs(1000 + seconds)
}

/// Ren's PC. Aki's Mimo is the guest in the first visit.
fn state() -> State {
    serde_json::from_str(include_str!("../../../../packages/contracts/fixtures/state.json")).unwrap()
}

fn lease(epoch: u64) -> Lease {
    Lease { epoch, valid_for_ms: 60_000, renew_after_ms: 20_000, mood: None, errand: None }
}

/// Answers everything the core asks for, until it is quiet.
fn run(core: &mut Core, state: &State, now: Duration) -> Vec<Job> {
    let mut asked = Vec::new();
    for _ in 0..10 {
        let jobs = core.poll(now);
        if jobs.is_empty() {
            return asked;
        }
        for job in jobs {
            asked.push(job);
            let answer = match job {
                Job::State => Answer::State(Box::new(state.clone())),
                Job::Claim { .. } | Job::Renew { .. } => Answer::Lease(lease(1)),
                Job::Report { .. } | Job::Link { .. } => Answer::Visit,
                Job::Turns { .. } => Answer::Turns(Vec::new()),
                Job::Lived { .. } => Answer::Lived,
                Job::Told { .. } => Answer::Told,
            };
            core.finished(job, Ok(answer), now, now);
        }
    }
    panic!("the core never stops asking: {asked:?}");
}

fn with(state: &State, change: impl FnOnce(&mut Visit)) -> State {
    let mut next = state.clone();
    next.revision += 1;
    change(&mut next.visits[0]);
    next
}

fn places(core: &Core) -> Vec<Place> {
    core.scene().actors.iter().map(|a| a.place).collect()
}

#[test]
fn shows_both_mascots_with_leases() {
    let mut core = Core::default();
    assert_eq!(core.scene(), Scene::default());
    run(&mut core, &state(), at(0));
    assert_eq!(places(&core), [Place::Own, Place::Guest]);
    let guest = &core.scene().actors[1];
    assert_eq!(guest.cue.map(|c| c.entrance), Some(Entrance::VisitAgain));
}

#[test]
fn what_it_has_told_is_not_told_again() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let own = state().me.mascot_id;
    let kinds = |core: &Core| core.scene().tales.iter().map(|tale| tale.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&core), [TaleKind::Played, TaleKind::Message]);
    let visit = state().tales[0].visit_id;
    core.told(visit, TaleKind::Played);
    assert_eq!(kinds(&core), [TaleKind::Message], "at once, whatever the server knows");
    core.attend(own, 5);
    let says = core.scene().actors[0].says.clone().unwrap();
    assert_eq!((says.text.as_str(), says.done), ("アキから「また来てね」", true));
    assert_eq!(kinds(&core), []);

    // The state still has them for a while. The server hears it once.
    let told = |asked: &[Job]| asked.iter().filter(|job| matches!(job, Job::Told { .. })).count();
    assert_eq!(told(&run(&mut core, &state(), at(1))), 2);
    assert_eq!((told(&run(&mut core, &state(), at(2))), kinds(&core).len()), (0, 0));
    let mut next = state();
    next.revision += 1;
    next.tales.clear();
    core.refresh();
    run(&mut core, &next, at(3));
    assert!(core.tales_told.is_empty());
}

#[test]
fn a_guest_arrives_once() {
    let mut new = state();
    new.visits.truncate(1);
    let mut core = Core::default();
    run(&mut core, &new, at(0));
    assert_eq!(core.scene().actors[1].cue.map(|c| c.entrance), Some(Entrance::FirstVisit));
    run(&mut core, &new, at(70));
    assert_eq!(places(&core), [Place::Own, Place::Guest]);
    assert_eq!(core.scene().actors[1].cue, None, "the lease was gone for a while, the guest was not");
}

#[test]
fn hides_before_the_lease_ends_even_when_no_answer_comes() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    assert_eq!(core.poll(at(20)).len(), 2, "both leases are renewed");
    core.poll(at(59));
    assert_eq!(places(&core).len(), 2);
    core.poll(at(59) + Duration::from_millis(500));
    assert_eq!(places(&core), []);
}

#[test]
fn a_lease_counts_from_when_it_was_asked_for() {
    let mut core = Core::default();
    core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
    let mascot = state().me.mascot_id;
    core.finished(Job::Claim { mascot }, Ok(Answer::Lease(lease(1))), at(0), at(50));
    assert_eq!(places(&core), [Place::Own]);
    core.poll(at(60));
    assert_eq!(places(&core), []);
    core.finished(Job::Claim { mascot }, Ok(Answer::Lease(lease(2))), at(0), at(70));
    assert_eq!(places(&core), [], "an answer that slept with the PC is worth nothing");
}

#[test]
fn takes_the_guest_off_the_screen_before_it_says_so() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let next = with(&state(), |v| v.state = VisitState::Returning);
    core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(1), at(1));
    let jobs = core.poll(at(1));
    let Visit { id: visit, mascot_id: mascot, .. } = next.visits[0];
    assert_eq!(jobs, [Job::Report { mascot, visit, action: VisitAction::Hidden }]);
    assert_eq!(places(&core), [Place::Own]);
    assert!(!core.view().turns.contains_key(&mascot), "the conversation leaves with the guest");
}

#[test]
fn a_guest_takes_its_mood_along() {
    for answer in [Ok(Answer::Lived), Err(Error::Offline)] {
        let mut core = Core::default();
        run(&mut core, &state(), at(0));
        let next = with(&state(), |v| v.state = VisitState::Returning);
        let Visit { id: visit, mascot_id: mascot, .. } = next.visits[0];
        core.feels(mascot, Mood { energy: 9, curiosity: 0, company: 0, space: 0 }, at(1));
        core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(1), at(1));
        let jobs = core.poll(at(1));
        assert!(matches!(jobs[..], [Job::Lived { .. }]), "{jobs:?}");
        assert_eq!(places(&core), [Place::Own], "it is off the screen already");
        core.finished(jobs[0], answer, at(1), at(2));
        assert_eq!(core.poll(at(2)), [Job::Report { mascot, visit, action: VisitAction::Hidden }]);
    }
}

#[test]
fn a_report_that_got_lost_is_made_again() {
    let mut core = Core::default();
    let next = with(&state(), |v| v.state = VisitState::Preparing);
    core.finished(Job::State, Ok(Answer::State(Box::new(next.clone()))), at(0), at(0));
    let ready = |jobs: &[Job]| jobs.iter().copied().find(|j| matches!(j, Job::Report { .. }));
    let job = ready(&core.poll(at(0))).unwrap();
    assert_eq!(ready(&core.poll(at(0))), None, "one at a time");
    core.finished(job, Err(Error::Offline), at(0), at(1));
    assert_eq!(ready(&core.poll(at(2))), None);
    assert_eq!(ready(&core.poll(at(4))), Some(job));
    core.finished(job, Ok(Answer::Visit), at(4), at(4));
    assert_eq!(ready(&core.poll(at(60))), None);
}

#[test]
fn the_owner_sees_a_cushion_and_then_a_greeting() {
    // The same visit from Aki's PC.
    let mut away = state();
    away.me = Me {
        user_id: away.visits[0].owner_id,
        name: "アキ".into(),
        mascot_id: away.visits[0].mascot_id,
        mascot_name: "ミモ".into(),
        look: away.visits[0].look.clone(),
        nature: away.visits[0].nature.clone(),
        fondness: Fondness::Plain,
        loose: false,
        rest_until: None,
        remembers: None,
        answers_by: None,
    };
    let mut core = Core::default();
    run(&mut core, &away, at(0));
    assert_eq!(places(&core), []);
    assert_eq!(core.scene().cushion.unwrap().host_name, "レン");

    let home = with(&away, |v| v.state = VisitState::Closed);
    core.saw_revision(home.revision);
    run(&mut core, &home, at(1));
    let scene = core.scene();
    assert_eq!(scene.cushion, None);
    assert_eq!(scene.actors[0].cue.map(|c| c.entrance), Some(Entrance::CameHome));
}

#[test]
fn it_says_goodbye_before_it_goes() {
    let mut home = state();
    home.visits.clear();
    let mut core = Core::default();
    run(&mut core, &home, at(0));
    let mut leaves = state();
    leaves.revision += 1;
    leaves.visits.truncate(1);
    let visit = &mut leaves.visits[0];
    std::mem::swap(&mut visit.owner_id, &mut visit.host_id);
    (visit.mascot_id, visit.state) = (home.me.mascot_id, VisitState::Preparing);
    core.saw_revision(leaves.revision);
    assert_eq!(run(&mut core, &leaves, at(18)), [Job::State]);
    assert_eq!(core.scene().actors[0].cue.map(|c| c.entrance), Some(Entrance::SetsOut));
    // Its lease would have to be renewed now, but it is as good as gone.
    assert_eq!((run(&mut core, &leaves, at(22)), core.scene().cushion), (Vec::new(), None));
    let jobs = core.poll(at(23));
    assert!(matches!(jobs[..], [Job::Report { action: VisitAction::Hidden, .. }]), "{jobs:?}");
    assert_eq!(places(&core), []);
    assert!(core.scene().cushion.is_some());
}

/// Aki's PC, whose mascot would like to see Ren. Both have brains of their own.
fn sets_out(up: bool) -> State {
    let mut state = state();
    let visit = &mut state.visits[0];
    let nonce = Uuid::from_u128(70);
    (visit.state, visit.deadline) = (VisitState::Connecting, None);
    visit.link = Some(LinkTo { epoch: 4, nonce, up });
    state.me.user_id = visit.owner_id;
    state.me.mascot_id = visit.mascot_id;
    state.friends[0].user_id = visit.host_id;
    state.friends[0].mascot_id = Uuid::from_u128(4);
    state.visits.truncate(1);
    state
}

fn link_jobs(jobs: &[Job]) -> Vec<LinkAction> {
    jobs.iter().filter_map(|job| if let Job::Link { action, .. } = job { Some(*action) } else { None }).collect()
}

#[test]
fn it_stays_until_both_pcs_have_found_each_other() {
    let mut core = Core::default();
    let asked = run(&mut core, &sets_out(false), at(0));
    assert!(!asked.iter().any(|job| matches!(job, Job::Report { .. })), "{asked:?}");
    assert_eq!((places(&core), core.scene().cushion, core.lines().len()), (vec![Place::Own], None, 1));
    let nonce = Uuid::from_u128(70);
    core.link_changed(nonce, true);
    assert_eq!(link_jobs(&run(&mut core, &sets_out(false), at(1))), [LinkAction::Connected]);
    assert_eq!(core.meetings(), [], "it is not there yet");

    let mut next = sets_out(true);
    next.revision += 1;
    core.saw_revision(next.revision);
    run(&mut core, &next, at(2));
    assert_eq!(core.scene().actors[0].cue.map(|cue| cue.entrance), Some(Entrance::SetsOut));
    let asked = run(&mut core, &next, at(7));
    assert!(asked.iter().any(|job| matches!(job, Job::Report { action: VisitAction::Hidden, .. })), "{asked:?}");
    assert!(core.scene().cushion.is_some());
    next.visits[0].state = VisitState::Active;
    next.revision += 1;
    core.saw_revision(next.revision);
    run(&mut core, &next, at(8));
    let visit = &next.visits[0];
    let together = Together { visit: visit.id, friend: visit.host_id };
    assert_eq!(core.meetings(), [Meeting { side: Side::Head, together, mascot: Uuid::from_u128(4) }]);

    // They part, and that counts at once, whatever the server knows.
    core.part(visit.host_id, true);
    assert_eq!((core.meetings(), core.lines()), (vec![], vec![]));
    core.part(visit.host_id, false);
    assert_eq!(core.meetings().len(), 1);
    core.link_changed(nonce, false);
    core.link_changed(nonce, true);
    assert_eq!((core.meetings(), core.lines()), (vec![], vec![]), "what is over is over");
    assert_eq!(link_jobs(&core.poll(at(9))), [LinkAction::Lost]);
}

#[test]
fn a_connection_from_before_the_app_started_is_no_connection() {
    let mut core = Core::default();
    let mut there = sets_out(true);
    there.visits[0].state = VisitState::Active;
    assert_eq!(link_jobs(&run(&mut core, &there, at(0))), [LinkAction::Lost]);
    assert_eq!(core.lines(), []);
    // The server has made a new one of it.
    there.revision += 1;
    there.visits[0].link = Some(LinkTo { epoch: 4, nonce: Uuid::from_u128(71), up: false });
    core.saw_revision(there.revision);
    assert_eq!(link_jobs(&run(&mut core, &there, at(1))), []);
    assert_eq!(core.lines()[0].call.nonce, Uuid::from_u128(71));
}

#[test]
fn a_visit_that_is_to_end_is_asked_for_until_the_server_knows() {
    let mut core = Core::default();
    let mut there = sets_out(false);
    there.visits[0].state = VisitState::Active;
    run(&mut core, &there, at(0));
    core.end_visit(there.visits[0].id);
    assert_eq!(core.lines(), []);
    let leaves =
        |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Report { action: VisitAction::Leave, .. }));
    let job = leaves(core.poll(at(1))).unwrap();
    core.finished(job, Err(Error::Offline), at(1), at(1));
    assert_eq!(leaves(core.poll(at(5))), Some(job));
}

#[test]
fn a_lost_lease_hides_at_once_and_reads_the_state() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let mascot = state().me.mascot_id;
    core.finished(Job::Renew { mascot, epoch: 1 }, Err(Error::Refused(ErrorCode::LeaseLost)), at(20), at(20));
    assert_eq!(places(&core), [Place::Guest]);
    assert!(core.poll(at(20)).contains(&Job::State));
}

#[test]
fn a_change_during_a_read_is_read_again() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    core.refresh();
    assert_eq!(core.poll(at(1)), [Job::State]);
    core.saw_revision(state().revision + 1);
    core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(1), at(1));
    assert_eq!(core.poll(at(1)), [Job::State]);
    core.refresh();
    core.finished(Job::State, Ok(Answer::State(Box::new(with(&state(), |_| {})))), at(1), at(1));
    assert_eq!(core.poll(at(1)), [Job::State]);
    core.finished(Job::State, Err(Error::Offline), at(1), at(1));
    assert!(core.poll(at(LONGEST_RETRY.as_secs() + 1)).contains(&Job::State), "a read that failed is made up for");
}

#[test]
fn answers_only_grow() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let turn = |answer: &str, status| Turn {
        id: Uuid::nil(),
        mascot_id: state().me.mascot_id,
        prompt: "ねえ".into(),
        answer: answer.into(),
        status,
        secret: false,
        at: 0,
    };
    let shown = |core: &Core| core.view().turns[&state().me.mascot_id][0].clone();
    core.turn_changed(turn("うん、", TurnStatus::Pending));
    assert!(core.scene().actors[0].thinking);
    core.turn_changed(turn("う", TurnStatus::Pending));
    assert_eq!(shown(&core).answer, "うん、");
    core.turn_changed(turn("うん、聞いてるよ。", TurnStatus::Done));
    core.turn_changed(turn("うん、聞いて", TurnStatus::Pending));
    assert_eq!(shown(&core), turn("うん、聞いてるよ。", TurnStatus::Done));
    assert!(!core.scene().actors[0].thinking);
    let says = core.scene().actors[0].says.clone().unwrap();
    assert_eq!((says.text.as_str(), says.done), ("うん、聞いてるよ。", true));
    // It is marked as a secret afterwards, and an older event does not undo that.
    core.turn_changed(Turn { id: Uuid::from_u128(77), ..turn("それで？", TurnStatus::Done) });
    core.turn_changed(Turn { secret: true, ..turn("", TurnStatus::Done) });
    core.turn_changed(turn("", TurnStatus::Done));
    assert_eq!(shown(&core), Turn { secret: true, ..turn("うん、聞いてるよ。", TurnStatus::Done) });
    assert_eq!(core.scene().actors[0].says.clone().unwrap().text, "それで？", "nothing old is said again");
    core.forget_turns(state().me.mascot_id);
    assert_eq!(core.scene().actors[0].says, None);
}

#[test]
fn an_answer_that_was_lost_is_asked_for() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let mascot_id = state().me.mascot_id;
    let turn = |id, status, answer: &str| Turn {
        id: Uuid::from_u128(id),
        mascot_id,
        prompt: "ねえ".into(),
        answer: answer.into(),
        status,
        secret: false,
        at: id as i64,
    };
    core.turn_changed(turn(1, TurnStatus::Done, "うん"));
    core.turn_changed(turn(2, TurnStatus::Pending, ""));
    let asks = |core: &mut Core, now| core.poll(now).contains(&Job::Turns { mascot: mascot_id });
    assert!(!asks(&mut core, at(1)));
    assert!(!asks(&mut core, at(15)));
    assert!(asks(&mut core, at(16)));
    // The first one was taken back meanwhile.
    let turns = vec![turn(2, TurnStatus::Done, "聞いてるよ")];
    core.finished(Job::Turns { mascot: mascot_id }, Ok(Answer::Turns(turns)), at(16), at(16));
    let own = &core.scene().actors[0];
    assert_eq!((own.thinking, own.says.as_ref().map(|says| says.text.as_str())), (false, Some("聞いてるよ")));
    assert_eq!(core.view().turns[&mascot_id].len(), 1);
    assert!(!asks(&mut core, at(40)));
}

#[test]
fn what_fails_is_tried_less_and_less_often() {
    let mut core = Core::default();
    let mut tries = Vec::new();
    for second in 0..200 {
        if core.poll(at(second)).contains(&Job::State) {
            tries.push(second);
            core.finished(Job::State, Err(Error::Offline), at(second), at(second));
        }
    }
    assert_eq!(tries, [0, 3, 9, 21, 45, 75, 105, 135, 165, 195]);
    core.set_online(true);
    assert_eq!(core.poll(at(200)), [Job::State]);
    core.finished(Job::State, Err(Error::Offline), at(200), at(200));
    assert_eq!(core.poll(at(203)), [Job::State]);
}

#[test]
fn a_note_goes_on_while_the_other_one_answers() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let (own, guest) = (state().me.mascot_id, state().visits[0].mascot_id);
    core.attend(guest, 1);
    core.forget_turns(own);
    assert!(core.scene().actors[1].says.is_some());
    core.forget_turns(guest);
    assert!(core.scene().actors[1].says.is_none());
}

#[test]
fn a_guest_says_its_note_once() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let says = |core: &Core| core.scene().actors[1].says.clone().map(|says| says.text);
    assert_eq!(says(&core), None, "nobody has asked yet");
    let guest = state().visits[0].mascot_id;
    core.attend(guest, 1);
    assert_eq!(says(&core).as_deref(), Some("アキから「紙飛行機の続き、気になってるんだって」"));
    core.forget_turns(guest);
    core.attend(guest, 2);
    assert_eq!(says(&core), None);
}

#[test]
fn tells_what_was_lived_every_hour_and_when_the_mascot_leaves() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    let mascot = state().me.mascot_id;
    let told = |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Lived { .. }));
    core.lived(mascot, Deed::Stroke, at(1));
    core.lived(Uuid::from_u128(9), Deed::Stroke, at(1));
    assert_eq!(core.untold().count(), 1, "nobody else is here");
    assert_eq!(told(core.poll(at(10))), None);
    // The lease goes on for an hour.
    for minute in 1..=60 {
        core.new_lease(mascot, lease(1), at(minute * 60 - 30), at(minute * 60 - 30));
    }
    let strokes = |strokes| {
        let news = News { deeds: Deeds { strokes, ..Deeds::default() }, ..News::default() };
        Job::Lived { mascot, epoch: 1, news }
    };
    assert_eq!(told(core.poll(at(3601))), Some(strokes(1)));
    core.lived(mascot, Deed::Stroke, at(3602));
    assert_eq!(told(core.poll(at(3602))), None, "one at a time");
    core.finished(strokes(1), Err(Error::Offline), at(3601), at(3603));
    assert_eq!(told(core.poll(at(3604))), None, "more to tell is no reason to try again sooner");
    assert_eq!(told(core.poll(at(3608))), Some(strokes(2)));
    core.finished(strokes(2), Ok(Answer::Lived), at(3608), at(3608));
    core.lived(mascot, Deed::Stroke, at(3609));
    assert_eq!(told(core.poll(at(3610))), None);
    // The lease ends, and with it the hour.
    assert_eq!(told(core.poll(at(3700))), Some(strokes(3)));
    core.finished(strokes(3), Err(Error::Refused(ErrorCode::NotFound)), at(3700), at(3700));
    assert_eq!(told(core.poll(at(3800))), None);
    assert_eq!(core.untold().count(), 0);
}

#[test]
fn it_feels_as_it_did_at_the_last_pc_and_takes_that_along() {
    let mut core = Core::default();
    let mascot = state().me.mascot_id;
    let mood = |energy| Mood { energy, curiosity: 50, company: 40, space: 0 };
    core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
    core.feels(mascot, mood(1), at(0));
    assert_eq!(core.untold().count(), 0, "it is not here yet");
    core.new_lease(mascot, Lease { mood: Some(mood(20)), ..lease(1) }, at(0), at(0));
    core.new_lease(mascot, lease(1), at(20), at(20));
    assert_eq!(core.scene().actors[0].mood, Some(mood(20)), "the lease only goes on");
    core.feels(mascot, mood(30), at(30));
    assert_eq!(core.scene().actors[0].mood, Some(mood(20)), "that is up to the stage from here on");
    let lived = |jobs: Vec<Job>| jobs.into_iter().find(|job| matches!(job, Job::Lived { .. }));
    assert_eq!(lived(core.poll(at(31))), None);
    let news = News { mood: Some(mood(30)), ..News::default() };
    assert_eq!(lived(core.poll(at(100))), Some(Job::Lived { mascot, epoch: 1, news }));
}

#[test]
fn an_errand_is_there_until_it_is_run_or_too_late() {
    let mut core = Core::default();
    let mascot = state().me.mascot_id;
    core.finished(Job::State, Ok(Answer::State(Box::new(state()))), at(0), at(0));
    let errand = |id, for_ms| Errand { id: Uuid::from_u128(id), kind: ErrandKind::Rest, with: None, for_ms };
    let renew = |core: &mut Core, id, for_ms, seconds| {
        let lease = Lease { errand: Some(errand(id, for_ms)), ..lease(1) };
        core.new_lease(mascot, lease, at(seconds), at(seconds));
    };
    renew(&mut core, 1, 30_000, 0);
    let scene = core.scene();
    assert_eq!(scene.actors[0].errand, Some(errand(1, 0)));
    renew(&mut core, 1, 10_000, 20);
    assert_eq!(core.scene(), scene, "that some time has passed is nothing to show");
    core.poll(at(30));
    assert_eq!(core.scene().actors[0].errand, None);

    renew(&mut core, 2, 60_000, 31);
    let done = ErrandDone { id: Uuid::from_u128(2), how: ErrandEnd::Done };
    core.ran_errand(mascot, done, at(32));
    assert_eq!(core.scene().actors[0].errand, None);
    let job = core.poll(at(32)).into_iter().find(|job| matches!(job, Job::Lived { .. }));
    let news = News { errand: Some(done), ..News::default() };
    assert_eq!(job, Some(Job::Lived { mascot, epoch: 1, news }), "the server hears it at once");
    core.finished(job.unwrap(), Ok(Answer::Lived), at(32), at(33));
    // This was on its way before the server knew.
    renew(&mut core, 2, 50_000, 34);
    assert_eq!(core.scene().actors[0].errand, None);
    renew(&mut core, 3, 50_000, 35);
    assert_eq!(core.scene().actors[0].errand, Some(errand(3, 0)));
    assert!(!core.poll(at(36)).iter().any(|job| matches!(job, Job::Lived { .. })));
}

#[test]
fn stops_when_the_account_is_gone() {
    let mut core = Core::default();
    run(&mut core, &state(), at(0));
    core.finished(Job::State, Err(Error::Refused(ErrorCode::Unauthorized)), at(1), at(1));
    assert_eq!(places(&core), []);
    assert!(core.poll(at(100)).is_empty());
    assert!(core.view().rejected);
}
