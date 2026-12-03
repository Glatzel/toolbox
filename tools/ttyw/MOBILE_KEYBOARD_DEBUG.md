# Mobile Keyboard Gap — Windows ADB Debug Note

> Temporary debug handoff note for PR #965 (`feat/improve-ttyw`). Remove this file (and the pointer in `AGENTS.md`) once the mobile layout issue is resolved.

## Symptom

- **Mobile Edge** (URL bar at bottom) and **another mobile browser** (URL bar at top):
  - When the soft keyboard opens, an empty space filled with `#1d2026` (terminal background color) appears **between the browser's URL bar and `ttyw`'s UI elements**.
- Desktop and non-keyboard mobile layouts work as expected.

## What Was Already Tried (Did Not Fix the Symptom)

1. Commit `f7295c8`:
   - Locked `html, body` with `position: fixed; inset: 0;`
   - Set `#app-shell` `style.top = vv.offsetTop` and `style.height = vv.height` from `window.visualViewport`
   - Added `.app-shell.keyboard-open .m3-extra-keys { padding-bottom: 4px; }` to remove `env(safe-area-inset-bottom)` while keyboard is open
2. Commit `eba5362`:
   - Reverted `html, body` back to normal flow (`height: 100%; width: 100%; overflow: hidden;`)
   - Switched `.app-shell` to `position: fixed; inset: 0;`
   - Changed `MobileKeysPanel._setupVisualViewport()` to only apply `visualViewport` `top`/`height` when `layoutH - vv.height > 120` (iOS overlay keyboard), clearing inline styles on Android `interactive-widget=resizes-content`

## Relevant Files

- `tools/ttyw/frontend/index.html` (`interactive-widget=resizes-content` meta tag & DOM structure)
- `tools/ttyw/frontend/src/main.css` (`html, body`, `.app-shell`, `.terminal-wrapper`, `.m3-top-pill`, `.m3-extra-keys`)
- `tools/ttyw/frontend/src/mobile-keys.ts` (`_setupVisualViewport()`)
- `tools/ttyw/frontend/src/sessions-ui.ts` (top toolbar)
- `tools/ttyw/frontend/src/terminal.ts` (`TerminalClient` + `ResizeObserver`)

## Windows ADB + DevTools Debug Workflow

1. Install ADB on Windows if not installed:

   ```powershell
   pixi global install android-sdk-platform-tools
   adb devices
   ```

2. Capture a screenshot on the phone while the keyboard is open (inspect visually):

   ```powershell
   adb exec-out screencap -p > keyboard_gap.png
   ```

3. Forward Chrome/Edge remote DevTools socket from the phone:

   ```powershell
   adb shell cat /proc/net/unix | findstr devtools_remote
   # Example: @chrome_devtools_remote or @msedge_devtools_remote_<pid>
   adb forward tcp:9222 localabstract:<socket_name_without_@>
   ```

4. Open `http://127.0.0.1:9222/json` (or `edge://inspect` / `chrome://inspect`) to attach to the `ttyw` tab and run this diagnostic snippet in the Console (both with keyboard **closed** and **open**):

   ```js
   (() => {
     const ids = [
       "body",
       "#app-shell",
       ".m3-top-pill",
       "#terminal-wrapper",
       "#term",
       "#mobile-keys-root",
     ];
     const rects = Object.fromEntries(
       ids.map((sel) => {
         const el = document.querySelector(sel);
         if (!el) return [sel, null];
         const r = el.getBoundingClientRect();
         const cs = getComputedStyle(el);
         return [
           sel,
           {
             top: r.top,
             bottom: r.bottom,
             height: r.height,
             bg: cs.backgroundColor,
             padTop: cs.paddingTop,
             padBot: cs.paddingBottom,
           },
         ];
       }),
     );
     return {
       innerHeight: window.innerHeight,
       clientHeight: document.documentElement.clientHeight,
       scrollY: window.scrollY,
       vv: window.visualViewport
         ? {
             height: window.visualViewport.height,
             offsetTop: window.visualViewport.offsetTop,
             pageTop: window.visualViewport.pageTop,
             scale: window.visualViewport.scale,
           }
         : null,
       appShellClasses: document.getElementById("app-shell")?.className,
       rects,
     };
   })();
   ```

## Key Hypotheses to Check

1. **Confirm where the `#1d2026` gap lives:** Compare `body`, `#app-shell`, `.m3-top-pill`, `#terminal-wrapper`, and `#mobile-keys-root` `getBoundingClientRect()` values against `innerHeight` / `clientHeight` / `visualViewport.height`.
   - If `#app-shell` stops short of the URL bar, `body` (`#1d2026`) is exposed.
   - If `#app-shell` reaches the URL bar, check whether `#terminal-wrapper` or `.m3-extra-keys` has unexpected padding/height or if `top` / `bottom` of `.m3-top-pill` / `#mobile-keys-root` is shifted.
2. **Test `interactive-widget` modes on Mobile Edge / Android:**
   - Try `interactive-widget=resizes-visual` or `interactive-widget=overlays-content` with `navigator.virtualKeyboard.overlaysContent = true` + `env(keyboard-inset-height, 0px)` if `resizes-content` + Edge's bottom URL bar misreports `clientHeight` / `visualViewport.height`.
3. **Check browser cache / release embed:** Ensure `pixi run build` in `tools/ttyw` ran before `cargo build --release` and hard-refresh the phone tab so old cached `index.html`/CSS isn't served.
