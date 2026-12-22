# Measurements: app window and drawing

Research date: 2026-12-22. What dawai does with this is in [suggestions.md](suggestions.md). **[M]** = measured here, **[S]** = from a source, **[J]** = judgement.

## Options

| | Electron | Tauri 2 (WKWebView) | Swift, AppKit/SwiftUI, Metal | Rust native (gpui, egui, Xilem) |
|---|---|---|---|---|
| Drawing | 120 fps with WebGL2 [M] | 60 fps by default; 120 with a private setting [M] | Highest ceiling; not measured | High ceiling; not measured |
| Input latency | Not measured; compositor adds some delay | Not measured; 60 fps cap adds up to 8 ms per frame | Expected best [J] | Expected near native [J] |
| Text, accessibility | Mature DOM and ARIA; canvas needs a parallel tree | Same model, VoiceOver through WebKit | Best for standard controls; custom Metal views need work | AccessKit exists; less proven |
| Automated tests | Playwright, same tests in Chromium | WebdriverIO with a server embedded in the app | XCUITest; needs a logged-in desktop session | Mostly in-process tests, build your own |
| Reload while editing | Hot module reload | Same for UI; Rust shell rebuilds | Compile and relaunch; previews help in part | Compile and relaunch |
| Bundle | 254 MB, 120 MB zip [M] | 8.6 MiB in one demo [S1] | Few MB | Not measured |
| Models write it | Very well [J] | UI very well, shell well [J] | Well; concurrency and Metal need more checking [J] | Weakest: APIs change often [J] |

### Electron
- Playwright calls its Electron support "experimental" [S2]. It worked here with Electron 45.8.2 and Playwright 1.66.1 [M]. To limit exposure, run most UI tests in plain Chromium and only a few against Electron.
- Playwright cannot intercept native dialogs [S2], so file dialogs need a replaceable wrapper.
- A new major version ships every 8 weeks and only the latest three are supported [S3]. Budget for regular upgrades.
- macOS auto-update requires a signed app [S4]. Outside the App Store, also plan for Developer ID signing and notarization, including the bundled Rust binary. These need an Apple account and were not tested.

### Tauri 2
- **Frame rate:** WKWebView ran at 59 to 60 fps here on macOS 27.3. Turning off WebKit's `PreferPageRenderingUpdatesNear60FPSEnabled` through a private API gave 120 fps with WebGL [M]. The WebKit request for a public option is still open [S5]. A plug-in's README says macOS 26 removed the cap [S6]; my result contradicts that for a plain WKWebView on this Mac.
- **Testing:** this has improved. Tauri now recommends WebdriverIO, which embeds a WebDriver server in the app and supports macOS. Driving `tauri-driver` directly still excludes macOS [S7]. Playwright's own WebKit build is not the system WKWebView, so it is not an equal substitute.
- **Fit:** a Rust backend in the shell matters less when the Rust program already runs apart from the window.
- **Updates:** it has a signed updater whose signature check cannot be disabled [S8].

### Swift and Metal
The best result for feel, memory and Mac integration, and the right choice if a person were hand-crafting a Mac-only product. Here it loses on the feedback loop: UI tests need a real desktop session, which conflicts with a person using the Mac and with several agents testing at once. [J]

### Rust native
- **gpui:** version 0.3.0 was published 2026-12-09 [S9]. Upstream now has AccessKit work and a headless test context, with fixes still landing in December 2026 [S10].
- **egui:** its README warns that new releases will have breaking changes; accessibility comes through AccessKit [S11].
- **Xilem:** calls itself experimental [S12].

None has a ready equivalent to DOM inspection plus Playwright. Revisit gpui in a year.

### Comparable products
- **Bitwig** separates application, audio engine and plug-ins, so an engine crash does not close the program [S13].
- **Ableton Live** uses its own in-house view framework, which its engineering manager describes as a maintenance constraint [S14].
- **openDAW** is an active DAW written in TypeScript for the browser. It avoids external frameworks and lists a Tauri wrapper as a possible offline app [S15].
- I found no major commercial desktop DAW confirmed to use Electron. 

## Measurements

MacBook with M4 Pro, macOS 27.3, 120 Hz built-in display. Load average was 6 to 10 because other work was running. **The screen was locked** during at least the WKWebView runs, and probably others. Single runs unless stated, so treat small differences as noise.

### 1. Local socket
A Rust process sent 536-byte binary messages (64 stereo levels plus a timestamp). The page echoed each one and Rust timed the round trip. Runs were 5 s, or 4 s under load. WebSocket used `tungstenite` with `TCP_NODELAY`. The MessagePort path was Rust, Unix socket, Electron main, MessagePort, page.

| Round trip, ms | 60/s p50 / p99 / max | 120/s p50 / p99 / max |
|---|---|---|
| WebSocket, headless Chromium | 0.29 / 2.02 / 4.37 | 0.26 / 0.44 / 4.35 |
| WebSocket, Electron | 0.25 / 0.48 / 1.36 | 0.23 / 0.40 / 1.92 |
| MessagePort, Electron | 0.35 / 1.11 / 9.92 | 0.28 / 0.52 / 4.71 |
| WebSocket, Electron, drawing at 120 fps | 0.38 / 0.93 / 1.00 | 0.23 / 0.74 / 0.99 |
| MessagePort, Electron, drawing at 120 fps | 0.49 / 0.99 / 1.22 | 0.32 / 0.84 / 0.98 |

| 1 MB JSON snapshot, 30 requests | p50 | p99 |
|---|---|---|
| WebSocket, headless Chromium | 2.6 ms | 4.2 ms |
| WebSocket, Electron | 0.4 ms | 2.1 ms |
| MessagePort, Electron | 4.7 ms | 5.0 ms |
| Decode and `JSON.parse`, extra (all) | 1.9 to 2.0 ms | 2.2 to 2.6 ms |

**Jitter comes from the sender's timer, not the socket.** Rust's `thread::sleep` woke late by up to 8.3 ms at 60/s and 4.2 ms at 120/s, and arrival spacing was off by the same amounts. Raising the thread's QoS to user-interactive did not help. Therefore timestamp messages from the audio clock, and have the UI compute the playhead for each frame instead of drawing it when a message arrives.

WebSocket was as fast or faster than MessagePort, is simpler, and works in a plain browser. Use it. The server must bind to loopback, check `Origin` and require a per-launch token, because any web page can try to reach a local port.

### 2. Drawing
64 tracks and 2,000 clips: 1,000 waveforms from 4,096 peak pairs with reduced levels, and 1,000 note clips of 32 notes. Clip names, 64 stereo meters and a playhead moved while the view scrolled and zoomed 1x to 32x. Canvas was 1720x980 points at 2x. All 64 tracks were visible. Electron and WKWebView used that full-size canvas inside a 900x600 window that did not take focus. Each run lasted 5 s. Times are between `requestAnimationFrame` calls; they do not prove each frame reached the screen.

| | fps | Frame p50 / p99 / max, ms | JS p50 / p99, ms |
|---|---|---|---|
| Electron, Canvas 2D direct | 108 | 8.3 / 15.4 / 272 | 3.0 / 6.4 |
| Electron, Canvas 2D tiles | 115 | 8.3 / 10.3 / 209 | 0.2 / 3.3 |
| **Electron, WebGL2** | **120** | **8.3 / 10.2 / 12.6** | **0.1 / 0.3** |
| WKWebView, Canvas 2D direct | 60 | 17 / 27 / 40 | 3 / 6 |
| WKWebView, Canvas 2D tiles | 59 | 17 / 19 / 91 | 0 / 3 |
| WKWebView, WebGL2 | 59 | 17 / 18 / 122 | 0 / 1 |
| WKWebView, private 120 setting, WebGL2 | 120 | 8 / 10 / 15 | 0 / 1 |
| WKWebView, private 120 setting, Canvas direct | 72 | 13 / 18 / 36 | 3 / 10 |

- WebGL2 drew all 36,000 rectangles every frame with no culling. Waveforms were looked up in a texture by the shader.
- WebGL2 with a forced one-pixel read each frame, which waits for the GPU, took 1.4 ms p50 and 1.8 ms p99 in headless Chromium with frame limits off. That leaves most of the 8.3 ms budget.
- The tile test allowed about 3 ms of tile drawing per frame and left holes for tiles not ready (315 misses in Electron). A real version would show the old zoom level instead. It also had one 209 ms stall, cause not investigated.
- Headless Chromium ran at about 60 fps by default. Unlimited headless runs without a GPU wait gave misleading results, including one 2.5 s stall with WebGL, so they are not used for ranking.
- WKWebView rounds timers to 1 ms. WebGPU was not measured.

### 3. Size and idle memory
- **Electron:** the stock 45.8.2 app with our files copied in and ad-hoc signed is 254 MB (`du`), 120.5 MB zipped (`ditto`). Built by hand, not with a packager.
- **Idle, one small page, 9 s after launch:** `footprint` total 84 MB over 4 processes. Summed RSS was 361 MB, which counts shared pages repeatedly.
- **Bare Swift app with WKWebView, same page:** 63 MB over 4 processes. This approximates Tauri's floor; it is not Tauri.
- **Tauri, not built:** one published demo reports 8.6 MiB against 244 MiB for Electron, and 172 MB against 409 MB with six windows, from a single run [S1].

### 4. Test speed
Node script with Playwright: launch, click a button, wait for the changed text, save a screenshot. Six runs each, median; the page was nearly empty.

| | Median | Slowest |
|---|---|---|
| Electron, hidden window, full launch | 0.36 s | 0.88 s |
| Electron, shown without focus | 0.36 s (one run) | |
| Headless Chromium, full launch | 0.41 s | 1.00 s |
| Headless Chromium, already running, new context | 0.20 s | 0.21 s |

## Not proven

- **Input latency** was not measured. Before committing, record a clip drag and a fader move with a high-speed camera on an unlocked screen, beside an existing DAW.
- The drawing test lacked React, real project updates, external displays and long sessions.
- Third-party plug-in windows were not tested. The Rust side, or a helper process, should open them as separate native windows; embedding them in the web page is a risk in either web shell.
- Signing, notarization, updates and VoiceOver were not exercised.

## Sources

Read directly unless marked "search summary".

- S1 https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4
- S2 https://playwright.dev/docs/api/class-electron (dialog limit: search summary)
- S3 https://www.electronjs.org/docs/latest/tutorial/electron-timelines
- S4 https://www.electronjs.org/docs/latest/api/auto-updater
- S5 https://bugs.webkit.org/show_bug.cgi?id=294338
- S6 https://docs.rs/crate/tauri-plugin-macos-fps/0.1.0/source/README.md (search summary)
- S7 https://v2.tauri.app/develop/tests/webdriver/ (`tauri-driver` limit: search summary); https://webdriver.io/docs/desktop-testing/tauri
- S8 https://v2.tauri.app/plugin/updater/
- S9 https://crates.io/crates/gpui
- S10 https://github.com/zed-industries/zed/pull/67814 and https://github.com/zed-industries/zed/pull/67911 (titles and dates only)
- S11 https://github.com/emilk/egui
- S12 https://github.com/linebender/xilem
- S13 https://www.bitwig.com/modern-foundations/
- S14 https://softwareengineeringdaily.com/wp-content/uploads/2025/01/SED1796-Ableton.txt
- S15 https://github.com/andremichelle/openDAW
- S16 https://madebyevan.com/figma/how-figmas-multiplayer-technology-works/
