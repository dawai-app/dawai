use super::*;
use crate::test_song::small;
use crate::{Dawai, Job, Playback, Seen, Someone};
use song::{By, Id, Kind, Nodes, Song, Step, Who};
use stage::{Act, Ask, Asked, Long, Refused, Stage, When};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;

mod again;
mod bars;
mod copies;
mod landings;
mod opening;
mod racks;
mod saving;
mod slices;
mod slow;

/// A program with an empty song.
struct Stand {
    stage: Stage,
    people: Vec<Someone>,
    seen: HashMap<Who, Seen>,
    tries: HashMap<Who, crate::Tries>,
    recordings: HashMap<&'static str, crate::Recording>,
    /// What's slow is only handed over here, so a test says when it's done.
    slow: Option<Sender<Slow>>,
    /// How many recordings that were made are still held.
    holds: Arc<AtomicUsize>,
    run: u64,
    other: Option<crate::OtherSong>,
    /// Hands out the songs there are, for tests that go to another.
    songs: Option<Box<dyn Fn() -> Box<dyn crate::Songs> + Send>>,
    /// What it says each time it's asked whether everything is saved. After the last of these, everything is.
    saves: VecDeque<crate::Saved>,
    /// Why the song can't be saved, while it can't.
    unsaved: Option<String>,
    /// Each call that began or ended, in order: `true` for one that began.
    calls: Vec<bool>,
    /// How saving a rack goes. Without it this dawai has none.
    saves_racks: Option<racks::Saves>,
    /// The racks that got a line in History.
    lines: Vec<String>,
    /// The sound device is still being opened until this says it isn't.
    opens: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
}

type Slow = Box<dyn FnOnce() + Send>;

impl Dawai for Stand {
    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: self.stage.is_playing(),
            at: self.stage.now().song,
        }
    }

    fn people(&self) -> Vec<Someone> {
        self.people.clone()
    }

    fn joins(&mut self, who: &Who, name: &str) {
        self.people.push(Someone {
            who: who.clone(),
            name: name.into(),
            before: vec![],
            is_person: false,
        });
    }

    fn called(&mut self, _: &Who, _: Instant) {
        self.calls.push(true);
    }

    fn call_ended(&mut self, _: &Who, _: Instant) {
        self.calls.push(false);
    }

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.stage.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.stage.edit(steps, ask)
    }

    fn undo(&mut self, number: u64, ask: Ask) -> Result<Asked, Refused> {
        self.stage.undo(number, ask)
    }

    fn cue(&mut self, title: &str, acts: Vec<Act>, ask: Ask) -> Result<Asked, Refused> {
        self.stage.cue(title, acts, ask)
    }

    fn still_opens(&self) -> Option<crate::StillOpens> {
        let opens = self.opens.clone()?;
        Some(Box::new(move || opens()))
    }

    fn cancel(&mut self, number: u64, by: By) -> Result<stage::Cancelled, Refused> {
        self.stage.cancel(number, by)
    }

    fn is_loaded(&self, _: song::Id) -> bool {
        true
    }

    fn told(&mut self, who: &Who) -> Vec<(u64, stage::Told)> {
        let news = self.stage.take_news().into_iter();
        let mine = news.filter(|news| news.to == *who);
        mine.map(|news| (news.number, news.what)).collect()
    }

    fn recording(&self, file: &str) -> Result<crate::Recording, crate::NotHere> {
        let found = self.recordings.get(file).cloned();
        found.ok_or(crate::NotHere::Missing)
    }

    fn works(&mut self, job: Slow) -> Result<(), String> {
        let slow = self.slow.as_ref().ok_or("nothing slow is done here")?;
        slow.send(job).map_err(|e| e.to_string())
    }

    /// Half a second of a steady sound in every place.
    fn render(
        &mut self,
        song: song::Records,
        _: crate::ToHear,
        listens: crate::Listens,
    ) -> Result<(), String> {
        let steady = move || listens(Ok(&mut slow::Steady::new(song)));
        self.works(Box::new(steady))
    }

    fn recorder(&mut self) -> Result<Box<dyn crate::Recorder>, String> {
        Ok(Box::new(slow::Counts(self.holds.clone())))
    }

    fn importer(&mut self) -> Option<Box<dyn crate::Importer>> {
        Some(Box::new(slow::Counts(self.holds.clone())))
    }

    fn take_seen(&mut self, who: &Who) -> Option<Seen> {
        self.seen.remove(who)
    }

    fn keep_seen(&mut self, who: &Who, seen: Seen) {
        self.seen.insert(who.clone(), seen);
    }

    fn take_tries(&mut self, who: &Who) -> crate::Tries {
        self.tries.remove(who).unwrap_or_default()
    }

    fn keep_tries(&mut self, who: &Who, tries: crate::Tries) {
        self.tries.insert(who.clone(), tries);
    }

    fn run(&self) -> u64 {
        self.run
    }

    fn other_song(&mut self, _: &Who) -> Option<crate::OtherSong> {
        self.other.take()
    }

    fn songs(&self) -> Result<Box<dyn crate::Songs>, String> {
        let songs = self.songs.as_ref().ok_or("there's only this song")?;
        Ok(songs())
    }

    fn saves_rack(&self, _: Id, name: &str) -> Result<crate::SavesRack, Refusal> {
        let no = || Refusal::new("This dawai has no saved racks", "Do without");
        let (saves, name) = (self.saves_racks.clone().ok_or_else(no)?, name.to_string());
        Ok(Box::new(move || saves(&name)))
    }

    fn a_rack_was_saved(&mut self, _: &Who, rack: &str) {
        self.lines.push(rack.into());
    }

    fn cant_save(&self) -> Option<String> {
        self.unsaved.clone()
    }

    fn saved(&mut self) -> crate::Saved {
        self.saves.pop_front().unwrap_or(crate::Saved::All)
    }

    fn opens(&mut self, _: crate::Other, _: &Who, _: &str) -> crate::Closing {
        self.run += 1;
        Box::new(Vec::new)
    }
}

fn desk() -> (Desk, Arc<Mutex<Stand>>) {
    let stand = Arc::new(Mutex::new(Stand {
        stage: Stage::new(Song::new(Arc::new(Nodes::default())), 48_000.0),
        people: vec![],
        seen: HashMap::new(),
        tries: HashMap::new(),
        recordings: HashMap::new(),
        slow: None,
        holds: Arc::default(),
        run: 0,
        other: None,
        songs: None,
        saves: VecDeque::new(),
        unsaved: None,
        calls: vec![],
        saves_racks: None,
        lines: vec![],
        opens: None,
    }));
    let song = stand.clone();
    let bell = Bell::default();
    let rings = bell.clone();
    let ask = move |job: Job| {
        let mut song = song.lock().unwrap();
        job(&mut *song);
        let newest = song.stage.song().since(0).next_back();
        rings.rings(song.run << 40 | newest.map_or(0, |change| change.number));
        Ok(())
    };
    let desk = Desk {
        agents: Agents::new(None, |_| Ok(())).unwrap(),
        ask: Box::new(ask),
        bell,
    };
    (desk, stand)
}

fn ask(desk: &Desk, head: &Head, method: &str, params: Value) -> (u16, Value) {
    let message = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
    let answer = desk.answer(head, message.to_string().as_bytes(), &|| true);
    let body = answer.body.expect("an answer");
    assert_eq!((&body["jsonrpc"], &body["id"]), (&json!("2.0"), &json!(7)));
    (answer.status, body)
}

fn new_head(method: &str, name: Option<&str>) -> Head {
    Head {
        version: Some(NEWEST.into()),
        method: Some(method.into()),
        name: name.map(String::from),
    }
}

fn new_params(mut params: Value) -> Value {
    params["_meta"] = json!({VERSION_KEY: NEWEST, ABILITIES_KEY: {}});
    params
}

/// What an agent reads, and whether it's a refusal.
fn look(desk: &Desk, fields: Value) -> (String, bool) {
    call(desk, "look", fields)
}

fn call(desk: &Desk, tool: &str, fields: Value) -> (String, bool) {
    let params = json!({"name": tool, "arguments": fields});
    let (status, body) = ask(desk, &Head::default(), "tools/call", params);
    let result = &body["result"];
    assert_eq!(
        (status, &result["content"][0]["type"]),
        (200, &json!("text"))
    );
    let text = result["content"][0]["text"].as_str().unwrap();
    (text.into(), result["isError"].as_bool().unwrap())
}

#[test]
fn an_app_with_the_newest_version_needs_no_hello() {
    let (desk, _) = desk();
    let (status, body) = ask(
        &desk,
        &new_head("server/discover", None),
        "server/discover",
        new_params(json!({})),
    );
    let result = &body["result"];
    assert_eq!((status, &result["resultType"]), (200, &json!("complete")));
    assert_eq!(result["supportedVersions"][0], NEWEST);
    assert_eq!(result["instructions"], words::introduction());
    assert!(result["ttlMs"].is_u64() && result["cacheScope"].is_string());

    let (_, body) = ask(
        &desk,
        &new_head("tools/list", None),
        "tools/list",
        new_params(json!({})),
    );
    assert_eq!(body["result"]["tools"][0]["name"], "look");
    assert_eq!(body["result"]["_meta"][SERVER_KEY]["name"], "dawai");
    let call = || new_params(json!({"name": "look", "arguments": {}}));
    // The name can also come in base64.
    for name in ["look", "=?base64?bG9vaw==?="] {
        let (status, body) = ask(
            &desk,
            &new_head("tools/call", Some(name)),
            "tools/call",
            call(),
        );
        let result = &body["result"];
        assert_eq!(
            (status, &result["resultType"], &result["isError"]),
            (200, &json!("complete"), &json!(false))
        );
    }
}

#[test]
fn an_older_app_says_hello_first() {
    let (desk, _) = desk();
    for (asked, given) in [
        ("2025-11-25", "2025-11-25"),
        ("2025-03-26", "2025-03-26"),
        ("1900-01-01", "2025-11-25"),
        // One this new has no hello.
        (NEWEST, "2025-11-25"),
    ] {
        let (status, body) = ask(
            &desk,
            &Head::default(),
            "initialize",
            json!({"protocolVersion": asked}),
        );
        assert_eq!(
            (status, &body["result"]["protocolVersion"]),
            (200, &json!(given))
        );
        assert_eq!(body["result"]["instructions"], words::introduction());
    }
    let head = Head {
        version: Some("2025-11-25".into()),
        ..Head::default()
    };
    let (_, body) = ask(&desk, &head, "tools/list", json!({}));
    assert_eq!(body["result"], json!({"tools": words::tools()}));
    assert_eq!(ask(&desk, &head, "ping", json!({})).1["result"], json!({}));
    assert_eq!(
        ask(&desk, &head, "server/discover", json!({})).1["error"]["code"],
        NO_METHOD
    );
    let told = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let answer = desk.answer(&head, told.to_string().as_bytes(), &|| true);
    assert_eq!((answer.status, answer.body), (202, None));
}

#[test]
fn a_message_that_isnt_right_is_refused_with_the_protocols_numbers() {
    let (desk, _) = desk();
    let call = || new_params(json!({"name": "look"}));
    let right = || new_head("tools/call", Some("look"));
    let with = |change: fn(&mut Head)| {
        let mut head = right();
        change(&mut head);
        head
    };
    let old = json!({"name": "look", "_meta": {VERSION_KEY: "1900-01-01"}});
    for (head, params, status, code) in [
        (
            with(|head| head.version = None),
            call(),
            400,
            HEADERS_DIFFER,
        ),
        (
            with(|head| head.version = Some("2025-11-25".into())),
            call(),
            400,
            HEADERS_DIFFER,
        ),
        (with(|head| head.method = None), call(), 400, HEADERS_DIFFER),
        (
            with(|head| head.method = Some("tools/list".into())),
            call(),
            400,
            HEADERS_DIFFER,
        ),
        (with(|head| head.name = None), call(), 400, HEADERS_DIFFER),
        (
            with(|head| head.name = Some("edit".into())),
            call(),
            400,
            HEADERS_DIFFER,
        ),
        (
            with(|head| head.name = Some("=?base64?!?=".into())),
            call(),
            400,
            HEADERS_DIFFER,
        ),
        // The head says the newest, and the message says nothing.
        (right(), json!({"name": "look"}), 400, HEADERS_DIFFER),
        (
            with(|head| head.version = Some("1900-01-01".into())),
            old,
            400,
            NOT_THIS_VERSION,
        ),
        (
            with(|head| head.version = Some("1900-01-01".into())),
            json!({}),
            400,
            NOT_THIS_VERSION,
        ),
        // It has to say what the app can do.
        (
            right(),
            json!({"name": "look", "_meta": {VERSION_KEY: NEWEST}}),
            400,
            WRONG_PARAMS,
        ),
        (right(), call(), 200, 0),
    ] {
        let (got, body) = ask(&desk, &head, "tools/call", params);
        assert_eq!(
            (got, body["error"]["code"].as_i64().unwrap_or(0)),
            (status, code),
            "{body}"
        );
        if code == NOT_THIS_VERSION {
            assert_eq!(
                body["error"]["data"],
                json!({"supported": versions(), "requested": "1900-01-01"})
            );
        }
    }
    let (status, body) = ask(
        &desk,
        &new_head("ping", None),
        "ping",
        new_params(json!({})),
    );
    assert_eq!((status, &body["error"]["code"]), (404, &json!(NO_METHOD)));
    let (_, body) = ask(
        &desk,
        &Head::default(),
        "tools/call",
        json!({"name": "sing"}),
    );
    assert_eq!(body["error"]["code"], WRONG_PARAMS);
    let (_, body) = ask(
        &desk,
        &Head::default(),
        "tools/call",
        json!({"name": "look", "arguments": [1]}),
    );
    assert_eq!(body["error"]["code"], WRONG_PARAMS);
    for (body, code) in [
        ("{", NOT_JSON),
        ("[]", NOT_A_REQUEST),
        ("1", NOT_A_REQUEST),
        ("{}", NOT_A_REQUEST),
        (
            r#"{"jsonrpc": "2.0", "id": null, "method": "ping"}"#,
            NOT_A_REQUEST,
        ),
        (r#"{"id": 1, "method": "ping"}"#, NOT_A_REQUEST),
    ] {
        let answer = desk.answer(&Head::default(), body.as_bytes(), &|| true);
        let answered = answer.body.unwrap();
        assert!(answered.get("id").is_none(), "{answered}");
        let error = &answered["error"];
        assert_eq!(
            (answer.status, error["code"].as_i64()),
            (400, Some(code)),
            "{body}"
        );
    }
}

#[test]
fn a_look_gives_a_name_and_the_song_hears_of_it_once() {
    let (desk, stand) = desk();
    let (text, is_error) = look(&desk, json!({}));
    let begins = "You are Juniper. Pass that as `me` in every call.\n\n";
    assert!(text.starts_with(begins) && !is_error, "{text}");
    assert!(text.contains("Its timeline is empty"), "{text}");
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    assert!(
        text.starts_with("You are Juniper, as before.\n\n"),
        "{text}"
    );
    let people = &stand.lock().unwrap().people;
    assert_eq!(people.len(), 1);
    assert!(people[0].who.id().starts_with('a') && people[0].name == "Juniper");
}

/// A person can give it another name while it's working, or it got one on another Mac.
#[test]
fn an_agent_has_the_name_the_song_has() {
    let (desk, stand) = desk();
    look(&desk, json!({}));
    {
        let juniper = &mut stand.lock().unwrap().people[0];
        juniper
            .before
            .push(std::mem::replace(&mut juniper.name, "Bassist".into()));
    }
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    assert!(text.starts_with("You are Bassist, as before."), "{text}");
    let people = &stand.lock().unwrap().people;
    assert_eq!((people.len(), people[0].name.as_str()), (1, "Bassist"));
}

#[test]
fn it_only_says_when_a_name_was_used_after_a_minute() {
    let asker = Asker {
        who: Who::new("a1"),
        name: "Moss".into(),
    };
    let begins = |seconds| begins(&asker, &Came::Back(Some(Duration::from_secs(seconds))));
    assert_eq!(begins(59), "You are Moss, as before.\n\n");
    assert!(
        begins(60)
            .starts_with("You are Moss, as before. You were last here 1 minute ago. Only if this")
    );
    assert!(begins(599).contains("last here 9 minutes ago"));
}

#[test]
fn a_wrong_field_is_refused_before_anyone_gets_a_name() {
    let (desk, _) = desk();
    let (text, is_error) = look(&desk, json!({"mee": "Juniper"}));
    assert_eq!(
        text,
        "`look` has no field \"mee\". `look` takes `at`, `bars`, `me`, `try`, `wait`."
    );
    assert!(is_error && !desk.agents.any());
}

#[test]
fn a_song_that_has_stopped_is_a_refusal_too() {
    let desk = Desk {
        ask: Box::new(|_| Err("the song has stopped".into())),
        ..desk().0
    };
    let (text, is_error) = look(&desk, json!({}));
    assert_eq!(
        text,
        "the song has stopped. Ask the person to quit dawai and open it again."
    );
    assert!(is_error);
    // Also from what doesn't ask who it is.
    let fields = json!({"for": ["saw"], "me": "Fern"});
    assert_eq!(call(&desk, "find", fields), (text, true));
}

/// All the way in, because what's checked first can keep a tool from ever saying its own words.
#[test]
fn find_answers_anyone_and_an_agent_reads_why_it_was_refused() {
    let (desk, _) = desk();
    for (fields, begins, refused) in [
        (json!({"for": []}), "Give a name to read it in full.", false),
        (
            json!({"for": ["zzz"]}),
            "Nothing found for \"zzz\". Try plainer words, or look through the list below. If you do without it, tell the person you didn't find it. Give a name to read it in full.",
            false,
        ),
        (
            json!({"for": [], "me": "Fern"}),
            "Give a name to read it in full.",
            false,
        ),
        (json!({}), "Give a name to read it in full.", false),
        (
            json!({"for": null, "kind": "sample"}),
            "The song has no samples.",
            false,
        ),
        (
            json!({"kind": "preset"}),
            "`kind` can't be \"preset\". Pass one of \"node\", \"note tool\", \"help\", \"sound\", \"sample\", \"folder\".",
            true,
        ),
        (
            json!({"for": "saw"}),
            "`for` isn't a list. Pass a list for `for`.",
            true,
        ),
        (
            json!({"for": [1]}),
            "`for[0]` isn't text. Pass text for `for[0]`.",
            true,
        ),
        (
            json!({"for": ["kick"], "kind": "folder"}),
            "The person hasn't added a folder of sounds. ",
            false,
        ),
    ] {
        let params = json!({"name": "find", "arguments": fields});
        let (_, body) = ask(&desk, &Head::default(), "tools/call", params);
        let result = &body["result"];
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with(begins), "{text}");
        assert_eq!(result["isError"], refused);
    }
    assert!(!desk.agents.any());
}

/// All the way in, because what's checked first can keep a tool from ever saying its own words.
#[test]
fn an_agent_reads_why_undo_was_refused() {
    let (desk, _) = desk();
    look(&desk, json!({"me": "Juniper"}));
    for (fields, says) in [
        (
            json!({"me": "Juniper"}),
            "You have no edits to undo in this song. `undo` only takes back your own.",
        ),
        (
            json!({"me": "Juniper", "change": 999}),
            "#999 isn't an edit in this song. Without `change`, `undo` takes back your last one.",
        ),
        (
            json!({"me": "Juniper", "change": "416"}),
            "`change` isn't a whole number. Pass a whole number for `change`.",
        ),
        (
            json!({"me": "Fern"}),
            "No agent has the name \"Fern\". Pass the name `look` gave you. To take this one, call `look` with it as `me`.",
        ),
        (
            json!({}),
            "`undo` needs `me`, your name. Pass the name `look` gave you. If you have none yet, call `look` first.",
        ),
    ] {
        assert_eq!(call(&desk, "undo", fields), (says.into(), true));
    }
    if !crate::heard::WHILE_PLAYING {
        let (text, _) = call(&desk, "undo", json!({"me": "Juniper", "when": "now"}));
        assert_eq!(
            text,
            "`undo` has no field \"when\". `undo` takes `change`, `me`."
        );
    }
}

/// Some words are checked before a tool sees them, so this goes the whole way in.
#[test]
fn an_agent_reads_what_an_edit_can_do_when_it_asks_for_more() {
    let (desk, _) = desk();
    look(&desk, json!({}));
    let edit = |fields: Value| {
        let params = json!({"name": "edit", "arguments": fields});
        let (_, body) = ask(&desk, &Head::default(), "tools/call", params);
        let result = &body["result"];
        let text = result["content"][0]["text"].as_str().unwrap().to_string();
        (text, result["isError"] == true)
    };
    let steps = json!([{"add": "cable"}]);
    let (text, is_error) = edit(json!({"me": "Juniper", "steps": steps}));
    let says = "dawai can't add a cable yet. An edit can set, write notes, use a note tool, draw a curve, connect, disconnect, swap, add or remove \
                a track, a node, a macro, a clip, a row, a section, a tempo, a signature, a sample or a player, add a saved rack, double a clip's loop, group or ungroup devices as a rack, copy a clip, bars, a track, a node or a rack, move a clip, a node or a rack, clear bars, add bars or take them out, and keep what was heard. Nothing was changed.";
    assert!(is_error && text.ends_with(says), "{text}");
    let steps = json!([{"set": {"song.tempo": 124}}]);
    let (text, is_error) = edit(json!({"me": "Juniper", "steps": steps}));
    assert!(!is_error, "{text}");
    assert!(
        text.ends_with("song.tempo is 124 bpm. It was 120 bpm"),
        "{text}"
    );
    // A moment is asked for beside the steps.
    let steps = json!([{"set": {"song.tempo": 125}}]);
    let (text, is_error) = edit(json!({"me": "Juniper", "steps": steps, "when": "bar"}));
    assert!(!is_error, "{text}");
    let steps = json!([{"set": {"song.tempo": 126}}]);
    let (text, is_error) = edit(json!({"me": "Juniper", "steps": steps, "when": "soon"}));
    assert!(
        is_error
            && text
                .starts_with("\"soon\" isn't a moment. Use now, beat, bar, 4 bars, loop or bar 33"),
        "{text}"
    );
}

#[test]
fn an_agent_looks_edits_and_takes_it_back() {
    let (desk, stand) = desk();
    look(&desk, json!({}));
    let was = stand.lock().unwrap().stage.song().records().clone();
    let steps = json!([{"set": {"song.tempo": 124}}]);
    let (text, is_error) = call(&desk, "edit", json!({"me": "Juniper", "steps": steps}));
    assert!(!is_error, "{text}");
    let (text, is_error) = call(&desk, "undo", json!({"me": "Juniper"}));
    assert!(
        !is_error && text.contains(" is in the song now. Nothing is playing.\nundid #"),
        "{text}"
    );
    assert!(text.ends_with("124 bpm → 120 bpm"), "{text}");
    let song = stand.lock().unwrap();
    assert!(song.stage.song().records().iter().eq(was.iter()));
}

/// The person gives the song another name.
fn renames(desk: &Desk, name: &'static str) {
    let edit = move |dawai: &mut dyn Dawai| {
        let ask = Ask::person(song::By::new(&Who::new("p1"), 0, 1));
        let step = Step::set(Id::SONG, "name", name);
        assert!(dawai.edit(vec![step], ask).unwrap().is_some());
    };
    (desk.ask)(Box::new(edit)).unwrap();
}

/// Long enough for whoever waits to be asleep, on a Mac that isn't very busy. If it is, the test still passes.
fn a_moment() {
    thread::sleep(Duration::from_millis(100));
}

const NEWS: &str = "Changed by others since you last looked:";

#[test]
fn a_look_waits_only_when_there_is_nothing_new() {
    let (desk, _) = desk();
    let began = Instant::now();
    // The whole song is new to it.
    let (text, _) = look(&desk, json!({"wait": 50}));
    assert!(
        text.starts_with("You are Juniper.")
            && !text.contains("Waited")
            && !text.contains("Didn't wait"),
        "{text}"
    );
    renames(&desk, "Rain");
    let (text, _) = look(&desk, json!({"me": "Juniper", "wait": 50}));
    let begins = "You are Juniper, as before.\n\nDidn't wait: something had changed already.\n\n";
    assert!(text.starts_with(begins), "{text}");
    assert!(text.contains(NEWS) && text.contains("Rain"), "{text}");
    assert!(began.elapsed() < Duration::from_secs(25));

    let began = Instant::now();
    let (text, is_error) = look(&desk, json!({"me": "Juniper", "wait": 0.2}));
    assert!(began.elapsed() >= Duration::from_millis(200));
    assert!(
        !is_error && text.contains(" s. Nobody else changed anything.\n\n"),
        "{text}"
    );
    assert!(!text.contains(NEWS), "{text}");
    let (text, _) = look(&desk, json!({"me": "Juniper", "wait": 0}));
    assert!(text.contains("Waited 0 s. Nobody else"), "{text}");
}

#[test]
fn a_wait_that_cant_work_is_refused_at_once() {
    let (desk, _) = desk();
    look(&desk, json!({}));
    let began = Instant::now();
    for (wait, says) in [(json!(51), "51"), (json!(-1), "-1"), (json!(50.5), "50.5")] {
        let (text, is_error) = look(&desk, json!({"me": "Juniper", "wait": wait}));
        let says = format!(
            "`wait` can't be {says} seconds. Use up to 50. To wait longer, call `look` again."
        );
        assert_eq!((text, is_error), (says, true));
    }
    let (text, is_error) = look(&desk, json!({"me": "Juniper", "wait": 50, "at": ["Bas"]}));
    assert!(is_error && text.contains("Bas"), "{text}");
    assert!(began.elapsed() < Duration::from_secs(25));
}

/// Its own edits don't count, whatever app makes them.
#[test]
fn a_wait_ends_with_what_someone_else_does() {
    let (desk, _) = desk();
    look(&desk, json!({}));
    let began = Instant::now();
    let (text, is_error) = thread::scope(|scope| {
        let waits = scope.spawn(|| {
            look(
                &desk,
                json!({"me": "Juniper", "wait": 50, "at": ["samples"]}),
            )
        });
        a_moment();
        let steps = json!([{"set": {"song.tempo": 124}}]);
        let (text, is_error) = call(&desk, "edit", json!({"me": "Juniper", "steps": steps}));
        assert!(!is_error, "{text}");
        a_moment();
        assert!(!waits.is_finished(), "its own edit ended it");
        renames(&desk, "Rain");
        waits.join().unwrap()
    });
    assert!(began.elapsed() < Duration::from_secs(25) && !is_error);
    assert!(
        text.contains(" s, until someone changed something.\n\nChanged by others"),
        "{text}"
    );
    assert!(text.contains("Rain") && !text.contains("124"), "{text}");
    assert!(text.ends_with("The song has no samples."), "{text}");
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    assert!(!text.contains(NEWS), "it was told twice: {text}");
}

/// Bars are two seconds here. Every ramp begins at bar 2, and what's done to them comes while Juniper waits.
#[test]
fn a_wait_ends_when_a_ramp_of_its_own_does() {
    const SECOND: i64 = 48_000;
    let waits = |ramps: &[(&str, &str, u32)], seconds: f64, does: fn(&mut Stage, [Id; 2])| {
        let (desk, stand) = desk();
        let song = small();
        let [filter, energy] = [song.filter, song.energy];
        stand.lock().unwrap().stage = song.made.stage;
        look(&desk, json!({}));
        {
            let mut stand = stand.lock().unwrap();
            let juniper = stand.people[0].who.clone();
            stand.stage.play();
            stand.stage.play_to(SECOND / 2);
            for (whose, what, bars) in ramps {
                let (node, setting, to) = match *what {
                    "cutoff" => (filter, "cutoff", 2_000.0),
                    _ => (energy, "value", 90.0),
                };
                let (who, when) = match *whose {
                    "Juniper" => (juniper.clone(), When::Bar),
                    "Juniper at bar 33" => (juniper.clone(), When::AtBar(33)),
                    other => (crate::test_song::who(other), When::Bar),
                };
                let ramp = Act::Ramp {
                    node,
                    setting: setting.into(),
                    to,
                    over: Long::Bars(*bars),
                };
                let ask = Ask::agent(By::new(&who, 0, 1)).at(when);
                stand.stage.cue("ramp", vec![ramp], ask).unwrap();
            }
        }
        let began = Instant::now();
        let (text, is_error) = thread::scope(|scope| {
            let waits = scope.spawn(|| look(&desk, json!({"me": "Juniper", "wait": seconds})));
            a_moment();
            does(&mut stand.lock().unwrap().stage, [filter, energy]);
            waits.join().unwrap()
        });
        assert!(
            !is_error && began.elapsed() < Duration::from_secs(25),
            "{text}"
        );
        text
    };

    // It's still waiting to begin when the look comes.
    let one = [("Juniper", "cutoff", 4)];
    let text = waits(&one, 50.0, |stage, _| drop(stage.play_to(11 * SECOND)));
    assert!(
        text.contains(" s, until your ramp on Bass/Filter.cutoff arrived.\n\n"),
        "{text}"
    );
    let two = [("Juniper", "cutoff", 4), ("Juniper", "value", 4)];
    let text = waits(&two, 50.0, |stage, _| drop(stage.play_to(11 * SECOND)));
    assert!(
        text.contains("until your ramps on Bass/Filter.cutoff and Energy arrived."),
        "{text}"
    );
    // The next one on the same setting is still waiting when the first arrives.
    let next = [("Juniper", "cutoff", 4), ("Juniper at bar 33", "cutoff", 4)];
    let text = waits(&next, 50.0, |stage, _| drop(stage.play_to(11 * SECOND)));
    assert!(
        text.contains("your ramp on Bass/Filter.cutoff arrived."),
        "{text}"
    );
    // A person takes the setting from both, and it's named once.
    let text = waits(&next, 50.0, |stage, [filter, _]| {
        stage.play_to(6 * SECOND);
        let robin = crate::test_song::who("Robin");
        stage.turns(filter, "cutoff", 700.0.into(), &robin);
    });
    assert!(
        text.contains("your ramp on Bass/Filter.cutoff ended on the way."),
        "{text}"
    );
    // A person takes one of them, and only that one is over.
    let text = waits(&two, 50.0, |stage, [filter, _]| {
        stage.play_to(6 * SECOND);
        stage.turns(
            filter,
            "cutoff",
            700.0.into(),
            &crate::test_song::who("Robin"),
        );
    });
    assert!(
        text.contains("until your ramp on Bass/Filter.cutoff ended on the way.")
            && text.contains("Your ramp on Bass/Filter.cutoff (#"),
        "{text}"
    );
    // One that never began.
    let text = waits(&one, 50.0, |stage, _| {
        let (number, who) = (stage.waiting()[0].number, crate::test_song::who("Robin"));
        stage.cancel(number, By::new(&who, 0, 1)).unwrap();
    });
    assert!(text.contains("cutoff ended on the way."), "{text}");
    // Someone else's is none of its business, and a longer one goes on.
    let others = [("Fern", "cutoff", 1), ("Juniper", "value", 16)];
    let text = waits(&others, 1.2, |stage, _| drop(stage.play_to(11 * SECOND)));
    assert!(text.contains(" s. Nobody else changed anything."), "{text}");
}

#[test]
fn a_wait_ends_when_a_player_of_its_own_is_stopped() {
    let (desk, stand) = desk();
    let mut song = small();
    let fields = [
        ("name", "gaps".into()),
        ("on", song.answer.into()),
        ("code", "function loop() { return [] }".into()),
        ("seed", 7i64.into()),
        ("by", "Juniper".into()),
    ];
    let player = song.made.make(Kind::Player, fields);
    stand.lock().unwrap().stage = song.made.stage;
    look(&desk, json!({}));
    let does = |act: Act, who: &Who| {
        let ask = Ask::agent(By::new(who, 0, 1)).at(When::Now);
        let mut stand = stand.lock().unwrap();
        stand.stage.cue("a player", vec![act], ask).unwrap();
    };
    let juniper = stand.lock().unwrap().people[0].who.clone();
    stand.lock().unwrap().stage.play();
    does(Act::StartPlayer { player }, &juniper);
    look(&desk, json!({"me": "Juniper"}));
    let (text, is_error) = thread::scope(|scope| {
        let waits = scope.spawn(|| look(&desk, json!({"me": "Juniper", "wait": 50})));
        a_moment();
        let goes = || crate::has_something_going(&stand.lock().unwrap().stage, &juniper);
        assert!(goes());
        does(Act::EndPlayer { player }, &crate::test_song::who("Robin"));
        assert!(!goes());
        waits.join().unwrap()
    });
    assert!(!is_error, "{text}");
    assert!(
        text.contains(" s, until your player gaps stopped.\n\n"),
        "{text}"
    );
    assert!(text.contains("Your player gaps was stopped by "), "{text}");
}

#[test]
fn many_agents_can_wait_and_the_song_goes_on() {
    let (desk, _) = desk();
    let names: Vec<String> = (0..10)
        .map(|_| {
            let (text, _) = look(&desk, json!({}));
            let name = text.strip_prefix("You are ").unwrap();
            name.split_once('.').unwrap().0.into()
        })
        .collect();
    let desk = &desk;
    let began = Instant::now();
    thread::scope(|scope| {
        let all: Vec<_> = names
            .iter()
            .map(|me| scope.spawn(move || look(desk, json!({"me": me, "wait": 50}))))
            .collect();
        a_moment();
        renames(desk, "Rain");
        for one in all {
            let (text, _) = one.join().unwrap();
            assert!(text.contains(NEWS) && text.contains("Rain"), "{text}");
        }
    });
    assert!(began.elapsed() < Duration::from_secs(25));
}

/// Its app can have given up on it. Then what changed is still news the next time.
#[test]
fn nothing_counts_as_told_to_an_agent_that_is_gone() {
    let (desk, _) = desk();
    look(&desk, json!({}));
    let call = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": "look", "arguments": {"me": "Juniper", "wait": 50}}})
    .to_string();
    thread::scope(|scope| {
        let waits = scope.spawn(|| desk.answer(&Head::default(), call.as_bytes(), &|| false));
        a_moment();
        renames(&desk, "Rain");
        waits.join().unwrap();
    });
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    assert!(text.contains(NEWS) && text.contains("Rain"), "{text}");
}

#[test]
fn every_call_that_begins_ends_once() {
    let (desk, stand) = desk();
    let calls = || std::mem::take(&mut stand.lock().unwrap().calls);
    look(&desk, json!({}));
    assert_eq!(calls(), [true, false]);
    let steps = json!([{"set": {"song.tempo": 124}}]);
    for (tool, fields, refused) in [
        ("edit", json!({"me": "Juniper", "steps": steps}), false),
        (
            "edit",
            json!({"me": "Juniper", "steps": [{"remove": "Nothing"}]}),
            true,
        ),
        ("undo", json!({"me": "Juniper", "change": 999}), true),
        ("find", json!({"me": "Juniper", "for": ["saw"]}), false),
    ] {
        let (text, is_error) = call(&desk, tool, fields);
        assert_eq!((is_error, calls()), (refused, vec![true, false]), "{text}");
    }
    // Nobody knows whose these are.
    call(&desk, "find", json!({"for": ["saw"]}));
    call(&desk, "undo", json!({"me": "Fern"}));
    assert_eq!(calls(), [] as [bool; 0]);
}

#[test]
fn a_look_that_waits_has_ended_by_then_also_when_its_agent_goes() {
    let (desk, stand) = desk();
    look(&desk, json!({}));
    stand.lock().unwrap().calls.clear();
    let message = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {"name": "look", "arguments": {"me": "Juniper", "wait": 50}}})
    .to_string();
    for is_there in [true, false] {
        thread::scope(|scope| {
            let waits =
                scope.spawn(|| desk.answer(&Head::default(), message.as_bytes(), &|| is_there));
            let since = Instant::now();
            while stand.lock().unwrap().calls != [true, false] {
                assert!(
                    since.elapsed() < Duration::from_secs(20),
                    "it's still working"
                );
                thread::sleep(Duration::from_millis(1));
            }
            renames(&desk, if is_there { "Rain" } else { "Snow" });
            waits.join().unwrap();
        });
        // Its reply doesn't end it again.
        assert_eq!(
            std::mem::take(&mut stand.lock().unwrap().calls),
            [true, false]
        );
    }
}

#[test]
fn closing_ends_a_wait_and_says_so() {
    let (desk, _) = desk();
    look(&desk, json!({}));
    let (text, is_error) = thread::scope(|scope| {
        let waits = scope.spawn(|| look(&desk, json!({"me": "Juniper", "wait": 50})));
        a_moment();
        desk.bell.closes();
        waits.join().unwrap()
    });
    let says =
        "dawai is closing. Ask the person to open it again, and then call `look` with your name.";
    assert_eq!((text.as_str(), is_error), (says, true));
}

/// As after dawai was started again: its list of agents is kept, and what they had seen isn't.
#[test]
fn an_agent_from_before_a_restart_has_to_look_before_it_edits() {
    let (desk, stand) = desk();
    // Someone new isn't told of any of this.
    let (text, _) = look(&desk, json!({}));
    let lost = "dawai doesn't know what you've seen";
    assert!(!text.contains("since you last looked"), "{text}");
    assert!(!text.contains(lost), "{text}");
    stand.lock().unwrap().seen.clear();
    let steps = json!([{"set": {"song.tempo": 124}}]);
    let edit = || call(&desk, "edit", json!({"me": "Juniper", "steps": steps}));
    let says = "dawai doesn't know what you've seen of this song. Look at what you want to change, then \
                 send this again. Nothing was changed.";
    // Trying again is no way round it.
    for _ in 0..2 {
        assert_eq!(edit(), (says.into(), true));
    }
    // Only looking is. What `find` shows isn't in the song.
    let (text, is_error) = call(&desk, "find", json!({"me": "Juniper", "for": ["saw"]}));
    assert!(!is_error, "{text}");
    assert_eq!(edit(), (says.into(), true));
    // It can't be told what others changed, and is told that once.
    let forgotten = "\n\ndawai doesn't know what you've seen of this song, so it can't say what others changed before now. \
                     Look at what you'll change in full before you change it.\n\n";
    // Also if it looks at one thing first, which says nothing of the rest.
    let (text, is_error) = look(&desk, json!({"me": "Juniper", "at": ["song"]}));
    assert!(!is_error && !text.contains(lost), "{text}");
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    assert!(
        text.contains(forgotten) && !text.contains("Nobody else"),
        "{text}"
    );
    let (text, _) = look(&desk, json!({"me": "Juniper"}));
    let nobody = "Nobody else has changed anything since you last looked.";
    assert!(text.contains(nobody) && !text.contains(lost), "{text}");
    let (text, is_error) = edit();
    assert!(!is_error, "{text}");
}

/// Nobody knows what it had seen, so there's nothing to wait for: it's told so at once.
/// With `at` that takes `is_first` being true only for a new agent.
#[test]
fn the_first_look_after_a_restart_never_waits() {
    let (desk, stand) = desk();
    look(&desk, json!({}));
    for fields in [
        json!({"me": "Juniper", "wait": 50}),
        json!({"me": "Juniper", "wait": 50, "at": ["song"]}),
    ] {
        stand.lock().unwrap().seen.clear();
        let began = Instant::now();
        let (text, is_error) = look(&desk, fields);
        assert!(began.elapsed() < Duration::from_secs(25));
        assert!(!is_error && !text.to_lowercase().contains("wait"), "{text}");
        assert!(
            text.contains("dawai doesn't know what you've seen"),
            "{text}"
        );
    }
    let (text, _) = look(&desk, json!({"me": "Juniper", "wait": 0}));
    assert!(text.contains("Waited 0 s. Nobody else"), "{text}");
}

/// Its next look is its first, and not one after a restart.
#[test]
fn a_new_agent_whose_wait_is_refused_is_still_new() {
    let (desk, _) = desk();
    let (text, is_error) = look(&desk, json!({"me": "Moss", "wait": 51}));
    assert!(is_error, "{text}");
    let (text, is_error) = look(&desk, json!({"me": "Moss", "wait": 50}));
    assert!(!is_error && text.starts_with("You are Moss. "), "{text}");
    assert!(
        !text.contains("dawai doesn't know what you've seen"),
        "{text}"
    );
}

impl Stand {
    /// Someone opens another song, which is empty.
    fn opens_another(&mut self) {
        self.stage = Stage::new(Song::new(Arc::new(Nodes::default())), 48_000.0);
        self.seen.clear();
        self.run += 1;
        self.other = Some(crate::OtherSong {
            by: "Fern".into(),
            before: "Rain".into(),
            now: "Snow".into(),
        });
    }
}

const OPENED: &str = "Fern has opened another song, \"Snow\", for everyone. Your edits are all in \"Rain\", your private tries wait there too, and nothing goes on by itself there: any cue you had waiting won't happen, and any ramp or player of yours has ended. ";

/// Once, and before it can change anything there.
#[test]
fn an_agent_is_told_that_another_song_is_open() {
    let (desk, stand) = desk();
    let me = |more: Value| {
        let mut fields = json!({"me": "Juniper"});
        fields
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        fields
    };
    look(&desk, me(json!({})));
    stand.lock().unwrap().opens_another();
    let steps = json!({"steps": [{"set": {"song.tempo": 124}}]});
    let (text, is_error) = call(&desk, "edit", me(steps));
    assert!(is_error && text.starts_with(OPENED), "{text}");
    assert_eq!(stand.lock().unwrap().stage.song().since(0).count(), 0);
    let (text, _) = look(&desk, me(json!({})));
    assert!(!text.contains("another song"), "{text}");

    stand.lock().unwrap().opens_another();
    let (text, is_error) = look(&desk, me(json!({})));
    assert!(!is_error && text.contains(OPENED), "{text}");
}

#[test]
fn a_look_that_waits_ends_when_another_song_is_opened() {
    let (desk, stand) = desk();
    look(&desk, json!({"me": "Juniper"}));
    let began = Instant::now();
    let (text, is_error) = thread::scope(|scope| {
        let waits = scope.spawn(|| look(&desk, json!({"me": "Juniper", "wait": 50})));
        thread::sleep(Duration::from_millis(200));
        stand.lock().unwrap().opens_another();
        (desk.ask)(Box::new(|_| {})).unwrap(); // which rings
        waits.join().unwrap()
    });
    assert!(began.elapsed() < Duration::from_secs(20));
    // It may only have begun to wait after that. Then it's told before what it looks at.
    assert!(text.contains(OPENED), "{is_error}: {text}");
}

#[test]
fn a_song_that_isnt_kept_can_have_no_versions() {
    let (desk, _stand) = desk();
    call(&desk, "look", json!({}));
    let fields = json!({"me": "Juniper", "do": "version"});
    let said = call(&desk, "project", fields);
    let says = "This song isn't kept in a folder, so it can't have versions. Tell the person.";
    assert_eq!(said, (says.to_string(), true));
}
