import { Terminal } from "@xterm/xterm";

export interface OverlayCallbacks {
  onReconnectNow?: () => void;
  onNewSession?: () => void;
  onOpenSessions?: () => void;
}

export class ReconnectOverlayAddon {
  private _overlay: HTMLElement | null = null;
  private _dotsInterval: number | null = null;
  private _callbacks: OverlayCallbacks = {};

  setCallbacks(callbacks: OverlayCallbacks) {
    this._callbacks = callbacks;
  }

  activate(_terminal: Terminal) {}

  dispose() {
    this.hide();
    this._overlay?.remove();
    this._overlay = null;
  }

  show(attempt: number, maxAttempts: number, delayMs: number) {
    const el = this._ensureOverlay();
    const titleEl = el.querySelector<HTMLElement>(".rco-title")!;
    const attemptEl = el.querySelector<HTMLElement>(".rco-attempt")!;
    const barTrack = el.querySelector<HTMLElement>(".rco-bar-track")!;
    const barFill = el.querySelector<HTMLElement>(".rco-bar-fill")!;
    const timerEl = el.querySelector<HTMLElement>(".rco-timer")!;
    const iconEl = el.querySelector<HTMLElement>(".rco-icon")!;
    const actionsEl = el.querySelector<HTMLElement>(".rco-actions")!;

    iconEl.hidden = false;
    barTrack.hidden = false;
    titleEl.textContent = "Connection lost";

    const exhausted = attempt > maxAttempts;
    if (exhausted) {
      if (this._dotsInterval) {
        clearInterval(this._dotsInterval);
        this._dotsInterval = null;
      }
      timerEl.textContent = "Unable to reach the server";
      attemptEl.textContent = `Tried ${maxAttempts} times`;
      barFill.style.transition = "none";
      barFill.style.width = "0%";
      actionsEl.innerHTML = `<button type="button" class="m3-btn m3-btn-filled" data-rco="reconnect">Reconnect now</button>`;
    } else {
      attemptEl.textContent = `Attempt ${attempt} of ${maxAttempts}`;
      actionsEl.innerHTML = `<button type="button" class="m3-btn m3-btn-tonal" data-rco="reconnect">Retry now</button>`;

      barFill.style.transition = "none";
      barFill.style.width = "0%";
      barFill.getBoundingClientRect();
      barFill.style.transition = `width ${delayMs}ms linear`;
      barFill.style.width = "100%";

      let remaining = Math.ceil(delayMs / 1000);
      timerEl.textContent = `Reconnecting in ${remaining}s…`;
      if (this._dotsInterval) clearInterval(this._dotsInterval);
      this._dotsInterval = window.setInterval(() => {
        remaining = Math.max(0, remaining - 1);
        timerEl.textContent = `Reconnecting in ${remaining}s…`;
      }, 1000);
    }

    el.classList.remove("rco-hidden");
  }

  showExited(code: number | null) {
    if (this._dotsInterval) {
      clearInterval(this._dotsInterval);
      this._dotsInterval = null;
    }
    const el = this._ensureOverlay();
    const titleEl = el.querySelector<HTMLElement>(".rco-title")!;
    const attemptEl = el.querySelector<HTMLElement>(".rco-attempt")!;
    const barTrack = el.querySelector<HTMLElement>(".rco-bar-track")!;
    const timerEl = el.querySelector<HTMLElement>(".rco-timer")!;
    const iconEl = el.querySelector<HTMLElement>(".rco-icon")!;
    const actionsEl = el.querySelector<HTMLElement>(".rco-actions")!;

    iconEl.hidden = true;
    barTrack.hidden = true;
    titleEl.textContent = "Session ended";
    timerEl.textContent =
      code === null ? "Process exited" : `Process exited with code ${code}`;
    attemptEl.textContent = "";
    actionsEl.innerHTML = `
      <button type="button" class="m3-btn m3-btn-tonal" data-rco="sessions">Sessions</button>
      <button type="button" class="m3-btn m3-btn-filled" data-rco="new">New session</button>
    `;
    el.classList.remove("rco-hidden");
  }

  hide() {
    if (this._dotsInterval) {
      clearInterval(this._dotsInterval);
      this._dotsInterval = null;
    }
    if (this._overlay) {
      this._overlay.classList.add("rco-hidden");
    }
  }

  attachTo(container: HTMLElement) {
    const el = this._ensureOverlay();
    if (el.parentElement !== container) {
      container.style.position ||= "relative";
      container.appendChild(el);
    }
  }

  private _ensureOverlay(): HTMLElement {
    if (!this._overlay) {
      this._overlay = this._createOverlay();
    }
    return this._overlay;
  }

  private _createOverlay(): HTMLElement {
    const backdrop = document.createElement("div");
    backdrop.className = "rco-backdrop rco-hidden";
    backdrop.innerHTML = `
      <div class="m3-card rco-box">
        <div class="rco-icon"></div>
        <div class="rco-title">Connection lost</div>
        <div class="rco-timer">Reconnecting…</div>
        <div class="rco-attempt"></div>
        <div class="rco-bar-track">
          <div class="rco-bar-fill"></div>
        </div>
        <div class="rco-actions"></div>
      </div>
    `;

    backdrop.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest<HTMLButtonElement>(
        "button[data-rco]",
      );
      if (!btn) return;
      const act = btn.dataset.rco;
      if (act === "reconnect") this._callbacks.onReconnectNow?.();
      else if (act === "new") this._callbacks.onNewSession?.();
      else if (act === "sessions") this._callbacks.onOpenSessions?.();
    });

    document.body.appendChild(backdrop);
    return backdrop;
  }
}
