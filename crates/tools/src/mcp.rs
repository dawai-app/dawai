//! The messages of the Model Context Protocol, over HTTP. It has two ways of talking, and agents' apps use either:
//! - From 2026-07-28 on, every request says its version, and stands on its own.
//! - Before that, an app first says `initialize`.
//!
//! Neither needs a session here: who's asking is in each call. So nothing is kept for a connection.
use crate::again;
use crate::agents::{Asker, Came};
use crate::bell::Woken;
use crate::find::folders;
use crate::hear::Halfway;
use crate::look::{self, News};
use crate::project;
use crate::slow::{self, Turn};
use crate::{Agents, Ask, Bell, Call, GoesOn, Later, Refusal, TOOLS, Tool, words};
use serde_json::{Map, Value, json};
use song::Who;
use std::cell::Cell;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const NEWEST: &str = "2026-07-28";
/// Those with `initialize`, newest first.
const OLDER: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const ABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

// The protocol's numbers for what can be wrong.
const NOT_JSON: i64 = -32700;
const NOT_A_REQUEST: i64 = -32600;
const NO_METHOD: i64 = -32601;
const WRONG_PARAMS: i64 = -32602;
const HEADERS_DIFFER: i64 = -32020;
const NOT_THIS_VERSION: i64 = -32022;

/// How long an app may keep the list of tools, in milliseconds. A newer dawai can have more.
const KEEP_FOR: u64 = 60_000;

/// How long a `look` can wait for a change, in seconds.
const LONGEST_WAIT: f64 = 50.0;
/// How often one that waits looks whether its agent is still there.
const LOOKS: Duration = Duration::from_secs(5);
/// How often one that waits looks at the agent's own ramps and players, if it has any: the end of one is no change, so nothing
/// rings.
const LOOKS_AT_ITS_OWN: Duration = Duration::from_millis(500);

/// What the head of a request says about the message in it.
#[derive(Default)]
pub struct Head {
    pub version: Option<String>,
    pub method: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    /// Nothing for a message that isn't a question.
    pub body: Option<Value>,
}

/// What's needed to answer.
pub struct Desk {
    pub agents: Agents,
    pub ask: Ask,
    pub bell: Bell,
}

/// For a tool that goes to and fro between the song and something slow. All of it is about the song that was open when it was
/// called.
pub(crate) struct Turns<'a> {
    desk: &'a Desk,
    asker: &'a Asker,
    song: u64,
    pub fields: &'a Map<String, Value>,
    /// When its reply has to be there.
    pub until: Instant,
    is_there: IsThere<'a>,
}

impl Turns<'_> {
    /// Does something on the thread that has the song. Whatever is slow comes between two of these.
    pub fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        self.desk
            .calls(self.asker, self.song, false, self.fields, run)
    }

    /// Refuses once there's nobody to go on for.
    pub fn goes_on(&self) -> Result<(), Refusal> {
        self.desk.goes_on(self.is_there)
    }
}

/// Whether whoever asked is still there to read the reply.
type IsThere<'a> = &'a dyn Fn() -> bool;

/// Something wrong with the message itself, and not with what an agent asked for.
struct Wrong {
    status: u16,
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Wrong {
    fn new(status: u16, code: i64, message: impl Into<String>) -> Wrong {
        Wrong {
            status,
            code,
            message: message.into(),
            data: None,
        }
    }
}

impl Desk {
    pub fn answer(&self, head: &Head, body: &[u8], is_there: IsThere) -> Answer {
        let message: Value = match serde_json::from_slice(body) {
            Ok(message) => message,
            Err(_) => {
                return refuse(None, Wrong::new(400, NOT_JSON, "The message isn't JSON."));
            }
        };
        let id = message.get("id").cloned();
        let method = message["method"].as_str();
        let right = message["jsonrpc"] == "2.0"
            && id
                .as_ref()
                .is_none_or(|id| id.is_string() || id.is_number())
            && (method.is_some() || id.is_some());
        if !right {
            let wrong =
                "The message isn't one JSON-RPC 2.0 request. Send one at a time, not a list.";
            return refuse(None, Wrong::new(400, NOT_A_REQUEST, wrong));
        }
        // Something to know, or an answer to a question that was never asked.
        let (Some(id), Some(method)) = (id, method) else {
            return Answer {
                status: 202,
                body: None,
            };
        };
        let none = Map::new();
        let params = message["params"].as_object().unwrap_or(&none);
        match self.result(head, method, params, is_there) {
            Ok(result) => Answer {
                status: 200,
                body: Some(json!({"jsonrpc": "2.0", "id": id, "result": result})),
            },
            Err(wrong) => refuse(Some(id), wrong),
        }
    }

    fn result(
        &self,
        head: &Head,
        method: &str,
        params: &Map<String, Value>,
        is_there: IsThere,
    ) -> Result<Value, Wrong> {
        let is_new = is_new(head, method, params)?;
        let mut result = match method {
            "initialize" if !is_new => return Ok(initialize(params)),
            "ping" if !is_new => return Ok(json!({})),
            "server/discover" if is_new => json!({
                "supportedVersions": versions(),
                "capabilities": {"tools": {}},
                "instructions": words::introduction(),
            }),
            "tools/list" => json!({"tools": words::tools()}),
            "tools/call" => self.call(params, is_there)?,
            _ => {
                let status = if is_new { 404 } else { 200 };
                return Err(Wrong::new(
                    status,
                    NO_METHOD,
                    "dawai doesn't have this method.",
                ));
            }
        };
        if is_new {
            result["resultType"] = "complete".into();
            result["_meta"] = json!({SERVER_KEY: server()});
            if method != "tools/call" {
                result["ttlMs"] = KEEP_FOR.into();
                result["cacheScope"] = "private".into();
            }
        }
        Ok(result)
    }

    /// Whatever a tool refuses is a result too, because the agent has to read it.
    fn call(&self, params: &Map<String, Value>, is_there: IsThere) -> Result<Value, Wrong> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some((name, _)) = TOOLS.iter().find(|(tool, _)| *tool == name) else {
            let all = TOOLS.map(|(name, _)| name).join(", ");
            let wrong = format!("dawai has no tool with this name. It has: {all}.");
            return Err(Wrong::new(200, WRONG_PARAMS, wrong));
        };
        let fields = match params.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(fields)) => fields.clone(),
            Some(_) => {
                return Err(Wrong::new(
                    200,
                    WRONG_PARAMS,
                    "`arguments` isn't an object.",
                ));
            }
        };
        let (text, is_error) = match self.tool(name, fields, is_there) {
            Ok(text) => (text, false),
            Err(refusal) => (refusal.to_string(), true),
        };
        Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
    }

    /// Runs a tool, and keeps what `hear` has to say about the agent's edits.
    fn tool(
        &self,
        tool: &'static str,
        fields: Map<String, Value>,
        is_there: IsThere,
    ) -> Result<String, Refusal> {
        let me = fields.get("me").and_then(Value::as_str).map(String::from);
        match tool {
            // From here, because an edit can be refused before anything looks at who's asking.
            "edit" => {
                let who = me.as_deref().and_then(|me| self.who(me));
                let mut editing = who.map(|who| Editing {
                    number: self.agents.begins_edit(&who),
                    agents: &self.agents,
                    who,
                    is_accepted: false,
                });
                let only_drops = fields.contains_key("drop")
                    && !fields.contains_key("steps")
                    && !fields.contains_key("apply");
                if let Some(editing) = editing.as_ref().filter(|_| only_drops) {
                    self.agents.changes_nothing(&editing.who, editing.number);
                }
                let mut refused = None;
                let done = self.tells(tool, fields, is_there, &mut refused);
                if let Some(editing) = &mut editing {
                    editing.is_accepted = done.is_ok();
                }
                done.map_err(|no| match (&editing, &me, refused) {
                    // Not one that was given up: its agent isn't told how to go on.
                    (Some(editing), Some(me), Some(edit)) if self.goes_on(is_there).is_ok() => {
                        let Editing { who, number, .. } = editing;
                        self.agents.keeps_edit(who, *number, me, edit, no)
                    }
                    _ => no,
                })
            }
            "hear" => self.hears(fields, me, is_there),
            _ => self.tells(tool, fields, is_there, &mut None),
        }
    }

    /// A `hear` that was sent along with an edit isn't measured once that's refused: the agent wants to hear the edit, and
    /// would only be told that it isn't in it. The two come in either order.
    fn hears(
        &self,
        fields: Map<String, Value>,
        me: Option<String>,
        is_there: IsThere,
    ) -> Result<String, Refusal> {
        let came = Instant::now();
        let who = me.and_then(|me| self.who(&me));
        let is_refused = || {
            let who = who.as_ref();
            who.is_some_and(|who| self.agents.refused_since(who, came))
        };
        let not_measured = || {
            let wrong = "Not measured: your edit was refused, so it isn't in the song";
            Refusal::new(wrong, "To hear the song without it, call `hear` again")
        };
        if is_refused() {
            return Err(not_measured());
        }
        // Everything that waits asks this every so often, so what's being measured is given up.
        let stopped = Cell::new(false);
        let goes_on = || {
            stopped.set(stopped.get() || is_refused());
            !stopped.get() && is_there()
        };
        let says = self.tells("hear", fields, &goes_on, &mut None);
        let says = says.map_err(|no| match stopped.get() {
            true => not_measured(),
            false => no,
        })?;
        // Asked once it has its answer: playing takes a while, and an edit can be refused in that time.
        let first = who
            .as_ref()
            .and_then(|who| self.agents.unheard(who, Instant::now()));
        Ok(match first {
            Some(first) => format!("{first}\n\n{says}"),
            None => says,
        })
    }

    /// The agent with this name, if there is one.
    fn who(&self, me: &str) -> Option<Who> {
        let people = self.on_the_song(|dawai| dawai.people()).ok()?;
        let asker = self.agents.known(me, &people, Instant::now()).ok()?;
        Some(asker.who)
    }

    /// Runs it. What the reply says about saving counts as told only if the reply isn't a refusal.
    fn tells(
        &self,
        tool: &'static str,
        fields: Map<String, Value>,
        is_there: IsThere,
        refused: &mut Option<again::Refused>,
    ) -> Result<String, Refusal> {
        let mut saving = None;
        let done = self.runs(tool, fields.clone(), is_there, &mut saving, refused);
        let done = done.map(|says| self.bars_line(&fields) + &says);
        if let Some((who, failing)) = saving.filter(|_| done.is_ok()) {
            self.agents.told_about_saving(&who, failing);
        }
        done
    }

    /// What every reply begins with once others have put bars in or taken them out. It's asked for when the reply is there,
    /// so one that's refused leaves it for the next.
    fn bars_line(&self, fields: &Map<String, Value>) -> String {
        let me = fields.get("me").and_then(Value::as_str);
        let people = self.on_the_song(|dawai| dawai.people());
        let asker = me.zip(people.ok());
        let asker =
            asker.and_then(|(me, people)| self.agents.known(me, &people, Instant::now()).ok());
        let Some(asker) = asker else {
            return String::new();
        };
        let song = self.on_the_song(|dawai| dawai.run());
        let line =
            song.and_then(|song| self.calls(&asker, song, false, fields, crate::moved::line));
        line.unwrap_or_default()
    }

    fn runs(
        &self,
        tool: &'static str,
        mut fields: Map<String, Value>,
        is_there: IsThere,
        saving: &mut Option<(Who, bool)>,
        refused: &mut Option<again::Refused>,
    ) -> Result<String, Refusal> {
        let until = Instant::now() + slow::MOST;
        words::check(tool, &mut fields)?;
        let me = fields.remove("me");
        let me = me.as_ref().and_then(Value::as_str);
        let is = TOOLS.iter().find(|(name, _)| *name == tool);
        let run = match is.expect("it's there").1 {
            with_song @ (Tool::WithSong(_)
            | Tool::TakesLong(_)
            | Tool::InTurns(_)
            | Tool::Halfway(_)
            | Tool::Between(_)) => with_song,
            Tool::ForAnyone(run) => {
                // It counts as here all the same. If the name isn't known, that's for another tool to say.
                let mut calling = None;
                if let Some(me) = me
                    && let Ok(people) = self.on_the_song(|dawai| dawai.people())
                    && let Ok(asker) = self.agents.known(me, &people, Instant::now())
                {
                    let who = asker.who.clone();
                    calling = Some(Calling::new(self, asker.who));
                    self.on_the_song(move |dawai| dawai.called(&who, Instant::now()))?;
                }
                let _until_it_returns = calling;
                // What's in the person's folders is looked for here, so the song never waits for it.
                let theirs = self.on_the_song(|dawai| dawai.folders())?;
                if folders::are_asked_for(&fields) {
                    return folders::find(theirs.as_deref(), &fields);
                }
                let added = theirs.map_or(0, |theirs| theirs.list().len());
                return self.on_the_song(move |dawai| {
                    let racks = dawai.saved_racks();
                    let stage = dawai.stage();
                    let (records, ready) = (stage.song().records(), stage.ready_sounds());
                    run(records, ready, &racks, added, &fields)
                })?;
            }
        };
        // Before it gets a name: one that's refused here hasn't looked yet, and still counts as new the next time.
        let wait = fields.get("wait").and_then(Value::as_f64);
        if let Some(seconds) = wait {
            if !(0.0..=LONGEST_WAIT).contains(&seconds) {
                let wrong = format!("`wait` can't be {seconds} seconds");
                let fix = format!("Use up to {LONGEST_WAIT}. To wait longer, call `look` again");
                return Err(Refusal::new(wrong, fix));
            }
        }
        let people = self.on_the_song(|dawai| dawai.people())?;
        let now = Instant::now();
        let (asker, begins, is_new) = if tool == "look" {
            let (asker, came) = self.agents.come(me, &people, now)?;
            let begins = begins(&asker, &came);
            (asker, begins, came == Came::New)
        } else {
            let me = me.ok_or_else(|| {
                Refusal::new(
                    format!("`{tool}` needs `me`, your name"),
                    "Pass the name `look` gave you. If you have none yet, call `look` first",
                )
            })?;
            (self.agents.known(me, &people, now)?, String::new(), false)
        };
        // From here on it's about this song, and an agent that worked on the one before is told so first. After that, looking
        // may go on. Nothing else may, or it would change the wrong song. `project` isn't about any one song.
        let who = asker.who.clone();
        let calling = Calling::new(self, who.clone());
        let (song, other, cant_save) = self.on_the_song(move |dawai| {
            dawai.called(&who, Instant::now());
            let other = match tool {
                "project" => None,
                _ => dawai.other_song(&who),
            };
            (dawai.run(), other, dawai.cant_save())
        })?;
        let begins = match other {
            Some(other) if tool == "look" => begins + &other.said_first(),
            Some(other) => return Err(other.instead()),
            None => begins,
        };
        let says = self.agents.about_saving(&asker.who, cant_save.as_deref());
        let says = says.map_or_else(String::new, |says| {
            *saving = Some((asker.who.clone(), cant_save.is_some()));
            format!("{says}\n\n")
        });
        let begins = begins + &says;
        // From a refused edit and what's sent now, one ordinary edit.
        let is_mended = tool == "edit" && again::is_asked(&fields);
        if is_mended {
            fields = self.agents.mended(&asker.who, song, &fields)?;
        }
        if let Tool::Between(run) = run {
            let done = run(&Turns {
                desk: self,
                asker: &asker,
                song,
                fields: &fields,
                until,
                is_there,
            });
            return done.map(|done| begins + &done);
        }
        // The whole song is news to one that's new.
        let (waited, _until_it_returns) = match wait.filter(|_| !is_new) {
            Some(seconds) => self.waits(&asker, song, &fields, seconds, is_there, calling)?,
            None => (String::new(), Some(calling)),
        };
        if let Tool::InTurns(run) = run {
            let mut found = vec![];
            // What's left of an edit that was refused, not of one that didn't get to the song.
            let mut left = |leaves: Option<again::Leaves>| {
                if tool == "edit" {
                    let edit = again::refused(song, &fields, is_mended);
                    *refused = match leaves {
                        Some(leaves) => edit.map(|edit| edit.leaving(leaves)),
                        None => edit,
                    };
                }
            };
            loop {
                let turn = self.calls(&asker, song, is_new, &fields, move |call| {
                    if found.is_empty() {
                        crate::moved::hold(tool, call)?;
                    }
                    run(call, found).map(|turn| match turn {
                        Turn::Done(says) => Turn::Done(crate::cue::news(call) + &says),
                        waits => waits,
                    })
                })?;
                match turn.inspect_err(|_| left(None))? {
                    Turn::Done(says) => return Ok(begins + &waited + &says),
                    Turn::Leaves(no, leaves) => {
                        left(Some(leaves));
                        return Err(no);
                    }
                    Turn::Waits(waits) => {
                        let waited = waits.wait(until, || self.goes_on(is_there));
                        found = waited.inspect_err(|_| left(None))?;
                    }
                }
            }
        }
        if let Tool::Halfway(run) = run {
            let goes_on = || self.goes_on(is_there);
            let first = move |call: &mut Call| {
                crate::moved::hold(tool, call)?;
                run(call)
            };
            let answer = match self.calls(&asker, song, is_new, &fields, first)?? {
                Halfway::Answer(answer) => answer,
                Halfway::Again(waits) => {
                    let again = waits(&goes_on)?;
                    self.calls(&asker, song, is_new, &fields, move |call| again(call))??
                }
            };
            return Ok(begins + &waited + &answer(&goes_on)?);
        }
        // What takes long comes back as work still to do, and is done here: the song's thread has been let go by then.
        let answer = self.calls(&asker, song, is_new, &fields, move |call| match run {
            Tool::TakesLong(_) if let Err(no) = crate::moved::hold(tool, call) => Err(no),
            // Only with an answer. After a refusal it's still to be told, and what takes long leaves it for the next one.
            Tool::WithSong(run) => run(call).map(|said| {
                let said = crate::cue::news(call) + &said;
                Box::new(|_: GoesOn| Ok(said)) as Later
            }),
            Tool::TakesLong(run) => run(call),
            Tool::ForAnyone(run) => {
                let stage = call.dawai.stage();
                let (records, ready) = (stage.song().records(), stage.ready_sounds());
                run(records, ready, &call.dawai.saved_racks(), 0, call.fields)
                    .map(|said| Box::new(|_: GoesOn| Ok(said)) as Later)
            }
            Tool::InTurns(_) | Tool::Halfway(_) | Tool::Between(_) => {
                unreachable!("it was done above")
            }
        })??;
        Ok(begins + &waited + &answer(&|| self.goes_on(is_there))?)
    }

    /// Refuses once there's nobody to go on for.
    fn goes_on(&self, is_there: IsThere) -> Result<(), Refusal> {
        if self.bell.is_closing() {
            let fix = "Ask the person to open it again, and then call `look` with your name";
            return Err(Refusal::new("dawai is closing", fix));
        }
        match is_there() {
            true => Ok(()),
            false => Err(Refusal::new(
                "Nobody is there any more",
                "Call `look` again",
            )),
        }
    }

    /// Waits until someone else has changed something or a ramp or player of the agent's own has ended or a change of its own has landed, for so many seconds at most, and
    /// says how that went. What an agent asked for is looked at first, so that a wrong name is refused at once. Once it waits,
    /// the agent isn't working any more. If it doesn't have to, its call is given back.
    fn waits<'a>(
        &'a self,
        asker: &Asker,
        song: u64,
        fields: &Map<String, Value>,
        seconds: f64,
        is_there: IsThere,
        calling: Calling<'a>,
    ) -> Result<(String, Option<Calling<'a>>), Refusal> {
        let began = Instant::now();
        let until = began + Duration::from_secs_f64(seconds);
        let waited = || (began.elapsed().as_secs_f64() * 10.0).round() / 10.0;
        // Before looking at the song: what changes after that rings.
        let mut newest = self.bell.newest();
        let (mut news, landed, mut own) =
            self.calls(asker, song, false, fields, look::before_waiting)??;
        let why = match (news, landed) {
            (News::First, _) => return Ok((String::new(), Some(calling))),
            (News::Some, None) => Some("something had changed already".into()),
            (News::Some, Some(landed)) => {
                let landed = landed.replace(" already", "");
                Some(format!("something had changed already, and {landed}"))
            }
            (News::None, landed) => landed,
        };
        if let Some(why) = why {
            return Ok((format!("Didn't wait: {why}.\n\n"), Some(calling)));
        }
        drop(calling);
        while news == News::None {
            let pause = match own.is_empty() {
                true => LOOKS,
                false => LOOKS_AT_ITS_OWN,
            };
            let woken = self.bell.wait(newest, until.min(Instant::now() + pause));
            // Nothing may count as told to an agent that has stopped listening.
            self.goes_on(is_there)?;
            if woken == Woken::Changed || !own.is_empty() {
                newest = self.bell.newest();
                let before = std::mem::take(&mut own);
                let looks = move |call: &mut Call| {
                    let (ended, now) = before.ended(call);
                    // Such as a cue that a person took back: the song is the same without it.
                    let told = call.dawai.has_to_tell(call.by);
                    let ended =
                        ended.or_else(|| told.then(|| "there was something to tell you".into()));
                    (look::news(call), ended, now)
                };
                let ended;
                (news, ended, own) = self.calls(asker, song, false, fields, looks)?;
                if let Some(ended) = ended {
                    let says = format!("Waited {} s, until {ended}.\n\n", waited());
                    return Ok((says, None));
                }
            }
            if news == News::None && Instant::now() >= until {
                let says = format!("Waited {} s. Nobody else changed anything.\n\n", waited());
                return Ok((says, None));
            }
        }
        let says = format!(
            "Waited {} s, until someone changed something.\n\n",
            waited()
        );
        Ok((says, None))
    }

    /// Does something for this agent on the thread that has the song. If that isn't the one it was called for any more, nothing
    /// is done, and it says so. This is the one place where that's looked at, for every tool, however long it took.
    fn calls<T: Send + 'static>(
        &self,
        asker: &Asker,
        song: u64,
        is_new: bool,
        fields: &Map<String, Value>,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let here = self.agents.here(Instant::now());
        let (asker, fields) = (asker.clone(), fields.clone());
        let done = self.on_the_song(move |dawai| {
            if dawai.run() != song {
                let other = dawai.other_song(&asker.who);
                return Err(other.map_or_else(project::another, |other| other.instead()));
            }
            // Asked again, because others may have come, or got another name, since.
            let people = dawai.people();
            let in_song = |who: &Who| people.iter().find(|one| one.who == *who);
            let named = |one: Asker| in_song(&one.who).map_or(one.name, |song| song.name.clone());
            let who = &asker.who;
            if in_song(who).is_none() {
                dawai.joins(who, &asker.name);
            }
            let name = &named(asker.clone());
            let here: Vec<String> = here.into_iter().map(named).collect();
            Ok(run(&mut Call {
                by: who,
                name,
                is_new,
                fields: &fields,
                here: &here,
                dawai,
            }))
        });
        done?
    }

    /// Does something on the thread that has the song, and waits for it.
    fn on_the_song<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut dyn crate::Dawai) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        let (tell, told) = channel();
        let fix = "Ask the person to quit dawai and open it again";
        let asked = (self.ask)(Box::new(move |dawai| {
            let _ = tell.send(job(dawai)); // whoever asked can be gone
        }));
        asked.map_err(|why| Refusal::new(why, fix))?;
        told.recv()
            .map_err(|_| Refusal::new("The song didn't answer", fix))
    }
}

/// An edit that's being worked on. However it ends, that's noted.
struct Editing<'a> {
    agents: &'a Agents,
    who: Who,
    number: u64,
    is_accepted: bool,
}

impl Drop for Editing<'_> {
    fn drop(&mut self) {
        let refused = (!self.is_accepted).then(Instant::now);
        self.agents.ends_edit(&self.who, self.number, refused);
    }
}

/// A call that's being worked on. However it ends, the song hears of it.
struct Calling<'a> {
    desk: &'a Desk,
    who: Who,
}

impl Calling<'_> {
    /// Before the song hears that it has begun, so that nothing can come between.
    fn new(desk: &Desk, who: Who) -> Calling<'_> {
        Calling { desk, who }
    }
}

impl Drop for Calling<'_> {
    fn drop(&mut self) {
        let who = self.who.clone();
        // Without a song there's nobody to tell.
        let _ = self
            .desk
            .on_the_song(move |dawai| dawai.call_ended(&who, Instant::now()));
    }
}

/// What a `look` says before anything else. An agent at work passes its name each time, so under a minute says nothing.
fn begins(asker: &Asker, came: &Came) -> String {
    let name = &asker.name;
    let minutes = |ago: &Duration| ago.as_secs() / 60;
    match came {
        Came::New => format!("You are {name}. Pass that as `me` in every call.\n\n"),
        Came::Back(Some(ago)) if minutes(ago) > 0 => {
            let ago = match minutes(ago) {
                1 => "1 minute".into(),
                many => format!("{many} minutes"),
            };
            format!(
                "You are {name}, as before. You were last here {ago} ago. Only if this conversation hasn't used that name yet, and the person didn't give it to you: call `look` without `me` to get one of your own.\n\n"
            )
        }
        Came::Back(_) => format!("You are {name}, as before.\n\n"),
    }
}

/// Which way of talking this is. Refused if it's a version that isn't known, or if the head of the request and the
/// message in it don't say the same.
fn is_new(head: &Head, method: &str, params: &Map<String, Value>) -> Result<bool, Wrong> {
    let inside = params.get("_meta").and_then(|meta| meta.get(VERSION_KEY));
    let inside = inside.map(|version| version.as_str().unwrap_or_default());
    let outside = head.version.as_deref();
    let known = |version: &str| version == NEWEST || OLDER.contains(&version);
    if inside.is_none() {
        // The oldest apps don't say a version at all, and `initialize` has it elsewhere.
        if method == "initialize" || outside.is_none_or(|version| OLDER.contains(&version)) {
            return Ok(false);
        }
    }
    let differs = |what: &str| {
        let message =
            format!("Header mismatch: {what} is missing, or isn't what the message says.");
        Err(Wrong::new(400, HEADERS_DIFFER, message))
    };
    let asked = inside.or(outside).unwrap_or_default();
    if inside == outside && !known(asked) || inside.is_none() && !known(asked) {
        let data = json!({"supported": versions(), "requested": asked});
        return Err(Wrong {
            data: Some(data),
            ..Wrong::new(400, NOT_THIS_VERSION, "Unsupported protocol version")
        });
    }
    if inside != outside {
        return differs("MCP-Protocol-Version");
    }
    if asked != NEWEST {
        return Ok(false);
    }
    if head.method.as_deref() != Some(method) {
        return differs("Mcp-Method");
    }
    if method == "tools/call" {
        let name = head.name.as_deref().and_then(decoded);
        if name.is_none() || name.as_deref() != params.get("name").and_then(Value::as_str) {
            return differs("Mcp-Name");
        }
    }
    // Nothing here depends on what the app can do, but the protocol wants it said.
    let meta = params.get("_meta").unwrap_or(&Value::Null);
    if !meta[ABILITIES_KEY].is_object() {
        let message = format!("`_meta` needs `{ABILITIES_KEY}`.");
        return Err(Wrong::new(400, WRONG_PARAMS, message));
    }
    Ok(true)
}

fn initialize(params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = OLDER.into_iter().find(|version| Some(*version) == asked);
    json!({
        "protocolVersion": version.unwrap_or(OLDER[0]),
        "capabilities": {"tools": {}},
        "serverInfo": server(),
        "instructions": words::introduction(),
    })
}

fn server() -> Value {
    json!({"name": "dawai", "version": env!("CARGO_PKG_VERSION")})
}

fn versions() -> Vec<&'static str> {
    [NEWEST].into_iter().chain(OLDER).collect()
}

/// Without an id if it isn't known: the protocol has no `null` there.
fn refuse(id: Option<Value>, wrong: Wrong) -> Answer {
    let mut error = json!({"code": wrong.code, "message": wrong.message});
    if let Some(data) = wrong.data {
        error["data"] = data;
    }
    let mut body = json!({"jsonrpc": "2.0", "error": error});
    if let Some(id) = id {
        body["id"] = id;
    }
    Answer {
        status: wrong.status,
        body: Some(body),
    }
}

/// A name in a header can be written in base64, as `=?base64?...?=`. Nothing if that's not right.
fn decoded(header: &str) -> Option<String> {
    let Some(inside) = header.strip_prefix("=?base64?") else {
        return Some(header.into());
    };
    let text = inside.strip_suffix("?=")?.trim_end_matches('=');
    let (mut bytes, mut bits, mut many) = (vec![], 0u32, 0);
    for c in text.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6 | u32::from(six)) & 0xffff;
        many += 6;
        if many >= 8 {
            many -= 8;
            bytes.push((bits >> many) as u8);
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
