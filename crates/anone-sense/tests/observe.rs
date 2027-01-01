use anone_mind::{
    HOLD_MS, Share, Store,
    sight::{Motif, Topic},
};
use anone_sense::{
    About, App, Found, Judge, Observer, Permits, Refusal, Stage, Wits,
    fake::{Asked, FakeEyes, FakeJudge, FakeNode, FakeReader, Scene},
    tree::Role,
};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);

fn painting() -> Scene {
    Scene::new("org.kde.krita", "Krita", "青い海.kra - Krita")
}

/// Nothing in its title says what it is, and there is little to read, so a picture of it is looked at too.
fn page() -> Scene {
    Scene::new("com.google.Chrome", "Google Chrome", "どこかの頁 - Google Chrome")
}

fn allow(scene: &Scene) -> Permits {
    let permits = Permits::default();
    permits.allow(&scene.window().app).unwrap();
    permits.set_on(true);
    permits
}

/// At the window, with the sign shown for long enough.
fn ready(scene: &Scene, permits: &Permits) -> (Observer, Instant) {
    let (mut observer, now) = (Observer::new(permits.clone()), Instant::now());
    observer.begin(&scene.window(), now).unwrap();
    observer.arrived(now);
    (observer, now + 2 * SECOND)
}

fn wits<'a>(reader: &'a mut FakeReader, judge: &'a mut FakeJudge) -> Wits<'a> {
    Wits { reader: Some(reader), judge: Some(judge as &mut dyn Judge) }
}

type Outcome = Option<Result<Option<Found>, Refusal>>;

fn fact(outcome: Outcome) -> String {
    outcome.unwrap().unwrap().unwrap().event("レン", 0).unwrap().fact
}

fn has_found(outcome: &Outcome) -> bool {
    matches!(outcome, Some(Ok(Some(_))))
}

#[test]
fn sees_one_thing() {
    let scene = painting();
    let (mut observer, now) = ready(&scene, &allow(&scene));
    let mut eyes = FakeEyes::new(scene);
    let answer = observer.job(now).unwrap().run(&mut eyes, Wits::default());
    assert_eq!(fact(observer.take(answer)), "レンが「青い海」の絵を描いていた");
    assert_eq!(observer.stage(), Stage::Idle);
    // The title was enough.
    assert!(!eyes.asked.contains(&Asked::Content) && !eyes.asked.contains(&Asked::Picture));
}

#[test]
fn reads_nothing_before_the_sign_was_there_for_two_seconds() {
    let scene = painting();
    let now = Instant::now();
    let mut observer = Observer::new(allow(&scene));
    observer.begin(&scene.window(), now).unwrap();
    // However long it takes to get there.
    assert!(observer.job(now + MINUTE).is_none());
    observer.arrived(now + MINUTE);
    for ms in (0..2_000).step_by(50) {
        assert!(observer.job(now + MINUTE + Duration::from_millis(ms)).is_none());
        // To arrive again does not change when it began.
        observer.arrived(now + MINUTE + Duration::from_millis(ms));
    }
    assert!(observer.job(now + MINUTE + 2 * SECOND).is_some());
    assert!(observer.job(now + MINUTE + 3 * SECOND).is_none(), "one look only");
}

#[test]
fn stops_at_every_stage() {
    let scene = painting();
    let permits = allow(&scene);
    let now = Instant::now();
    for stage in [Stage::Approach, Stage::Cue, Stage::Look] {
        let mut observer = Observer::new(permits.clone());
        observer.begin(&scene.window(), now).unwrap();
        if stage != Stage::Approach {
            observer.arrived(now);
        }
        let job = (stage == Stage::Look).then(|| observer.job(now + 2 * SECOND).unwrap());
        assert_eq!(observer.stage(), stage);
        assert!(observer.stop());
        assert_eq!(observer.stage(), Stage::Idle);
        observer.arrived(now);
        assert!(observer.job(now + MINUTE).is_none());
        if let Some(job) = job {
            let mut eyes = FakeEyes::new(scene.clone());
            assert!(observer.take(job.run(&mut eyes, Wits::default())).is_none());
            assert_eq!(eyes.asked, [Asked::Now], "it reads nothing once it is stopped");
        }
    }
}

#[test]
fn an_answer_that_comes_after_a_stop_is_lost() {
    let scene = painting();
    let permits = allow(&scene);
    let (mut observer, now) = ready(&scene, &permits);
    let late = observer.job(now).unwrap().run(&mut FakeEyes::new(scene.clone()), Wits::default());
    observer.stop();
    // Even while it looks again.
    observer.begin(&scene.window(), now).unwrap();
    observer.arrived(now);
    let job = observer.job(now + 2 * SECOND).unwrap();
    assert!(observer.take(late).is_none());
    assert!(has_found(&observer.take(job.run(&mut FakeEyes::new(scene.clone()), Wits::default()))));

    let (mut observer, now) = ready(&scene, &permits);
    let answer = observer.job(now).unwrap().run(&mut FakeEyes::new(scene.clone()), Wits::default());
    permits.take_back(&scene.window().app.id);
    permits.allow(&scene.window().app).unwrap();
    assert!(matches!(observer.take(answer), Some(Err(Refusal::NotAllowed))));
}

/// Whatever changes at whatever moment, nothing is left of the look.
#[test]
fn nothing_is_left_when_something_changes_on_the_way() {
    type Change = fn(&mut Scene, &Permits, &Mutex<Observer>);
    let changes: [(&str, Change); 13] = [
        ("stop", |_, _, observer| {
            observer.lock().unwrap().stop();
        }),
        ("take back", |scene, permits, _| permits.take_back(&scene.window().app.id)),
        ("take back and allow", |scene, permits, _| {
            permits.take_back(&scene.window().app.id);
            permits.allow(&scene.window().app).unwrap();
        }),
        ("off", |_, permits, _| permits.set_on(false)),
        ("other window", |scene, _, _| scene.now.front.as_mut().unwrap().id += 1),
        ("other process", |scene, _, _| scene.now.front.as_mut().unwrap().process += 1),
        ("numbers used again", |scene, _, _| scene.now.front.as_mut().unwrap().started += 1),
        ("other app", |scene, _, _| {
            scene.now.front.as_mut().unwrap().app = App { id: "other".into(), name: "other".into() };
        }),
        ("no front", |scene, _, _| scene.now.front = None),
        ("locked", |scene, _, _| scene.now.is_locked = Some(true)),
        ("maybe locked", |scene, _, _| scene.now.is_locked = None),
        ("password", |scene, _, _| scene.now.types_secret = Some(true)),
        ("maybe password", |scene, _, _| scene.now.types_secret = None),
    ];
    for (scene, about) in
        [(painting(), About::Nothing), (page(), About::Nothing), (long_page(), About::Topic(Topic::Travel))]
    {
        let run = |change: Option<(usize, Change)>| {
            let permits = allow(&scene);
            let (observer, now) = ready(&scene, &permits);
            let observer = Arc::new(Mutex::new(observer));
            let job = observer.lock().unwrap().job(now).unwrap();
            let held = observer.clone();
            let mut eyes = FakeEyes::changing(scene.clone(), move |asked, scene| {
                if let Some((at, change)) = change
                    && at == asked
                {
                    change(scene, &permits, &held);
                }
            });
            let answer = job.run(&mut eyes, wits(&mut FakeReader::new(about), &mut FakeJudge::new(Motif::Cat)));
            (observer.lock().unwrap().take(answer), eyes.asked)
        };
        let (outcome, asked) = run(None);
        assert!(has_found(&outcome));
        for (name, change) in changes {
            for at in 0..asked.len() {
                let (outcome, asked) = run(Some((at, change)));
                assert!(!has_found(&outcome), "{name} at {at}");
                // At most the one thing that it was at is still read.
                let reads = asked.iter().skip(at + 1).filter(|asked| **asked != Asked::Now).count();
                assert_eq!(reads, 0, "{name} at {at}: {asked:?}");
            }
        }
    }
}

#[test]
fn does_not_look_where_it_may_not() {
    let scene = painting();
    let now = Instant::now();
    let window = scene.window();
    let begin = |permits: &Permits, window| Observer::new(permits.clone()).begin(window, now);
    assert_eq!(begin(&Permits::default(), &window), Err(Refusal::NotAllowed));
    let permits = allow(&scene);
    permits.set_on(false);
    assert_eq!(begin(&permits, &window), Err(Refusal::NotAllowed));

    let keys = Scene::new("com.1password.1password", "1Password", "").window();
    assert_eq!(permits.allow(&keys.app), Err(Refusal::Never));
    // Not even if it is on the list from somewhere.
    assert_eq!(begin(&Permits::new(true, [keys.app.id.clone()]), &keys), Err(Refusal::Never));
}

#[test]
fn leaves_private_windows_alone() {
    for title in [Some("新しいタブ - Google Chrome (シークレット)"), Some("New Tab - Incognito"), None] {
        let scene = Scene { title: title.map(Into::into), ..page() };
        let (mut observer, now) = ready(&scene, &allow(&scene));
        let mut eyes = FakeEyes::new(scene);
        let (mut reader, mut judge) = (FakeReader::new(About::Nothing), FakeJudge::new(Motif::Cat));
        let answer = observer.job(now).unwrap().run(&mut eyes, wits(&mut reader, &mut judge));
        assert!(matches!(observer.take(answer), Some(Err(Refusal::PrivateWindow))));
        assert!(!eyes.asked.contains(&Asked::Content) && !eyes.asked.contains(&Asked::Picture));
        assert!(reader.read.is_empty() && judge.seen == 0);
    }
}

#[test]
fn does_not_see_the_same_twice() {
    let scene = painting();
    let (mut observer, mut now) = ready(&scene, &allow(&scene));
    let mut look = |title: &str| {
        let scene = Scene { title: Some(title.into()), ..scene.clone() };
        if observer.stage() == Stage::Idle {
            observer.begin(&scene.window(), now).unwrap();
            observer.arrived(now);
            now += 2 * SECOND;
        }
        let answer = observer.job(now).unwrap().run(&mut FakeEyes::new(scene), Wits::default());
        has_found(&observer.take(answer))
    };
    assert!(look("青い海.kra - Krita"));
    assert!(!look("青い海.kra - Krita"));
    assert!(look("赤い山.kra - Krita"));
}

#[test]
fn gets_curious_now_and_then() {
    let scene = painting();
    let window = scene.window();
    let start = Instant::now();
    let mut observer = Observer::new(allow(&scene));
    observer.notice(Some(&window), false, start);
    assert!(observer.is_curious(start + 2 * MINUTE).is_none());
    assert!(observer.is_curious(start + 3 * MINUTE).is_some());
    let mut moved = window.clone();
    moved.frame.x += 50.0;
    observer.notice(Some(&moved), false, start + 3 * MINUTE);
    assert_eq!(observer.is_curious(start + 3 * MINUTE).unwrap().frame, moved.frame, "the sign goes where it is now");
    observer.notice(Some(&window), true, start + 3 * MINUTE);
    assert!(observer.is_curious(start + 3 * MINUTE).is_none(), "someone is there");
    assert_eq!(observer.begin(&window, start + 3 * MINUTE), Err(Refusal::Guest));
    observer.notice(Some(&window), false, start + 3 * MINUTE);

    // Every ten minutes, all day, and also after the person has stopped it.
    let mut looks = 0;
    for minute in 3..12 * 60 {
        let now = start + minute * MINUTE;
        if let Some(window) = observer.is_curious(now).cloned() {
            observer.begin(&window, now).unwrap();
            assert_eq!(minute, 3 + looks * 10);
            looks += 1;
            observer.stop();
        }
    }
    assert_eq!(looks, 72);
}

#[test]
fn turns_away_when_someone_comes_or_the_person_goes_elsewhere() {
    let scene = painting();
    let window = scene.window();
    let permits = allow(&scene);
    let mut other = window.clone();
    other.id += 1;

    let (mut observer, now) = ready(&scene, &permits);
    assert_eq!(observer.notice(Some(&window), false, now), None);
    assert_eq!(observer.notice(Some(&window), true, now), Some(Refusal::Guest));
    assert!(observer.job(now).is_none());
    observer.notice(Some(&window), false, now);
    assert!(observer.is_curious(now + 3 * MINUTE).is_some(), "it has not had its look yet");

    let (mut observer, now) = ready(&scene, &permits);
    assert_eq!(observer.notice(Some(&other), false, now), Some(Refusal::Changed));
    assert!(observer.job(now).is_none());

    let (mut observer, now) = ready(&scene, &permits);
    permits.set_on(false);
    assert_eq!(observer.notice(Some(&window), false, now), Some(Refusal::NotAllowed));
    permits.set_on(true);
    assert!(observer.is_curious(now + 3 * MINUTE).is_none(), "the person has stopped it");
}

/// What it says with a reader that always makes the same of a text, and a judge that always sees a cat. And what they got.
fn with_a_cat(scene: Scene, about: About) -> (Option<String>, Vec<String>, usize) {
    let (mut observer, now) = ready(&scene, &allow(&scene));
    let (mut reader, mut judge) = (FakeReader::new(about), FakeJudge::new(Motif::Cat));
    let answer = observer.job(now).unwrap().run(&mut FakeEyes::new(scene), wits(&mut reader, &mut judge));
    let found = observer.take(answer).unwrap().unwrap();
    (found.and_then(|found| found.event("レン", 0)).map(|event| event.fact), reader.read, judge.seen)
}

#[test]
fn takes_a_picture_only_if_the_rest_leaves_something_open() {
    let chrome = |title| Scene::new("com.google.Chrome", "Google Chrome", title);
    let krita = |title| Scene::new("org.kde.krita", "Krita", title);
    for (scene, fact, pictures) in [
        (painting(), Some("レンが「青い海」の絵を描いていた"), 0),
        (krita("無題 - Krita"), Some("レンが猫の絵を描いていたみたいだった"), 1),
        (page(), Some("レンの画面に猫が映っていたみたいだった"), 1),
        // What the title is about is nobody's business.
        (chrome("病院の選び方 - YouTube - Google Chrome"), Some("レンが動画を見ていた"), 0),
        (chrome("病院の選び方 - Google Chrome"), None, 0),
        (chrome("猫 - Google 検索 - Google Chrome"), Some("レンが調べものをしていた"), 0),
        // The system does not let it see anything.
        (Scene { can_be_seen: false, ..krita("無題 - Krita") }, Some("レンが絵を描いていた"), 0),
    ] {
        let title = scene.title.clone();
        let (said, _, seen) = with_a_cat(scene, About::Nothing);
        assert_eq!((said, seen), (fact.map(Into::into), pictures), "{title:?}");
    }
}

/// With a good deal to read on it.
fn long_page() -> Scene {
    let content = FakeNode::group(vec![FakeNode::new(Role::Text, &"温泉の宿。".repeat(40))]);
    Scene { content, ..page() }
}

#[test]
fn says_what_a_page_is_about() {
    let travel = About::Topic(Topic::Travel);
    let (said, read, pictures) = with_a_cat(long_page(), travel);
    assert_eq!(said.unwrap(), "レンが旅行のことを見ていたみたいだった");
    assert!(read.len() == 1 && read[0].contains("温泉の宿"));
    assert_eq!(pictures, 0);
    // Where there is a lot to read, a picture of it says nothing more. And what is nobody's business stays so.
    for about in [About::Nothing, About::Private] {
        assert_eq!(with_a_cat(long_page(), about).0, None);
        assert_eq!(with_a_cat(long_page(), about).2, 0);
    }
    assert_eq!(with_a_cat(page(), About::Private), (None, vec![String::new()], 0));
    // A name says more.
    let (said, read, _) = with_a_cat(Scene { title: painting().title, ..painting() }, travel);
    assert_eq!((said.unwrap().as_str(), read.len()), ("レンが「青い海」の絵を描いていた", 0));
}

#[test]
fn asks_again_if_the_app_was_not_ready_yet() {
    let scene = page();
    let (mut observer, now) = ready(&scene, &allow(&scene));
    let content = long_page().content;
    let mut eyes = FakeEyes::changing(scene, move |asked, scene| {
        // Two questions for each thing that is read: the title, the contents, and then these again.
        if asked == 5 {
            scene.content = content.clone();
        }
    });
    let (mut reader, mut judge) = (FakeReader::new(About::Topic(Topic::Travel)), FakeJudge::default());
    let answer = observer.job(now).unwrap().run(&mut eyes, wits(&mut reader, &mut judge));
    assert!(has_found(&observer.take(answer)));
    assert_eq!(eyes.asked.iter().filter(|asked| **asked == Asked::Content).count(), 2);
    assert!(reader.read.len() == 1 && !reader.read[0].is_empty());
}

#[test]
fn reads_what_is_typed_only_where_the_person_says_so() {
    let scene = Scene {
        content: FakeNode::group(vec![
            FakeNode::new(Role::Text, &"メニュー".repeat(30)),
            FakeNode::new(Role::Field, "書いた文"),
            FakeNode::new(Role::Secret, "合言葉"),
        ]),
        ..Scene::new("com.microsoft.Word", "Microsoft Word", "文書 1")
    };
    let app = scene.window().app.id;
    let permits = allow(&scene);
    let read = || {
        let (mut observer, now) = ready(&scene, &permits);
        let mut reader = FakeReader::new(About::Topic(Topic::Travel));
        let wits = Wits { reader: Some(&mut reader), judge: None };
        let answer = observer.job(now).unwrap().run(&mut FakeEyes::new(scene.clone()), wits);
        assert_eq!(fact(observer.take(answer)), "レンが旅行の文章を書いていたみたいだった");
        reader.read.remove(0)
    };
    assert!(!read().contains("書いた文"));
    permits.set_typed(&app, true);
    assert!(read().contains("書いた文") && !read().contains("合言葉"));

    // To take that back counts at once.
    let (mut observer, now) = ready(&scene, &permits);
    permits.set_typed(&app, false);
    assert_eq!(observer.notice(Some(&scene.window()), false, now), Some(Refusal::NotAllowed));
    assert!(!read().contains("書いた文"));
    // And so does an app that is taken back altogether: it does not come back with it.
    permits.set_typed(&app, true);
    permits.take_back(&app);
    permits.allow(&scene.window().app).unwrap();
    assert!(!permits.may_read_typed(&app));
}

#[test]
fn what_it_only_guessed_is_never_told() {
    let mut store = Store::in_memory().unwrap();
    let mut remember = |scene: Scene, about| {
        let (mut observer, now) = ready(&scene, &allow(&scene));
        let (mut reader, mut judge) = (FakeReader::new(about), FakeJudge::new(Motif::Cat));
        let answer = observer.job(now).unwrap().run(&mut FakeEyes::new(scene), wits(&mut reader, &mut judge));
        let found = observer.take(answer).unwrap().unwrap().unwrap();
        let id = found.remember(&mut store, "レン", 0).unwrap().unwrap();
        let entry = store.entry(id).unwrap().unwrap();
        (entry.event.fact, entry.share)
    };
    let held = Share::Held { left_ms: HOLD_MS };
    assert_eq!(remember(painting(), About::Nothing), ("レンが「青い海」の絵を描いていた".into(), held));
    let cat = "レンの画面に猫が映っていたみたいだった";
    assert_eq!(remember(page(), About::Nothing), (cat.into(), Share::Private));
    let travel = "レンが旅行のことを見ていたみたいだった";
    assert_eq!(remember(long_page(), About::Topic(Topic::Travel)), (travel.into(), Share::Private));
}
