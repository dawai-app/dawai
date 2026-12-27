// The top of the mixer under Clips, as it will be: ?mixer&pretend= one of those in pretend.tsx, such as mixing. It stands in the
// window's place, with no more of the window than the mixer needs: the letters, outputs and sends are the window's own parts.
import { useCallback, useState } from "react";
import { Amount, Level, Mute, Notices, Solo, Stop, trackVars } from "../look/index.ts";
import { ClipGrid, gridRows, RowHeads } from "../views/clipgrid.tsx";
import { Connects, useConnecting } from "../views/connecting.tsx";
import { lettersOf } from "../views/mixer/letters.ts";
import { Lettered, Sends } from "../views/mixer/sends.tsx";
import { drawn, typing } from "../views/model.ts";
import type { Open } from "../views/slot.ts";
import { TrackName, nameAloud } from "../views/trackname.tsx";
import type { Window } from "../views/window.tsx";
import "../views/views.css";
import "./mixer.css";

export function Mixer({ song, now, act, trouble, said = [], onSaid = () => {} }: Parameters<typeof Window>[0]) {
  const tracks = drawn(song), [chosen, choose] = useState<string>();
  const selected = chosen ?? tracks[0]?.id;
  const open = useCallback<Open>((what) => choose(what.track), []);
  const { connecting, bar, menus } = useConnecting({ song, act, over: !!trouble, open, selected, onList() {}, onNamed() {}, onFade() {} });
  const letters = lettersOf(song), rows = gridRows(song);
  return (
    <Connects value={connecting}>
      <div style={{ height: "100vh", display: "flex", flexDirection: "column" }}>
        <main className="view" style={{ flex: 1 }}>
          {bar}
          <div className="clips scrolls mixer-page" data-mixer-view style={{ "--rows": rows, "--tracks": tracks.length } as Record<string, number>}>
            <div className="corner top" />
            <div className="names">{tracks.map((t) => (
              <button key={t.id} type="button" className="track-name" data-drop-track={t.id} aria-pressed={selected === t.id} aria-label={`${letters.has(t.id) ? `${letters.get(t.id)}, ` : ""}${nameAloud(t)}`} style={trackVars(t.colour)} onClick={() => choose(t.id)}>
                <Lettered letter={letters.get(t.id)} colour={t.colour}><TrackName track={t} /></Lettered>
              </button>
            ))}</div>
            <RowHeads song={song} act={act} />
            <ClipGrid song={song} now={now} act={act} selected={selected} openSlot={0} onSelect={choose} onSlot={() => {}} />
            <div className="corner stop" />
            <div className="stops">{tracks.map((t) => <Stop key={t.id} track={t.name} onPress={() => act.launch(t.id, "stop")} />)}</div>
            <div className="corner foot"><span className="dim">Output</span>{letters.size > 0 && <span className="dim">Sends</span>}</div>
            <div className="strips">{tracks.map((t) => (
              <div key={t.id} className="strip" data-drop-track={t.id} style={trackVars(t.colour)}>
                <Sends song={song} act={act} track={t} chosen={selected === t.id} onOpen={choose} />
                <div className="rest">
                  <Level name={`${t.name} level`} value={t.level} text={t.levelText} meter={now.meter?.(t.id)} onTurn={(v) => act.level(t.id, v)} onType={typing(t.levelRead, (v, exact) => act.level(t.id, v, exact))} />
                  <div>
                    <Amount name={`${t.name} pan`} value={t.pan ?? 0.5} text={t.panText ?? "Centre"} start={0.5} showText={false} onTurn={(v) => act.pan(t.id, v)} />
                    <Mute track={t.name} on={!!t.muted} onPress={() => act.mute(t.id)} />
                    <Solo track={t.name} on={!!t.soloed} onPress={() => act.solo(t.id)} />
                  </div>
                </div>
              </div>
            ))}</div>
          </div>
        </main>
      </div>
      <Notices messages={said} onGone={onSaid} />
      {menus}
    </Connects>
  );
}
