import type { Terminal } from "@xterm/xterm";
import { copyText, readClipboardText } from "./clipboard";
import { showToast } from "./toast";

type ModState = "off" | "latched" | "locked";

export interface MobileKeysCallbacks {
  onSendInput: (data: string) => void;
  onLayoutChange: () => void;
  onZoom: (delta: number) => void;
}

const REPEATABLE_KEYS = new Set([
  "ARROW_UP",
  "ARROW_DOWN",
  "ARROW_LEFT",
  "ARROW_RIGHT",
  "PGUP",
  "PGDN",
]);

export class MobileKeysPanel {
  private _root: HTMLElement;
  private _visible: boolean;
  private _collapsed = false;
  private _fnVisible = false;
  private _ctrl: ModState = "off";
  private _alt: ModState = "off";
  private _lastCtrlTap = 0;
  private _lastAltTap = 0;

  private _repeatDelayTimer: number | null = null;
  private _repeatIntervalTimer: number | null = null;
  private _viewportHandler: (() => void) | null = null;
  private _orientationHandler: (() => void) | null = null;
  private _focusHandler: (() => void) | null = null;
  private _focusTimers: number[] = [];
  private _maxLayoutHeight = 0;

  constructor(
    root: HTMLElement,
    private _appShell: HTMLElement,
    private _term: Terminal,
    private _callbacks: MobileKeysCallbacks,
  ) {
    this._root = root;
    const isTouch =
      window.matchMedia("(pointer: coarse)").matches ||
      window.innerWidth <= 768;
    const saved = localStorage.getItem("ttyw_mobile_keys");
    this._visible = saved !== null ? saved === "1" : isTouch;

    this._render();
    this._setupVisualViewport();
    this._syncVisibility();
  }

  get isVisible(): boolean {
    return this._visible;
  }

  toggleVisibility() {
    this._visible = !this._visible;
    localStorage.setItem("ttyw_mobile_keys", this._visible ? "1" : "0");
    this._syncVisibility();
    this._callbacks.onLayoutChange();
    this._term.focus();
  }

  private _syncVisibility() {
    this._root.hidden = !this._visible;
    this._root.classList.toggle("collapsed", this._collapsed);
  }

  private _setupVisualViewport() {
    const vv = window.visualViewport;
    const getLayoutHeight = () =>
      document.documentElement.clientHeight || window.innerHeight;
    this._maxLayoutHeight = getLayoutHeight();

    const update = () => {
      if (window.scrollY !== 0 || window.scrollX !== 0) {
        window.scrollTo(0, 0);
      }

      const layoutH = getLayoutHeight();
      this._maxLayoutHeight = Math.max(this._maxLayoutHeight, layoutH);

      // iOS Safari ignores interactive-widget=resizes-content, so visualViewport
      // shrinks while layoutH stays full-screen. Android Chrome/Edge shrink layoutH
      // directly, where inline top/height would conflict with dynamic URL bars.
      const overlayKeyboard = Boolean(vv && layoutH - vv.height > 120);

      if (overlayKeyboard && vv) {
        this._appShell.style.top = `${Math.max(0, vv.offsetTop)}px`;
        this._appShell.style.bottom = "auto";
        this._appShell.style.height = `${vv.height}px`;
        this._appShell.style.transform = "";
      } else {
        this._appShell.style.top = "";
        this._appShell.style.bottom = "";
        this._appShell.style.height = "";
        this._appShell.style.transform = "";
      }

      const keyboardOpen =
        overlayKeyboard || this._maxLayoutHeight - layoutH > 120;
      this._appShell.classList.toggle("keyboard-open", keyboardOpen);

      this._callbacks.onLayoutChange();
    };

    const scheduleDelayedUpdates = () => {
      update();
      for (const id of this._focusTimers) window.clearTimeout(id);
      this._focusTimers = [
        window.setTimeout(update, 120),
        window.setTimeout(update, 320),
      ];
    };

    const onOrientationChange = () => {
      this._maxLayoutHeight = getLayoutHeight();
      scheduleDelayedUpdates();
    };

    this._viewportHandler = update;
    this._orientationHandler = onOrientationChange;
    this._focusHandler = scheduleDelayedUpdates;

    if (vv) {
      vv.addEventListener("resize", update);
      vv.addEventListener("scroll", update);
    }
    window.addEventListener("resize", update);
    window.addEventListener("orientationchange", onOrientationChange);
    this._appShell.addEventListener("focusin", scheduleDelayedUpdates);
    this._appShell.addEventListener("focusout", scheduleDelayedUpdates);

    update();
  }

  /** Combine latched/locked CTRL or ALT with soft-keyboard single-char input. */
  transformInput(data: string): string {
    if (this._ctrl === "off" && this._alt === "off") {
      return data;
    }
    if (data.length !== 1) {
      return data;
    }

    let out = data;
    if (this._ctrl !== "off") {
      const code = toCtrlChar(out);
      if (code !== null) out = code;
      if (this._ctrl === "latched") this._ctrl = "off";
    }
    if (this._alt !== "off") {
      out = `\x1b${out}`;
      if (this._alt === "latched") this._alt = "off";
    }
    this._updateModifierUI();
    return out;
  }

  private _consumeModifiers(): { ctrl: boolean; alt: boolean } {
    const ctrl = this._ctrl !== "off";
    const alt = this._alt !== "off";
    if (this._ctrl === "latched") this._ctrl = "off";
    if (this._alt === "latched") this._alt = "off";
    if (ctrl || alt) this._updateModifierUI();
    return { ctrl, alt };
  }

  private _updateModifierUI() {
    const ctrlBtn =
      this._root.querySelector<HTMLButtonElement>('[data-key="CTRL"]');
    const altBtn =
      this._root.querySelector<HTMLButtonElement>('[data-key="ALT"]');
    if (ctrlBtn) {
      ctrlBtn.dataset.mod = this._ctrl;
    }
    if (altBtn) {
      altBtn.dataset.mod = this._alt;
    }
  }

  private _toggleModifier(which: "CTRL" | "ALT") {
    const now = Date.now();
    if (which === "CTRL") {
      const isDouble = now - this._lastCtrlTap < 350;
      this._lastCtrlTap = now;
      if (this._ctrl === "off") this._ctrl = "latched";
      else if (this._ctrl === "latched")
        this._ctrl = isDouble ? "locked" : "off";
      else this._ctrl = "off";
    } else {
      const isDouble = now - this._lastAltTap < 350;
      this._lastAltTap = now;
      if (this._alt === "off") this._alt = "latched";
      else if (this._alt === "latched") this._alt = isDouble ? "locked" : "off";
      else this._alt = "off";
    }
    this._updateModifierUI();
  }

  private _sendKey(key: string) {
    const { ctrl, alt } = this._consumeModifiers();
    const seq = resolveSpecialKey(key, ctrl, alt);
    if (seq !== null) {
      this._callbacks.onSendInput(seq);
    }
  }

  private _stopRepeat() {
    if (this._repeatDelayTimer !== null) {
      window.clearTimeout(this._repeatDelayTimer);
      this._repeatDelayTimer = null;
    }
    if (this._repeatIntervalTimer !== null) {
      window.clearInterval(this._repeatIntervalTimer);
      this._repeatIntervalTimer = null;
    }
  }

  private _render() {
    this._root.className = "m3-extra-keys";
    this._root.innerHTML = `
      <div class="m3-ek-util">
        <button type="button" class="m3-ek-chip" data-act="copy">Copy</button>
        <button type="button" class="m3-ek-chip" data-act="paste">Paste</button>
        <button type="button" class="m3-ek-chip" data-act="fn">Fn</button>
        <button type="button" class="m3-ek-chip" data-act="zoom-out" aria-label="Zoom out">A−</button>
        <button type="button" class="m3-ek-chip" data-act="zoom-in" aria-label="Zoom in">A+</button>
        <button type="button" class="m3-ek-chip m3-ek-spacer" data-act="collapse" aria-label="Collapse keys">Hide</button>
      </div>
      <div class="m3-ek-rows">
        <div class="m3-ek-row m3-ek-fn-row" hidden>
          ${Array.from({ length: 12 }, (_, i) => `<button type="button" class="m3-ek-btn" data-key="F${i + 1}">F${i + 1}</button>`).join("")}
        </div>
        <div class="m3-ek-row">
          <button type="button" class="m3-ek-btn" data-key="ESC">ESC</button>
          <button type="button" class="m3-ek-btn" data-key="TAB">TAB</button>
          <button type="button" class="m3-ek-btn m3-ek-mod" data-key="CTRL" data-mod="off">CTRL</button>
          <button type="button" class="m3-ek-btn m3-ek-mod" data-key="ALT" data-mod="off">ALT</button>
          <button type="button" class="m3-ek-btn" data-key="HOME">HOME</button>
          <button type="button" class="m3-ek-btn" data-key="ARROW_UP">▲</button>
          <button type="button" class="m3-ek-btn" data-key="END">END</button>
          <button type="button" class="m3-ek-btn" data-key="PGUP">PGU</button>
        </div>
        <div class="m3-ek-row">
          <button type="button" class="m3-ek-btn" data-key="|">|</button>
          <button type="button" class="m3-ek-btn" data-key="/">/</button>
          <button type="button" class="m3-ek-btn" data-key="-">-</button>
          <button type="button" class="m3-ek-btn" data-key="~">~</button>
          <button type="button" class="m3-ek-btn" data-key="ARROW_LEFT">◀</button>
          <button type="button" class="m3-ek-btn" data-key="ARROW_DOWN">▼</button>
          <button type="button" class="m3-ek-btn" data-key="ARROW_RIGHT">▶</button>
          <button type="button" class="m3-ek-btn" data-key="PGDN">PGD</button>
        </div>
      </div>
    `;

    this._root.addEventListener("pointerdown", (e) => {
      const btn = (e.target as HTMLElement).closest("button");
      if (!btn) return;
      // Keep focus on xterm's hidden textarea so the mobile keyboard stays open
      e.preventDefault();

      const act = btn.dataset.act;
      if (act) {
        this._handleAction(act, btn);
        return;
      }

      const key = btn.dataset.key;
      if (!key) return;
      if (key === "CTRL" || key === "ALT") {
        this._toggleModifier(key);
        return;
      }

      this._sendKey(key);
      if (REPEATABLE_KEYS.has(key)) {
        this._stopRepeat();
        this._repeatDelayTimer = window.setTimeout(() => {
          this._repeatIntervalTimer = window.setInterval(() => {
            this._sendKey(key);
          }, 60);
        }, 350);
      }
    });

    const stop = () => this._stopRepeat();
    this._root.addEventListener("pointerup", stop);
    this._root.addEventListener("pointercancel", stop);
    this._root.addEventListener("pointerleave", stop);
  }

  private _handleAction(act: string, btn: HTMLButtonElement) {
    switch (act) {
      case "copy": {
        if (!this._term.hasSelection()) {
          showToast("Select text first to copy", 1800);
          return;
        }
        const text = this._term.getSelection();
        void copyText(text).then((ok) => {
          showToast(ok ? "Copied to clipboard" : "Copy failed", 1600);
        });
        this._term.clearSelection();
        break;
      }
      case "paste": {
        void readClipboardText().then((text) => {
          if (text !== null) {
            if (text.length > 0) this._term.paste(text);
          } else {
            const manual = window.prompt("Paste text to send to terminal:");
            if (manual) this._term.paste(manual);
          }
        });
        break;
      }
      case "fn": {
        this._fnVisible = !this._fnVisible;
        btn.classList.toggle("active", this._fnVisible);
        const fnRow = this._root.querySelector<HTMLElement>(".m3-ek-fn-row");
        if (fnRow) fnRow.hidden = !this._fnVisible;
        this._callbacks.onLayoutChange();
        break;
      }
      case "zoom-out":
        this._callbacks.onZoom(-1);
        break;
      case "zoom-in":
        this._callbacks.onZoom(1);
        break;
      case "collapse": {
        this._collapsed = !this._collapsed;
        btn.textContent = this._collapsed ? "Keys" : "Hide";
        const rows = this._root.querySelector<HTMLElement>(".m3-ek-rows");
        if (rows) rows.hidden = this._collapsed;
        this._syncVisibility();
        this._callbacks.onLayoutChange();
        break;
      }
    }
  }

  dispose() {
    this._stopRepeat();
    for (const id of this._focusTimers) window.clearTimeout(id);
    this._focusTimers = [];
    if (this._viewportHandler) {
      window.visualViewport?.removeEventListener(
        "resize",
        this._viewportHandler,
      );
      window.visualViewport?.removeEventListener(
        "scroll",
        this._viewportHandler,
      );
      window.removeEventListener("resize", this._viewportHandler);
    }
    if (this._orientationHandler) {
      window.removeEventListener("orientationchange", this._orientationHandler);
    }
    if (this._focusHandler) {
      this._appShell.removeEventListener("focusin", this._focusHandler);
      this._appShell.removeEventListener("focusout", this._focusHandler);
    }
  }
}

function toCtrlChar(ch: string): string | null {
  const upper = ch.toUpperCase();
  const code = upper.charCodeAt(0);
  if (code >= 64 && code <= 95) {
    return String.fromCharCode(code - 64);
  }
  if (ch === " ") return "\x00";
  if (ch === "?") return "\x7f";
  return null;
}

function modifierParam(ctrl: boolean, alt: boolean): number {
  return 1 + (alt ? 2 : 0) + (ctrl ? 4 : 0);
}

function resolveSpecialKey(
  key: string,
  ctrl: boolean,
  alt: boolean,
): string | null {
  const mod = modifierParam(ctrl, alt);
  switch (key) {
    case "ESC":
      return "\x1b";
    case "TAB":
      return alt ? "\x1b\t" : "\t";
    case "ARROW_UP":
      return mod > 1 ? `\x1b[1;${mod}A` : "\x1b[A";
    case "ARROW_DOWN":
      return mod > 1 ? `\x1b[1;${mod}B` : "\x1b[B";
    case "ARROW_RIGHT":
      return mod > 1 ? `\x1b[1;${mod}C` : "\x1b[C";
    case "ARROW_LEFT":
      return mod > 1 ? `\x1b[1;${mod}D` : "\x1b[D";
    case "HOME":
      return mod > 1 ? `\x1b[1;${mod}H` : "\x1b[H";
    case "END":
      return mod > 1 ? `\x1b[1;${mod}F` : "\x1b[F";
    case "PGUP":
      return mod > 1 ? `\x1b[5;${mod}~` : "\x1b[5~";
    case "PGDN":
      return mod > 1 ? `\x1b[6;${mod}~` : "\x1b[6~";
    case "F1":
      return mod > 1 ? `\x1b[1;${mod}P` : "\x1bOP";
    case "F2":
      return mod > 1 ? `\x1b[1;${mod}Q` : "\x1bOQ";
    case "F3":
      return mod > 1 ? `\x1b[1;${mod}R` : "\x1bOR";
    case "F4":
      return mod > 1 ? `\x1b[1;${mod}S` : "\x1bOS";
    case "F5":
      return mod > 1 ? `\x1b[15;${mod}~` : "\x1b[15~";
    case "F6":
      return mod > 1 ? `\x1b[17;${mod}~` : "\x1b[17~";
    case "F7":
      return mod > 1 ? `\x1b[18;${mod}~` : "\x1b[18~";
    case "F8":
      return mod > 1 ? `\x1b[19;${mod}~` : "\x1b[19~";
    case "F9":
      return mod > 1 ? `\x1b[20;${mod}~` : "\x1b[20~";
    case "F10":
      return mod > 1 ? `\x1b[21;${mod}~` : "\x1b[21~";
    case "F11":
      return mod > 1 ? `\x1b[23;${mod}~` : "\x1b[23~";
    case "F12":
      return mod > 1 ? `\x1b[24;${mod}~` : "\x1b[24~";
    default: {
      let out = key;
      if (ctrl) {
        const c = toCtrlChar(out);
        if (c !== null) out = c;
      }
      if (alt) {
        out = `\x1b${out}`;
      }
      return out;
    }
  }
}
