// What "About dawai" shows. The app answers it at dawai://window/about, and its links open the texts in windows of their own.

/** They're beside the app's own code: build.ts puts them there. */
export const TEXTS = [
  { address: "/licences/dawai.txt", name: "dawai’s licence" },
  { address: "/licences/others.txt", name: "Licences of the code in dawai" },
  { address: "/licences/electron.txt", name: "Electron’s licence" },
  { address: "/licences/chromium.html", name: "Licences of the code in Electron" },
] as const;

/** These pages run nothing and fetch nothing. */
const MAY = `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">`;

/** One of them as a page in our colours. They're in the page itself: Electron's text is so long that they'd come late. */
export function licence(address: string, its: string): string {
  const page = address.endsWith(".html") ? its : `<pre>${its.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</pre>`;
  return `<!doctype html><meta charset="utf-8">${MAY}<style>:root { color-scheme: dark; background: #142421; color: #f3eede; } a { color: #ffb340; } pre { white-space: pre-wrap; }</style>${page}`;
}

const SOURCE = "https://github.com/dawai-app/dawai";

/** `package`: the app's own package.json, with its version and the commit it was made from. */
export function about(its: string): string {
  const { version, commit } = JSON.parse(its) as { version: string; commit: string };
  return `<!doctype html>
<html lang="en">
<meta charset="utf-8">
${MAY}
<meta name="color-scheme" content="dark">
<title>About dawai</title>
<style>
  html { background: #142421; color: #f3eede; font: 14px/1.5 system-ui, sans-serif; }
  body { margin: 0; padding: 28px 32px; }
  h1 { font-size: 22px; margin: 0; }
  p { margin: 12px 0 0; user-select: text; }
  details { margin-top: 18px; }
  summary { display: inline-block; padding: 5px 14px; border-radius: 4px; background: #24423b; cursor: default; }
  a { color: #ffb340; cursor: default; }
  :focus-visible { outline: 2px solid #ffb340; outline-offset: 2px; border-radius: 2px; }
  ul { margin: 6px 0 0; padding: 0 0 0 18px; }
</style>
<h1>dawai</h1>
<p>Version ${version}, made from ${commit.slice(0, 8)}</p>
<p>dawai is free software under the GNU General Public License, version 3. It comes without any warranty.</p>
<p>Its source is at ${SOURCE}</p>
<details><summary>Licences</summary><ul>${TEXTS.map(({ address, name }) => `<li><a href="${address}" target="_blank">${name}</a></li>`).join("")}</ul></details>
</html>`;
}
