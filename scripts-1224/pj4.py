import json
def rep(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70])
        s=s.replace(a,b)
    open(p,'w').write(s)
P='crates/tools/src/project.rs'
s=open(P).read()
old='"Call `look` first, to see the song that\'s open now"'
assert s.count(old)==2
s=s.replace(old,"LOOK_FIRST")
open(P,'w').write(s)
rep(P,[
('/// The songs there are. It touches','''/// Without the end, two agents could go on opening their own song in turns.
const LOOK_FIRST: &str = "Call `look` first, to see the song that's open now. If what you were doing belongs in the other song, tell the person, and don't open that one by yourself";

/// The person, as [`others`] calls them.
const PERSON: &str = "the person";

/// The songs there are. It touches'''),
('another song, {now:?}. Your edits are all in {before:?}, but a cue of yours that was still waiting there is gone"','another song, {now:?}, for everyone. Your edits are all in {before:?}, and any cue you had waiting there won\'t happen"'),
('"{}. To open it, use {{','"{}. To open {name:?} all the same, use {{'),
('    if !others.is_empty() {\n        said','    if others.iter().any(|one| one != PERSON) {\n        said'),
('others.push("the person".to_string())','others.push(PERSON.to_string())'),
('                    "The original stays open",','                    "The original stays open. For a copy that has that too, make another one under a new name",'),
('''    let are = if others.len() == 1 { "is" } else { "are" };
''','''    let (are, them) = match others.len() {
        1 => ("is", "them too"),
        _ => ("are", "all of them"),
    };
'''),
('would open for everyone"),\n        "Ask first. If they agree, add \\"anyway\\": true",','would open for {them}"),\n        "If the person asked you for this, add \\"anyway\\": true. Otherwise ask them first",'),
])
p='crates/tools/src/tools.json'
d=json.load(open(p))
t=[t for t in d["tools"] if t["name"]=="project"][0]
t["description"]="""The songs in dawai. `do` is one of these:
list: every song, and which one is open
open: another song, by its name in the list
new: an empty song, called `name`
copy: this song as it is now, called `name`. Nothing from before can be undone in the copy. The original stays as it is.
After the last three, that song is open for everyone, and the one before is saved. So use them only if the person asked for it or agreed. They're refused while the person is listening."""
t["inputSchema"]["properties"]["anyway"]["description"]="true opens it although others are here. Only if the person asked for this or agreed"
a="`hear` measures how it sounds."
assert d["instructions"].count(a)==1
d["instructions"]=d["instructions"].replace(a,a+" `project` opens another song, or makes one.")
open(p,'w').write(json.dumps(d,indent=2,ensure_ascii=False)+"\n")
rep('crates/tools/src/mcp/tests.rs',[('has opened another song, \\"Snow\\". Your edits are all in \\"Rain\\", but a cue of yours that was still waiting there is gone. "','has opened another song, \\"Snow\\", for everyone. Your edits are all in \\"Rain\\", and any cue you had waiting there won\'t happen. "')])
rep('app/gallery/trouble.test.ts',[('test("dawai is away for long','''test("an agent opens another song: the window begins afresh, and nothing of the last one is left", async () => {
  const { page } = await open();
  // An agent comes, which is an ordinary notice about the last song. And a track is chosen.
  await pretend(page, (p) => { p.people = [...p.people, { id: "a9", name: "Juno", person: false }]; p.say({ is: "people", people: p.people }); });
  await says(page, "Juno is here.");
  await page.getByRole("tab", { name: "Mix" }).or(page.getByRole("button", { name: "Mix" })).first().click();
  await pretend(page, (p) => { p.started = p.run; p.openedBy = "Moss"; p.saving = { saving: "yes" }; p.song.set("song", { ...p.song.get("song")!, name: "Rain" } as never); p.restart([...p.song.values()]); });
  await says(page, "Moss opened “Rain”. The song before it is saved.");
  assert.equal(await page.locator(".notice").count(), 1, "only the new one");
  assert.equal(await page.title(), "Rain");
});

test("dawai is away for long''')])
