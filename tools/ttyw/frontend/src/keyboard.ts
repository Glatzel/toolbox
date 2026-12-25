import type { Terminal } from "@xterm/xterm";
import { copyText, readClipboardText } from "./clipboard";
import { showToast } from "./toast";

const FONT_SIZE_KEY = "ttyw_font_size";
export const DEFAULT_FONT_SIZE = 14;
export const MIN_FONT_SIZE = 8;
export const MAX_FONT_SIZE = 30;

export interface KeyHandlerCallbacks {
  onToggleSearch: () => void;
  onToggleSessions: () => void;
  onFontSizeChange: (size: number) => void;
  onOpenFiles?: () => void;
}

export function clampFontSize(size: number): number {
  return Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, Math.round(size)));
}

export function loadSavedFontSize(): number {
  const raw = localStorage.getItem(FONT_SIZE_KEY);
  const parsed = raw ? Number.parseInt(raw, 10) : NaN;
  if (
    Number.isFinite(parsed) &&
    parsed >= MIN_FONT_SIZE &&
    parsed <= MAX_FONT_SIZE
  ) {
    return parsed;
  }
  return DEFAULT_FONT_SIZE;
}

export function saveFontSize(size: number) {
  localStorage.setItem(FONT_SIZE_KEY, String(size));
}

const BROWSER_HIJACKED_CTRL_KEYS = new Set([
  "r",
  "s",
  "p",
  "d",
  "u",
  "l",
  "k",
  "f",
  "g",
  "h",
  "j",
  "o",
]);

export function attachTerminalKeyHandler(
  term: Terminal,
  callbacks: KeyHandlerCallbacks,
) {
  const isMac = navigator.platform.toUpperCase().includes("MAC");

  term.attachCustomKeyEventHandler((ev: KeyboardEvent): boolean => {
    // Never interfere with IME composition (CJK input)
    if (ev.isComposing || ev.keyCode === 229) {
      return true;
    }

    if (ev.type !== "keydown") {
      return true;
    }

    const lowerKey = ev.key.toLowerCase();
    const hasPrimary = isMac ? ev.metaKey : ev.ctrlKey;

    // Smart Ctrl+C on non-Mac: copy if selection exists, otherwise SIGINT
    if (!isMac && ev.ctrlKey && !ev.shiftKey && !ev.altKey && !ev.metaKey) {
      if (lowerKey === "c" && term.hasSelection()) {
        const text = term.getSelection();
        void copyText(text).then((ok) => {
          if (ok) showToast("Copied to clipboard", 1400);
        });
        term.clearSelection();
        ev.preventDefault();
        return false;
      }
    }

    // Explicit Copy: Ctrl+Shift+C, Cmd+C (macOS), Ctrl+Insert
    if (
      (hasPrimary && ev.shiftKey && lowerKey === "c") ||
      (isMac && ev.metaKey && !ev.shiftKey && lowerKey === "c") ||
      (ev.ctrlKey && !ev.shiftKey && ev.key === "Insert")
    ) {
      if (term.hasSelection()) {
        const text = term.getSelection();
        void copyText(text).then((ok) => {
          if (ok) showToast("Copied to clipboard", 1400);
        });
        term.clearSelection();
      }
      ev.preventDefault();
      return false;
    }

    // Explicit Paste: Ctrl+Shift+V or Shift+Insert
    if (
      (hasPrimary && ev.shiftKey && lowerKey === "v") ||
      (ev.shiftKey && !ev.ctrlKey && ev.key === "Insert")
    ) {
      ev.preventDefault();
      void readClipboardText().then((text) => {
        if (text !== null) {
          if (text.length > 0) term.paste(text);
        } else {
          showToast("Use Ctrl+V to paste over HTTP", 2400);
        }
      });
      return false;
    }

    // Native browser paste via Ctrl+V / Cmd+V (works over LAN HTTP too)
    if (hasPrimary && !ev.shiftKey && !ev.altKey && lowerKey === "v") {
      // Do not preventDefault so browser fires native `paste` event into xterm's textarea
      return false;
    }

    // Find bar: Ctrl+Shift+F (or Cmd+F on Mac)
    if (
      (hasPrimary && ev.shiftKey && lowerKey === "f") ||
      (isMac && ev.metaKey && !ev.shiftKey && lowerKey === "f")
    ) {
      ev.preventDefault();
      callbacks.onToggleSearch();
      return false;
    }

    // Session switcher: Ctrl+Shift+S
    if (hasPrimary && ev.shiftKey && lowerKey === "s") {
      ev.preventDefault();
      callbacks.onToggleSessions();
      return false;
    }

    // File server switcher: Ctrl+Shift+E
    if (hasPrimary && ev.shiftKey && lowerKey === "e") {
      ev.preventDefault();
      callbacks.onOpenFiles?.();
      return false;
    }

    // Font zoom: Ctrl+= / Ctrl+- / Ctrl+0
    if (hasPrimary && !ev.altKey && !ev.shiftKey) {
      if (ev.key === "=" || ev.key === "+") {
        ev.preventDefault();
        const next = clampFontSize(
          (term.options.fontSize ?? DEFAULT_FONT_SIZE) + 1,
        );
        saveFontSize(next);
        callbacks.onFontSizeChange(next);
        return false;
      }
      if (ev.key === "-") {
        ev.preventDefault();
        const next = clampFontSize(
          (term.options.fontSize ?? DEFAULT_FONT_SIZE) - 1,
        );
        saveFontSize(next);
        callbacks.onFontSizeChange(next);
        return false;
      }
      if (ev.key === "0") {
        ev.preventDefault();
        saveFontSize(DEFAULT_FONT_SIZE);
        callbacks.onFontSizeChange(DEFAULT_FONT_SIZE);
        return false;
      }
    }

    // Scrollback navigation: Shift+PageUp / Shift+PageDown
    if (ev.shiftKey && !ev.ctrlKey && !ev.altKey && ev.key === "PageUp") {
      ev.preventDefault();
      term.scrollPages(-1);
      return false;
    }
    if (ev.shiftKey && !ev.ctrlKey && !ev.altKey && ev.key === "PageDown") {
      ev.preventDefault();
      term.scrollPages(1);
      return false;
    }

    // Prevent browser from hijacking common Ctrl+key terminal shortcuts
    if (
      ev.ctrlKey &&
      !ev.shiftKey &&
      !ev.altKey &&
      !ev.metaKey &&
      BROWSER_HIJACKED_CTRL_KEYS.has(lowerKey)
    ) {
      ev.preventDefault();
      return true;
    }

    // Prevent F1..F10 from triggering browser help/search/menu; leave F11/F12
    if (/^F([1-9]|10)$/.test(ev.key)) {
      ev.preventDefault();
      return true;
    }

    return true;
  });
}
