import re,subprocess
M=re.compile(r'<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> origin/builder-37/533-try\n',re.S)
def both(p,f):
    s=open(p).read(); s=M.sub(f,s); assert '<<<<' not in s,p; open(p,'w').write(s)
def impl(m):
    a,b=m.group(1),m.group(2); i=a.rindex('    fn render('); return a[:i]+b
for p in ['crates/dawai/examples/edit_speed.rs','crates/dawai/src/agents.rs','crates/tools/src/edit/tests.rs','crates/tools/src/hear/tests.rs','crates/tools/src/heard/tests.rs','crates/tools/src/mcp/tests.rs','crates/tools/src/tries.rs','crates/tools/src/undo/tests.rs','crates/tools/tests/door.rs']: both(p,impl)
# hear.rs
def hear(m): return m.group(1).replace('measured(dawai, to_hear','measured(dawai, song.records, to_hear')
both('crates/tools/src/hear.rs',hear)
def lib(m):
    a,b=m.group(1),m.group(2)
    if 'Turn' in a: return a
    i=a.rindex('    /// Plays some of the song'); return a[:i]+b
both('crates/tools/src/lib.rs',lib)
n=[0]
def edit(m):
    a,b=m.group(1),m.group(2); n[0]+=1
    if n[0]==1:
        return b
    i=b.index('fn work(call')
    return b[:i]+"""fn work(call: &mut Call, found: Vec<Found>) -> Result<Turn, Refusal> {
    let steps = steps_of(call)?;
    let ask = heard::ask(call, call.fields.get("say").and_then(Json::as_str))?;
"""+a.lstrip('\n')
both('crates/tools/src/edit.rs',edit)
s=open('crates/tools/src/edit.rs').read()
old="    let whole = in_song(call, |song| put_together(song, &steps))?;\n    let song = in_song"
assert old in s
s=s.replace(old,"""    let whole = match in_song(call, |song| put_together(song, &steps, &[]))? {
        Put::Whole(whole) => whole,
        Put::Wants(wanted) => {
            let wrong = "hear can't try that yet, because it takes work of its own first";
            let no = Refusal::new(wrong, "Leave it out, or make it with edit");
            return Err(in_step(wanted.step, steps.len(), no));
        }
    };
    let song = in_song""")
open('crates/tools/src/edit.rs','w').write(s)
# skill
a='skills/dawai/SKILL.md'; s=open(a).read(); m=M.search(s); A=m.group(1).splitlines(True); B=m.group(2).splitlines(True); print(''.join(A)); print(''.join(B)); new=''.join(A)+B[2]; open(a,'w').write(M.sub(lambda _:new,s))
