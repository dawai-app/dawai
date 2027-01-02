// What the app is called, and where its things are. Read by the app itself, by build.ts and by put.ts.
import { join } from "node:path";

export const NAME = "dawai";
/** The Mac knows an app by this. dawai's own folder has the same name: see plan/core.md, "On the Mac". */
export const ID = "org.dawai.app";
/** In the app, beside its code. Without it the app doesn't start, so none ever opens the owner's songs by mistake. */
export const START = "start.json";
/** Our program's name inside the app. "dawai" is the window's. */
export const PROGRAM = "dawai-program";
/** The page's address. Electron answers it, so there's no port, and no website can have it. */
export const PAGE = "dawai://window";

/** `null`: for the owner. Otherwise a folder that has everything of a try: the app, its own files and its songs. */
export interface Start { tries: string | null }

/** The id is another one too, so the Mac never takes a try for the owner's app. */
export const idOf = (start: Start) => (start.tries === null ? ID : `${ID}.try`);

/** The other app's, on the owner's Mac. dawai refuses them too, but only after folders were made there. */
export const notOurs = (folder: string) => folder.split("/").some((name) => name === ".dawai" || name === "dawai-safe-copies");

/** What macOS knows a song's folder by. */
export const SONG = "org.dawai.song";

/** What build.ts adds to the app's Info.plist: a song's folder, `Name.dawai`, is one thing in Finder, and a double-click opens
 *  it in dawai. Only in the owner's app: a try that claimed songs too could be given one of the owner's. */
export const claims = ({ tries }: Start): Record<string, unknown> => (tries !== null ? {} : {
  UTExportedTypeDeclarations: [{ UTTypeIdentifier: SONG, UTTypeDescription: "dawai song", UTTypeConformsTo: ["com.apple.package"], UTTypeTagSpecification: { "public.filename-extension": ["dawai"] } }],
  CFBundleDocumentTypes: [{ CFBundleTypeName: "dawai song", CFBundleTypeRole: "Editor", LSHandlerRank: "Owner", LSItemContentTypes: [SONG], LSTypeIsPackage: true }],
});

export function readStart(text: string): Start {
  const { tries } = JSON.parse(text) as Partial<Start>;
  if (tries !== null && (typeof tries !== "string" || !tries.startsWith("/"))) throw new Error(`${START} doesn't say where dawai's things are`);
  return { tries };
}

export interface Places { data: string; songs: string; app: string; agents: number; muted: boolean }

/** `home`: the person's home folder. */
export const places = ({ tries }: Start, home: string): Places => tries !== null
  ? { data: join(tries, "data"), songs: join(tries, "songs"), app: join(tries, "Applications", `${NAME}.app`), agents: 0, muted: true }
  // The port for agents is always the same one, so an agent that's connected once stays connected.
  : { data: join(home, "Library/Application Support", ID), songs: join(home, "Music/dawai"), app: join("/Applications", `${NAME}.app`), agents: 7373, muted: false };

/** The other Applications folder, where none of ours may lie: the one in the home folder. A try has one of its own. */
export const otherApplications = ({ tries }: Start, home: string) => join(tries === null ? home : join(tries, "home"), "Applications");
