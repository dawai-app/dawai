// The connection to dawai as a browser makes it.
import type { Connect, Hears, Line } from "./dawai.ts";

/** Where dawai listens, and what it wants to hear first. Both are new each time it starts. */
export interface Where { port: number; secret: string }

/** What /where answered. While dawai isn't there, that's not an address. What's wrong never says the secret. */
export async function read(answer: Response): Promise<Where> {
  const { port, secret } = answer.ok ? ((await answer.json()) as Partial<Where>) : {};
  if (!Number.isInteger(port) || typeof secret !== "string" || !secret) throw new Error("Nobody said where dawai is");
  return { port: port!, secret };
}

/** dawai ended before it had a song. `first`: it was only the song that was open last, so dawai can begin with First song. `exactly`:
 *  what's wrong with it, for whoever repairs it. */
export interface Stuck { wrong: string; first: boolean; exactly?: string }
/** It ended later than that, by itself. */
export type Ended = "ended";

/** Whether /where says one of those, instead of only that dawai isn't there yet. */
export async function stuckAt(answer: Response): Promise<Stuck | Ended | undefined> {
  if (answer.ok) return;
  const { wrong, first_song, exactly, ended } = (await answer.json().catch(() => ({})) ?? {}) as { wrong?: unknown; first_song?: unknown; exactly?: unknown; ended?: unknown };
  if (ended === true) return "ended";
  return typeof wrong === "string" && wrong ? { wrong, first: first_song === true, ...(typeof exactly === "string" && exactly && { exactly }) } : undefined;
}

/** `where` is asked again for each connection. All go to the same place: dawai tells them apart by their `hello`. */
export function connectTo(where: () => Promise<Where>, Socket: Pick<typeof WebSocket, "prototype"> & (new (url: string) => WebSocket) = WebSocket): Connect {
  const line = (to: Hears): Line => {
    let socket: WebSocket | undefined, over = false;
    // At once, also when it's this side that ends it: a dawai that hangs would never say goodbye.
    const end = () => { if (over) return; over = true; to.closed(); };
    where().then(({ port, secret }) => {
      if (over) return;
      const s = (socket = new Socket(`ws://127.0.0.1:${port}/`));
      s.onopen = () => { if (!over) to.opened(secret); };
      s.onmessage = (e) => { if (!over) to.heard(e.data as string); };
      s.onclose = end;
    }).catch(end);
    return { send: (what) => { if (!over) socket?.send(what); }, close: () => { socket?.close(); queueMicrotask(end); } };
  };
  return { all: line, place: line, file: line, folders: line };
}
