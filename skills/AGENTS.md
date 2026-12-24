# What agents read before they work in dawai

- **Every change to dawai/SKILL.md needs the yes of the lead of [working with agents](https://github.com/dawai-app/dawai/issues/6).** It says what's true in main: words for something new go in with it.
- **Whoever adds words says in the pull request how long the longest message is then.** It can have 20,000 characters, with the words around it for a try. On the branch `player/fresh-agent-try`, `python3 tries/brief 0 <commit> > /dev/null` prints it.
- **What only some jobs need goes on a help page,** in crates/tools/src/help, and SKILL.md says which to ask `find` for. No recipes for particular sounds in either.
