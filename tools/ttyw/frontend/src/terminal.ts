import { IDisposable, Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import type { SearchAddon } from "@xterm/addon-search";
import { ReconnectOverlayAddon } from "./addon/overlay";
import { FallbackClipboardProvider } from "./clipboard";
import {
  attachTerminalKeyHandler,
  clampFontSize,
  DEFAULT_FONT_SIZE,
  loadSavedFontSize,
  saveFontSize,
} from "./keyboard";
import { MobileKeysPanel } from "./mobile-keys";
import { MobileScrollController } from "./mobile-scroll";
import { SearchUI } from "./search-ui";
import { SessionsUI } from "./sessions-ui";
import { showToast } from "./toast";

const SESSION_STORAGE_KEY = "ttyw_session_id";
const encoder = new TextEncoder();

function isWebKitBrowser(): boolean {
  const ua = navigator.userAgent;
  const isSafari = /^((?!chrome|android).)*safari/i.test(ua);
  const isIOS =
    /iPad|iPhone|iPod/.test(ua) ||
    (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
  return isSafari || isIOS;
}

export class TerminalClient {
  term: Terminal;
  fitAddon: FitAddon;
  ws!: WebSocket;
  reconnectAttempts = 0;
  maxReconnectAttempts = 10;
  reconnectTimer: number | null = null;

  private _reconnectOverlay: ReconnectOverlayAddon;
  private _searchAddon: SearchAddon | null = null;
  private _searchUI: SearchUI;
  private _sessionsUI: SessionsUI;
  private _mobileKeys: MobileKeysPanel;
  private _mobileScroll: MobileScrollController;

  private _dataListenerDispose: IDisposable | null = null;
  private _binaryListenerDispose: IDisposable | null = null;
  private _titleListenerDispose: IDisposable | null = null;
  private _resizeObserver: ResizeObserver | null = null;
  private _resizeTimer: number | null = null;
  private _visibilityHandler: (() => void) | null = null;

  private _wsGeneration = 0;
  private _intentionalClose = false;
  private _exitedCleanly = false;
  private _sessionId: string | null = null;
  private _ephemeral = false;
  private _lastSizeKey = "";

  constructor(
    el: HTMLElement,
    wrapperEl: HTMLElement,
    appShellEl: HTMLElement,
    mobileKeysRoot: HTMLElement,
    onOpenFiles?: () => void,
  ) {
    this.term = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      cursorStyle: "block",
      cursorInactiveStyle: "none",
      fontSize: loadSavedFontSize(),
      fontFamily: "CaskaydiaMono Nerd Font,ui-monospace,monospace",
      fontWeight: "normal",
      ignoreBracketedPasteMode: false,
      theme: {
        background: "#1D2026",
        selectionBackground: "#33467C",
        black: "#15161E",
        red: "#F7768E",
        green: "#9ECE6A",
        yellow: "#E0AF68",
        blue: "#7AA2F7",
        magenta: "#BB9AF7",
        cyan: "#7DCFFF",
        white: "#A9B1D6",
        brightBlack: "#5F6A99",
        brightRed: "#F7768E",
        brightGreen: "#9ECE6A",
        brightYellow: "#E0AF68",
        brightBlue: "#7AA2F7",
        brightMagenta: "#BB9AF7",
        brightCyan: "#7DCFFF",
        brightWhite: "#C0CAF5",
      },
    });

    this.fitAddon = new FitAddon();
    this.term.loadAddon(this.fitAddon);

    this._reconnectOverlay = new ReconnectOverlayAddon();
    this.term.loadAddon(this._reconnectOverlay);
    this._reconnectOverlay.attachTo(wrapperEl);
    this._reconnectOverlay.setCallbacks({
      onReconnectNow: () => {
        if (this.reconnectTimer) {
          window.clearTimeout(this.reconnectTimer);
          this.reconnectTimer = null;
        }
        this.reconnectAttempts = 0;
        this.connect();
      },
      onNewSession: () => {
        void this.createAndSwitchSession();
      },
      onOpenSessions: () => {
        void this._sessionsUI.openModal();
      },
    });

    this.term.open(el);
    this.fitAddon.fit();

    this._titleListenerDispose = this.term.onTitleChange((title) => {
      document.title = title ? `${title} — ttyw` : "ttyw";
    });

    this._searchUI = new SearchUI(
      wrapperEl,
      this.term,
      () => this._searchAddon,
    );
    this._sessionsUI = new SessionsUI(appShellEl, {
      onSelectSession: (id) => this.switchSession(id),
      onCreateSession: (name) => this.createAndSwitchSession(name),
      onToggleSearch: () => this._searchUI.toggle(),
      onToggleMobileKeys: () => this._mobileKeys.toggleVisibility(),
      onOpenFiles,
    });
    this._mobileKeys = new MobileKeysPanel(
      mobileKeysRoot,
      appShellEl,
      this.term,
      {
        onSendInput: (data) => this._sendRawInput(data),
        onLayoutChange: () => this.scheduleResize(),
        onZoom: (delta) => this.stepFontSize(delta),
      },
    );
    this._mobileScroll = new MobileScrollController(
      wrapperEl,
      el,
      this.term,
      (size) => this.setFontSize(size, true),
    );

    attachTerminalKeyHandler(this.term, {
      onToggleSearch: () => this._searchUI.toggle(),
      onToggleSessions: () => void this._sessionsUI.toggleModal(),
      onFontSizeChange: (size) => this.setFontSize(size),
      onOpenFiles,
    });

    this._resizeObserver = new ResizeObserver(() => this.scheduleResize());
    this._resizeObserver.observe(wrapperEl);

    this._visibilityHandler = () => {
      if (!document.hidden) {
        this.term.refresh(0, this.term.rows - 1);
      }
    };
    document.addEventListener("visibilitychange", this._visibilityHandler);

    void this._loadHeavyAddons();
    this._sessionId = this._initialSessionId();
    this.connect();
  }

  private _initialSessionId(): string | null {
    const params = new URLSearchParams(window.location.search);
    const fromUrl = params.get("session");
    if (fromUrl) return fromUrl;
    return localStorage.getItem(SESSION_STORAGE_KEY);
  }

  private _persistSessionId(id: string | null, ephemeral: boolean) {
    this._sessionId = id;
    this._ephemeral = ephemeral;
    const url = new URL(window.location.href);
    if (id && !ephemeral) {
      localStorage.setItem(SESSION_STORAGE_KEY, id);
      url.searchParams.set("session", id);
    } else {
      localStorage.removeItem(SESSION_STORAGE_KEY);
      url.searchParams.delete("session");
    }
    window.history.replaceState(null, "", url.toString());
  }

  private async _loadHeavyAddons() {
    const useWebgl = !isWebKitBrowser();
    const [
      webglRes,
      imageRes,
      searchRes,
      clipboardRes,
      webLinksRes,
      unicodeRes,
    ] = await Promise.allSettled([
      useWebgl ? import("@xterm/addon-webgl") : Promise.resolve(null),
      import("@xterm/addon-image"),
      import("@xterm/addon-search"),
      import("@xterm/addon-clipboard"),
      import("@xterm/addon-web-links"),
      import("@xterm/addon-unicode11"),
    ]);

    if (webglRes.status === "fulfilled" && webglRes.value) {
      try {
        const webgl = new webglRes.value.WebglAddon();
        webgl.onContextLoss(() => webgl.dispose());
        this.term.loadAddon(webgl);
      } catch {
        // Fall back to default renderer when WebGL2 is unavailable
      }
    }

    if (clipboardRes.status === "fulfilled") {
      this.term.loadAddon(
        new clipboardRes.value.ClipboardAddon(
          undefined,
          new FallbackClipboardProvider(),
        ),
      );
    }

    if (searchRes.status === "fulfilled") {
      this._searchAddon = new searchRes.value.SearchAddon();
      this.term.loadAddon(this._searchAddon);
    }

    if (webLinksRes.status === "fulfilled") {
      this.term.loadAddon(new webLinksRes.value.WebLinksAddon());
    }

    if (unicodeRes.status === "fulfilled") {
      this.term.loadAddon(new unicodeRes.value.Unicode11Addon());
      this.term.unicode.activeVersion = "11";
    }

    if (imageRes.status === "fulfilled") {
      this.term.loadAddon(
        new imageRes.value.ImageAddon({
          enableSizeReports: true,
          pixelLimit: 16777216,
          sixelSupport: true,
          sixelScrolling: true,
          sixelPaletteLimit: 4096,
          sixelSizeLimit: 25000000,
          storageLimit: 128,
          showPlaceholder: true,
          iipSupport: true,
          iipSizeLimit: 20000000,
        }),
      );
    }
  }

  private _sendRawInput(data: string) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(encoder.encode(data));
    }
  }

  private _sendBinary(data: string) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      const buf = new Uint8Array(data.length);
      for (let i = 0; i < data.length; i++) {
        buf[i] = data.charCodeAt(i) & 0xff;
      }
      this.ws.send(buf);
    }
  }

  async createAndSwitchSession(name?: string) {
    try {
      const res = await fetch("/api/sessions", {
        method: "POST",
        credentials: "same-origin",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name }),
      });
      if (!res.ok) {
        const err = (await res.json().catch(() => ({}))) as { error?: string };
        showToast(err.error ?? "Could not create session");
        return;
      }
      const created = (await res.json()) as { id: string; name: string };
      showToast(`Created ${created.name}`, 1600);
      this.switchSession(created.id);
    } catch {
      showToast("Failed to create session");
    }
  }

  switchSession(id: string) {
    this._persistSessionId(id, false);
    this.term.reset();
    this._lastSizeKey = "";
    this._reconnectOverlay.hide();
    this.reconnectAttempts = 0;
    this.connect();
  }

  connect() {
    if (this.reconnectTimer) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.ws && this.ws.readyState <= WebSocket.OPEN) {
      this._intentionalClose = true;
      this.ws.close();
    }

    this._intentionalClose = false;
    this._exitedCleanly = false;
    const generation = ++this._wsGeneration;
    const protocol = location.protocol === "https:" ? "wss" : "ws";
    const qs = this._sessionId
      ? `?session=${encodeURIComponent(this._sessionId)}`
      : "";
    const url = `${protocol}://${location.host}/ws${qs}`;

    this.ws = new WebSocket(url);
    this.ws.binaryType = "arraybuffer";

    this.ws.onopen = () => {
      if (generation !== this._wsGeneration) return;
      this._reconnectOverlay.hide();
      this.reconnectAttempts = 0;

      this._dataListenerDispose?.dispose();
      this._dataListenerDispose = this.term.onData((data) => {
        const transformed = this._mobileKeys.transformInput(data);
        this._sendRawInput(transformed);
      });

      this._binaryListenerDispose?.dispose();
      this._binaryListenerDispose = this.term.onBinary((data) => {
        this._sendBinary(data);
      });

      this._lastSizeKey = "";
      this.resize(true);
    };

    this.ws.onmessage = (event) => {
      if (generation !== this._wsGeneration) return;
      if (typeof event.data === "string") {
        this.handleMessage(event.data);
      } else {
        const bytes = new Uint8Array(event.data as ArrayBuffer);
        this.term.write(bytes, () => {
          if (
            generation === this._wsGeneration &&
            this.ws.readyState === WebSocket.OPEN
          ) {
            this.ws.send(
              JSON.stringify({ kind: "ack", bytes: bytes.byteLength }),
            );
          }
        });
      }
    };

    this.ws.onclose = (ev) => {
      if (generation !== this._wsGeneration || this._intentionalClose) return;
      if (ev.code === 4404 && this._sessionId) {
        // Stale session ID — clear it and attach/create a fresh session
        this._persistSessionId(null, false);
        this.term.reset();
        this.connect();
        return;
      }
      if (this._exitedCleanly) {
        return;
      }
      this.scheduleReconnect();
    };

    this.ws.onerror = () => {
      if (generation !== this._wsGeneration) return;
      this.ws.close();
    };
  }

  scheduleReconnect() {
    if (this.reconnectTimer) return;

    if (this.reconnectAttempts >= this.maxReconnectAttempts) {
      this._reconnectOverlay.show(
        this.maxReconnectAttempts + 1,
        this.maxReconnectAttempts,
        0,
      );
      return;
    }

    const delay = Math.min(1000 * 2 ** this.reconnectAttempts, 10000);
    this._reconnectOverlay.show(
      this.reconnectAttempts + 1,
      this.maxReconnectAttempts,
      delay,
    );

    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      this.reconnectAttempts++;
      this.connect();
    }, delay);
  }

  handleMessage(raw: string) {
    try {
      const msg = JSON.parse(raw) as {
        kind: string;
        id?: string;
        name?: string;
        ephemeral?: boolean;
        status?: "running" | "exited";
        code?: number | null;
        message?: string;
        config?: Record<string, unknown>;
      };
      switch (msg.kind) {
        case "session":
          if (msg.id) {
            this._persistSessionId(msg.id, Boolean(msg.ephemeral));
            this._sessionsUI.setCurrentSession(
              msg.id,
              msg.name ?? "shell",
              msg.status ?? "running",
              Boolean(msg.ephemeral),
            );
          }
          break;
        case "exit":
          this._exitedCleanly = true;
          this._sessionsUI.setCurrentSession(
            this._sessionId ?? "",
            "exited",
            "exited",
            this._ephemeral,
          );
          this._reconnectOverlay.showExited(msg.code ?? null);
          break;
        case "error":
          showToast(msg.message ?? "Server error");
          break;
        case "pong":
          break;
        case "config":
          if (msg.config) {
            this.term.options = { ...this.term.options, ...msg.config };
          }
          break;
        default:
          break;
      }
    } catch {
      this.term.write(raw);
    }
  }

  setFontSize(size: number, announce = false) {
    const clamped = clampFontSize(size);
    const current = this.term.options.fontSize ?? DEFAULT_FONT_SIZE;
    if (clamped === current) {
      if (announce) showToast(`Font ${clamped}px`, 900);
      return;
    }
    saveFontSize(clamped);
    this.term.options.fontSize = clamped;
    this.scheduleResize();
    if (announce) showToast(`Font ${clamped}px`, 900);
  }

  stepFontSize(delta: number) {
    const current = this.term.options.fontSize ?? DEFAULT_FONT_SIZE;
    this.setFontSize(current + delta, true);
  }

  scheduleResize() {
    if (this._resizeTimer !== null) {
      window.clearTimeout(this._resizeTimer);
    }
    this._resizeTimer = window.setTimeout(() => {
      this._resizeTimer = null;
      this.resize(false);
    }, 50);
  }

  resize(force = false) {
    this.fitAddon.fit();
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      return;
    }
    const screenEl = this.term.element?.querySelector(
      ".xterm-screen",
    ) as HTMLElement | null;
    const rect = screenEl?.getBoundingClientRect();
    const pixelWidth = rect ? Math.round(rect.width * devicePixelRatio) : 0;
    const pixelHeight = rect ? Math.round(rect.height * devicePixelRatio) : 0;
    const key = `${this.term.cols}x${this.term.rows}:${pixelWidth}x${pixelHeight}`;
    if (!force && key === this._lastSizeKey) {
      return;
    }
    this._lastSizeKey = key;
    this.ws.send(
      JSON.stringify({
        kind: "resize",
        cols: this.term.cols,
        rows: this.term.rows,
        pixelWidth,
        pixelHeight,
      }),
    );
  }

  destroy() {
    this._wsGeneration++;
    this._intentionalClose = true;
    if (this.reconnectTimer) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this._resizeTimer !== null) {
      window.clearTimeout(this._resizeTimer);
      this._resizeTimer = null;
    }
    this._dataListenerDispose?.dispose();
    this._binaryListenerDispose?.dispose();
    this._titleListenerDispose?.dispose();
    this._resizeObserver?.disconnect();
    if (this._visibilityHandler) {
      document.removeEventListener("visibilitychange", this._visibilityHandler);
      this._visibilityHandler = null;
    }
    this._mobileKeys.dispose();
    this._mobileScroll.dispose();
    this._searchUI.dispose();
    this._sessionsUI.dispose();
    this.ws?.close();
    this.term.dispose();
  }
}
