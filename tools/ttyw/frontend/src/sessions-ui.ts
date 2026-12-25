import { showToast } from "./toast";

export interface SessionItem {
  id: string;
  name: string;
  cmd: string;
  cwd: string;
  status: "running" | "exited";
  exitCode: number | null;
  clients: number;
  cols: number;
  rows: number;
  createdAt: number;
  lastActiveAt: number;
}

export interface SessionsUICallbacks {
  onSelectSession: (id: string) => void;
  onCreateSession: (name?: string) => Promise<void>;
  onToggleSearch: () => void;
  onToggleMobileKeys: () => void;
  onOpenFiles?: () => void;
}

export class SessionsUI {
  private _pill: HTMLElement;
  private _pillDot: HTMLElement;
  private _pillName: HTMLElement;
  private _modal: HTMLElement | null = null;
  private _qrModal: HTMLElement | null = null;
  private _currentId: string | null = null;
  private _ephemeral = false;

  constructor(
    container: HTMLElement,
    private _callbacks: SessionsUICallbacks,
  ) {
    this._pill = document.createElement("div");
    this._pill.className = "m3-top-pill";
    this._pill.innerHTML = `
      <button type="button" class="m3-pill-main" data-act="sessions" title="Sessions (Ctrl+Shift+S)">
        <span class="m3-status-dot running"></span>
        <span class="m3-pill-label">shell</span>
      </button>
      <span class="m3-pill-actions">
        <button type="button" class="m3-pill-icon" data-act="find" title="Find (Ctrl+Shift+F)" aria-label="Find">
          <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>
        </button>
        <button type="button" class="m3-pill-icon" data-act="keys" title="Toggle extra keys" aria-label="Toggle extra keys">
          <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M20 5H4c-1.1 0-1.99.9-1.99 2L2 17c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2zm-9 3h2v2h-2V8zm0 3h2v2h-2v-2zM8 8h2v2H8V8zm0 3h2v2H8v-2zm-1 2H5v-2h2v2zm0-3H5V8h2v2zm9 7H8v-2h8v2zm0-4h-2v-2h2v2zm0-3h-2V8h2v2zm3 3h-2v-2h2v2zm0-3h-2V8h2v2z"/></svg>
        </button>
        <button type="button" class="m3-pill-icon" data-act="qr" title="Mobile QR hand-off" aria-label="Show QR code">
          <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M3 11h8V3H3v8zm2-6h4v4H5V5zm8-2v8h8V3h-8zm6 6h-4V5h4v4zM3 21h8v-8H3v8zm2-6h4v4H5v-4zm13-2h-2v3h-3v2h3v3h2v-3h3v-2h-3z"/></svg>
        </button>
        ${
          this._callbacks.onOpenFiles
            ? `<button type="button" class="m3-pill-icon" data-act="files" title="Files (Ctrl+Shift+E)" aria-label="Open Files">
                 <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M10 4H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2h-8l-2-2z"/></svg>
               </button>`
            : ""
        }
      </span>
    `;
    container.prepend(this._pill);

    this._pillDot = this._pill.querySelector(".m3-status-dot")!;
    this._pillName = this._pill.querySelector(".m3-pill-label")!;

    this._pill.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest("button");
      if (!btn) return;
      const act = btn.dataset.act;
      if (act === "sessions") void this.toggleModal();
      else if (act === "find") this._callbacks.onToggleSearch();
      else if (act === "keys") this._callbacks.onToggleMobileKeys();
      else if (act === "qr") void this.showQrModal();
      else if (act === "files") this._callbacks.onOpenFiles?.();
    });
  }

  setCurrentSession(
    id: string,
    name: string,
    status: "running" | "exited",
    ephemeral: boolean,
  ) {
    this._currentId = id;
    this._ephemeral = ephemeral;
    this._pillName.textContent = name;
    this._pillDot.className = `m3-status-dot ${status}`;
  }

  async toggleModal() {
    if (this._modal) {
      this.closeModal();
    } else {
      await this.openModal();
    }
  }

  closeModal() {
    this._modal?.remove();
    this._modal = null;
  }

  async openModal() {
    this.closeModal();
    const backdrop = document.createElement("div");
    backdrop.className = "m3-dialog-backdrop";
    backdrop.innerHTML = `
      <div class="m3-card m3-sessions-dialog" role="dialog" aria-modal="true" aria-label="Terminal sessions">
        <div class="m3-dialog-header">
          <h2 class="m3-title">Sessions</h2>
          <div class="m3-dialog-header-actions">
            ${this._ephemeral ? "" : '<button type="button" class="m3-btn m3-btn-tonal" data-act="new">+ New session</button>'}
            <button type="button" class="m3-icon-btn" data-act="close" aria-label="Close">
              <svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/></svg>
            </button>
          </div>
        </div>
        <div class="m3-session-list">
          <div class="m3-empty">Loading sessions…</div>
        </div>
      </div>
    `;

    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) this.closeModal();
    });
    backdrop.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest("button");
      if (!btn) return;
      const act = btn.dataset.act;
      if (act === "close") {
        this.closeModal();
      } else if (act === "new") {
        this.closeModal();
        void this._callbacks.onCreateSession();
      }
    });

    document.body.appendChild(backdrop);
    this._modal = backdrop;
    await this._refreshList();
  }

  private async _refreshList() {
    if (!this._modal) return;
    const listEl = this._modal.querySelector<HTMLElement>(".m3-session-list")!;
    try {
      const res = await fetch("/api/sessions", { credentials: "same-origin" });
      if (!res.ok) {
        listEl.innerHTML = `<div class="m3-empty">Failed to load sessions</div>`;
        return;
      }
      const data = (await res.json()) as {
        ephemeral: boolean;
        sessions: SessionItem[];
      };
      if (data.ephemeral) {
        listEl.innerHTML = `<div class="m3-empty">Running in ephemeral mode (--ephemeral). Persistent sessions are disabled.</div>`;
        return;
      }
      if (data.sessions.length === 0) {
        listEl.innerHTML = `<div class="m3-empty">No active sessions.</div>`;
        return;
      }

      listEl.innerHTML = "";
      for (const s of data.sessions) {
        const row = document.createElement("div");
        const isCurrent = s.id === this._currentId;
        row.className = `m3-session-row${isCurrent ? " current" : ""}`;
        const meta = `${s.cmd} · ${s.cols}×${s.rows} · ${s.clients} connected${
          s.status === "exited" ? ` · exited (${s.exitCode ?? "?"})` : ""
        }`;
        row.innerHTML = `
          <button type="button" class="m3-session-select" data-id="${escapeHtml(s.id)}">
            <span class="m3-status-dot ${s.status}"></span>
            <span class="m3-session-info">
              <span class="m3-session-name">${escapeHtml(s.name)}${isCurrent ? ' <span class="m3-badge">Current</span>' : ""}</span>
              <span class="m3-session-meta">${escapeHtml(meta)}</span>
            </span>
          </button>
          <div class="m3-session-actions">
            <button type="button" class="m3-icon-btn" data-row-act="qr" title="QR code" aria-label="QR code">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M3 11h8V3H3v8zm2-6h4v4H5V5zm8-2v8h8V3h-8zm6 6h-4V5h4v4zM3 21h8v-8H3v8zm2-6h4v4H5v-4zm13-2h-2v3h-3v2h3v3h2v-3h3v-2h-3z"/></svg>
            </button>
            <button type="button" class="m3-icon-btn" data-row-act="rename" title="Rename" aria-label="Rename">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a.996.996 0 0 0 0-1.41l-2.34-2.34a.996.996 0 0 0-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z"/></svg>
            </button>
            <button type="button" class="m3-icon-btn m3-danger-icon" data-row-act="kill" title="Kill session" aria-label="Kill session">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z"/></svg>
            </button>
          </div>
        `;

        row
          .querySelector(".m3-session-select")!
          .addEventListener("click", () => {
            this.closeModal();
            this._callbacks.onSelectSession(s.id);
          });

        row
          .querySelector('[data-row-act="qr"]')!
          .addEventListener("click", () => {
            void this.showQrModal(s.id);
          });

        row
          .querySelector('[data-row-act="rename"]')!
          .addEventListener("click", async () => {
            const next = window.prompt("Rename session:", s.name);
            if (!next || !next.trim()) return;
            const resp = await fetch(`/api/sessions/${s.id}`, {
              method: "PATCH",
              credentials: "same-origin",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ name: next.trim() }),
            });
            if (resp.ok) {
              if (s.id === this._currentId) {
                this._pillName.textContent = next.trim();
              }
              await this._refreshList();
            }
          });

        row
          .querySelector('[data-row-act="kill"]')!
          .addEventListener("click", async () => {
            if (
              s.status === "running" &&
              !window.confirm(`Kill running session "${s.name}"?`)
            ) {
              return;
            }
            const resp = await fetch(`/api/sessions/${s.id}`, {
              method: "DELETE",
              credentials: "same-origin",
            });
            if (resp.ok) {
              showToast(`Killed ${s.name}`, 1800);
              await this._refreshList();
            }
          });

        listEl.appendChild(row);
      }
    } catch {
      listEl.innerHTML = `<div class="m3-empty">Error loading sessions</div>`;
    }
  }

  async showQrModal(sessionId?: string) {
    this._qrModal?.remove();
    const targetId = sessionId ?? this._currentId;
    const qs = targetId ? `?session=${encodeURIComponent(targetId)}` : "";

    const backdrop = document.createElement("div");
    backdrop.className = "m3-dialog-backdrop";
    backdrop.innerHTML = `
      <div class="m3-card m3-qr-dialog" role="dialog" aria-modal="true" aria-label="Mobile QR access">
        <div class="m3-dialog-header">
          <h2 class="m3-title">Open on mobile</h2>
          <button type="button" class="m3-icon-btn" data-act="close" aria-label="Close">
            <svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/></svg>
          </button>
        </div>
        <div class="m3-qr-box">Loading QR…</div>
        <div class="m3-qr-url"></div>
      </div>
    `;

    backdrop.addEventListener("click", (e) => {
      if (
        e.target === backdrop ||
        (e.target as HTMLElement).closest('[data-act="close"]')
      ) {
        backdrop.remove();
        this._qrModal = null;
      }
    });

    document.body.appendChild(backdrop);
    this._qrModal = backdrop;

    const box = backdrop.querySelector<HTMLElement>(".m3-qr-box")!;
    const urlEl = backdrop.querySelector<HTMLElement>(".m3-qr-url")!;
    try {
      const res = await fetch(`/api/qr${qs}`, { credentials: "same-origin" });
      if (!res.ok) {
        box.textContent = "Failed to generate QR code";
        return;
      }
      const qrUrl = res.headers.get("X-QR-URL") ?? "";
      box.innerHTML = await res.text();
      urlEl.textContent = qrUrl;
    } catch {
      box.textContent = "Failed to load QR code";
    }
  }

  dispose() {
    this.closeModal();
    this._qrModal?.remove();
    this._pill.remove();
  }
}

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}
