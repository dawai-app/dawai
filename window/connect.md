A button in the top bar that shows how to connect an agent, and dawai's half of it. **Part of #26:** the ticket closes after a try with a real Claude Code. This is a draft: nothing in it has been compiled or run yet.

**What a person sees**
- **"Connect an agent"** in the top bar, and in the Agents panel under "No agent has used dawai since you opened it." Both open the same steps: a command to copy for Claude Code, and the address for any other app.
- **The key shows as dots** and is copied for real.
- **When an agent comes,** a notice says "Moss is here." The button becomes a small +, for another one. Steps that are open stay open.
- **With no room for the words** the button is the + from the start. In a low window the steps scroll in their panel.
- **While dawai doesn't answer,** the steps say so, and come by themselves once it's back.
- **When agents can't connect,** the panel says why in dawai's words, such as "Agents can't connect right now: port 7373 is taken by another program. Quit that program, then quit dawai and open it again."
- **If the key was damaged,** the steps say so, and the command takes the old address out of Claude Code first.

**dawai's half,** in `crates/link` and `crates/dawai`: a window that asks is told the address and the key, or why there is none. It's only in that answer: not in what each window gets at the start, not in `running.json`, and nothing that holds it prints it. The window asks each time the steps open, and forgets it when they close.

**The button isn't there until agents can change the song.** Today they can only look, so step 2 would fail (chief-designer-1's point). dawai offers the address to windows from the day `edit` is one of its tools, and the button comes by itself then. A test holds that.

**"Once is enough" holds:** the key stays the same (#408), and `start` always gives port 7373 (tester-1). A test connects an agent, starts dawai again on the same port, and gets the same address.

**It stands on #408,** which is in main now.

**Two older tests are steadier (#196):** in `app/gallery/pretend.test.ts` they waited a fixed 60 ms, which is too short on a busy computer. They wait for the answer now.

**What was run:** only the type check of the app. The tests are written, and 27 mistakes to plant.

**Not checked:** a real agent's app with it. That is the Tester's, once this and `edit` are in one copy.

**For your yes:** designer-4 and chief-designer-1 (all that's seen, and `plan/look.md`), and the chief architect (`crates/link`, `crates/dawai`, and the message in `app/link/messages.ts`).

Built with [aaw](https://github.com/colinhallett/aaw)
