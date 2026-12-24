import re
def blocks(p, fs):
    s=open(p).read()
    parts=re.findall(r'<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> origin/main\n',s,re.S)
    assert len(parts)==len(fs),(p,len(parts))
    for (o,t),f in zip(parts,fs):
        s=s.replace('<<<<<<< HEAD\n'+o+'=======\n'+t+'>>>>>>> origin/main\n',f(o,t),1)
    open(p,'w').write(s)
both=lambda o,t:o+t
def sub(p,a,b):
    s=open(p).read(); assert s.count(a)==1,(p,a,s.count(a)); open(p,'w').write(s.replace(a,b))
blocks('crates/dawai/src/open_song/tests.rs',[both])
blocks('crates/stage/src/said.rs',[both,both])
blocks('crates/song/src/song.rs',[lambda o,t:'use crate::records::Draft;\n'+t])
blocks('crates/stage/src/asking.rs',[lambda o,t:'''        let (deed, group) = (ask.deed.as_ref(), ask.group.as_deref());
        let number = match group {
            // Its title is about what's different from just before, and not about the steps.
            Some(group) if ask.again => self.song.edit_again(group, steps, ask.by.clone())?,
            _ => self.song.edit_as(deed, group, steps, ask.by.clone())?,
        };
'''])
E='crates/link/src/edits.rs'
blocks(E,[lambda o,t:'''/// The group an edit goes in.
#[derive(Clone, Copy, Default)]
pub struct Into<'a> {
    /// Its first change, if there is one already.
    pub first: Option<u64>,
    /// Whose group is started again with this edit, and its name. See [`Song::edit_again`].
    pub again: Option<(&'a Who, &'a str)>,
}

fn begin<'a>(song: &'a mut Song, group: Into) -> Result<SongDraft<'a>, Refusal> {
    match group.again {
        Some((who, name)) => song.draft_again(who, name),
        None => Ok(song.draft()),
    }
}

pub fn put_together(song: &mut Song, steps: Vec<Json>, group: Into) -> Result<Edit, Not> {
    let new = steps::new_names(&steps)?.into_iter();
    let new: MadeUp = new.map(|(name, kind)| (name, song.new_id(kind))).collect();
    if steps.iter().any(|step| step.get("do").is_some()) {
        return with_actions(song, steps, new, group);
''',
lambda o,t:'''    group: Into,
) -> Result<Edit, Not> {
    let (mut of, mut refused) = (vec![], None);
    // The song is lent to `doing` for as long as that's there.
    let (draft, no_place, came_back) = {
'''+o[o.index('        let draft = match begin'):].replace('begin(song, again)','begin(song, group)')])
s=open(E).read(); s=s.replace('begin(song, again)','begin(song, group)').replace('            group,\n            shaped','            group: group.first,\n            shaped'); open(E,'w').write(s)
blocks('crates/link/src/windows.rs',[lambda o,t:o.replace('''                let starts_again = again.is_some();
''','''                let starts_again = again.is_some();
''').replace('''                        edit = Some(edits::put_together(song, steps, again));
''','''                        let first = group.as_ref().and_then(|name| song.group(&by.who, name));
                        let into = edits::Into { first, again };
                        edit = Some(edits::put_together(song, steps, into));
'''),
lambda o,t:'''                if let Some(group) = &group {
                    asks = asks.in_group(group);
                }
                if starts_again {
                    asks = asks.again();
'''])
