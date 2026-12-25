import { copyText } from "./clipboard";
import {
  copyPath,
  createDirectory,
  deleteBatch,
  deletePath,
  downloadFileUrl,
  downloadSelectedZip,
  encodeFilePath,
  fetchFileHash,
  fetchTextContent,
  FileEntry,
  listDirectory,
  movePath,
  rawFileUrl,
  saveTextContent,
  searchFiles,
  uploadFileResumable,
  zipDirectoryUrl,
} from "./files-api";
import { showToast } from "./toast";

export type FilesThemeMode = "auto" | "light" | "dark";

const THEME_STORAGE_KEY = "ttyw_files_theme";
const SHOW_HIDDEN_KEY = "ttyw_files_show_hidden";

export interface FilesUICallbacks {
  onSwitchToTerminal: () => void;
  onNavigate?: (relPath: string) => void;
  onThemeChange?: (effective: "light" | "dark") => void;
}

interface UploadTask {
  id: number;
  relPath: string;
  file: File;
  loaded: number;
  total: number;
  status: "uploading" | "done" | "error" | "canceled";
  error?: string;
  controller: AbortController;
}

type SortField = "name" | "size" | "mtime";

export class FilesUI {
  private _root: HTMLElement;
  private _callbacks: FilesUICallbacks;
  private _currentPath = "";
  private _readonly = false;
  private _entries: FileEntry[] = [];
  private _searchQuery = "";
  private _searchTruncated = false;
  private _sortField: SortField = "name";
  private _sortAsc = true;
  private _showHidden = localStorage.getItem(SHOW_HIDDEN_KEY) !== "false";
  private _themeMode: FilesThemeMode = loadSavedTheme();
  private _selected = new Set<string>();
  private _uploads: UploadTask[] = [];
  private _nextUploadId = 1;
  private _searchTimer: number | null = null;
  private _dragCounter = 0;

  private _breadcrumbsEl!: HTMLElement;
  private _roBadgeEl!: HTMLElement;
  private _searchInputEl!: HTMLInputElement;
  private _searchClearEl!: HTMLButtonElement;
  private _hiddenBtnEl!: HTMLButtonElement;
  private _themeBtnEl!: HTMLButtonElement;
  private _zipDirLinkEl!: HTMLAnchorElement;
  private _writeBtns: HTMLElement[] = [];
  private _batchBarEl!: HTMLElement;
  private _batchCountEl!: HTMLElement;
  private _mainEl!: HTMLElement;
  private _dropOverlayEl!: HTMLElement;
  private _uploadDrawerEl!: HTMLElement;
  private _uploadListEl!: HTMLElement;
  private _fileInputEl!: HTMLInputElement;
  private _folderInputEl!: HTMLInputElement;
  private _modalEl: HTMLElement | null = null;
  private _qrModalEl: HTMLElement | null = null;

  constructor(
    root: HTMLElement,
    readonly: boolean,
    callbacks: FilesUICallbacks,
  ) {
    this._root = root;
    this._readonly = readonly;
    this._callbacks = callbacks;
    this._buildShell();
    this.setThemeMode(this._themeMode);
  }

  effectiveTheme(): "light" | "dark" {
    if (this._themeMode === "light") return "light";
    if (this._themeMode === "dark") return "dark";
    return window.matchMedia("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  }

  setThemeMode(mode: FilesThemeMode) {
    this._themeMode = mode;
    localStorage.setItem(THEME_STORAGE_KEY, mode);
    this._root.dataset.theme = mode;
    this._updateThemeButton();
    this._callbacks.onThemeChange?.(this.effectiveTheme());
  }

  cycleThemeMode() {
    const order: FilesThemeMode[] = ["auto", "light", "dark"];
    const next = order[(order.indexOf(this._themeMode) + 1) % order.length];
    this.setThemeMode(next);
    showToast(`Theme: ${next}`, 1200);
  }

  notifySystemThemeChange() {
    if (this._themeMode === "auto") {
      this._callbacks.onThemeChange?.(this.effectiveTheme());
    }
  }

  currentPath(): string {
    return this._currentPath;
  }

  async navigate(relPath: string, pushHistory = true) {
    const cleaned = relPath.replace(/^\/+|\/+$/g, "");
    this._currentPath = cleaned;
    this._searchQuery = "";
    this._searchInputEl.value = "";
    this._searchClearEl.hidden = true;
    this._selected.clear();
    this._updateBatchBar();
    this._renderBreadcrumbs();
    this._zipDirLinkEl.href = zipDirectoryUrl(this._currentPath);
    if (pushHistory) {
      this._callbacks.onNavigate?.(this._currentPath);
    }
    await this.refresh();
  }

  async refresh() {
    if (this._searchQuery) {
      await this._runSearch(this._searchQuery);
      return;
    }
    this._mainEl.innerHTML = '<div class="fs-empty">Loading…</div>';
    try {
      const data = await listDirectory(this._currentPath);
      this._readonly = data.readonly;
      this._entries = data.entries;
      this._syncReadonlyUI();
      this._renderTable();
    } catch (err) {
      this._mainEl.innerHTML = `<div class="fs-empty">${escapeHtml(
        err instanceof Error ? err.message : "Failed to load directory",
      )}</div>`;
    }
  }

  private async _runSearch(query: string) {
    this._searchQuery = query.trim();
    if (!this._searchQuery) {
      await this.refresh();
      return;
    }
    this._mainEl.innerHTML = '<div class="fs-empty">Searching…</div>';
    try {
      const res = await searchFiles(this._currentPath, this._searchQuery);
      this._entries = res.entries;
      this._searchTruncated = res.truncated;
      this._selected.clear();
      this._updateBatchBar();
      this._renderTable();
    } catch (err) {
      this._mainEl.innerHTML = `<div class="fs-empty">${escapeHtml(
        err instanceof Error ? err.message : "Search failed",
      )}</div>`;
    }
  }

  private _buildShell() {
    this._root.innerHTML = `
      <header class="fs-header">
        <div class="fs-top-row">
          <button type="button" class="fs-btn" data-act="terminal" title="Back to Terminal">
            <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M20 4H4c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zm0 14H4V8h16v10zm-2-1h-6v-2h6v2zM7.5 17l-1.41-1.41L8.67 13l-2.59-2.59L7.5 9l4 4-4 4z"/></svg>
            <span>Terminal</span>
          </button>
          <nav class="fs-breadcrumbs" aria-label="Breadcrumb"></nav>
          <span class="fs-ro-badge" hidden>Read-only</span>
        </div>
        <div class="fs-toolbar">
          <div class="fs-search-wrap">
            <span class="fs-search-icon">
              <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>
            </span>
            <input type="search" class="fs-search-input" placeholder="Search files…" aria-label="Search files" />
            <button type="button" class="fs-search-clear" hidden aria-label="Clear search">✕</button>
          </div>
          <div class="fs-actions">
            <button type="button" class="fs-btn fs-btn-primary" data-write="1" data-act="upload-files" title="Upload files">
              <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M9 16h6v-6h4l-7-7-7 7h4zm-4 2h14v2H5z"/></svg>
              <span>Upload</span>
            </button>
            <button type="button" class="fs-btn" data-write="1" data-act="upload-folder" title="Upload folder">
              <span>Upload Folder</span>
            </button>
            <button type="button" class="fs-btn" data-write="1" data-act="mkdir" title="New folder">
              <span>+ Folder</span>
            </button>
            <button type="button" class="fs-btn" data-write="1" data-act="mkfile" title="New file">
              <span>+ File</span>
            </button>
            <a class="fs-btn" data-act="zip-dir" href="/api/files?zip" title="Download folder as ZIP" style="text-decoration:none">
              <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z"/></svg>
              <span>ZIP</span>
            </a>
            <button type="button" class="fs-btn fs-btn-icon" data-act="toggle-hidden" title="Toggle dotfiles">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M12 4.5C7 4.5 2.73 7.61 1 12c1.73 4.39 6 7.5 11 7.5s9.27-3.11 11-7.5c-1.73-4.39-6-7.5-11-7.5zM12 17c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5zm0-8c-1.66 0-3 1.34-3 3s1.34 3 3 3 3-1.34 3-3-1.34-3-3-3z"/></svg>
            </button>
            <button type="button" class="fs-btn fs-btn-icon" data-act="refresh" title="Refresh">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M17.65 6.35A7.958 7.958 0 0 0 12 4c-4.42 0-7.99 3.58-7.99 8s3.57 8 7.99 8c3.73 0 6.84-2.55 7.73-6h-2.08A5.99 5.99 0 0 1 12 18c-3.31 0-6-2.69-6-6s2.69-6 6-6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z"/></svg>
            </button>
            <button type="button" class="fs-btn" data-act="theme" title="Theme"></button>
            <button type="button" class="fs-btn fs-btn-icon" data-act="qr" title="Mobile QR">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M3 11h8V3H3v8zm2-6h4v4H5V5zm8-2v8h8V3h-8zm6 6h-4V5h4v4zM3 21h8v-8H3v8zm2-6h4v4H5v-4zm13-2h-2v3h-3v2h3v3h2v-3h3v-2h-3z"/></svg>
            </button>
          </div>
        </div>
      </header>
      <div class="fs-batch-bar hidden">
        <span class="fs-batch-count">0 selected</span>
        <button type="button" class="fs-btn" data-batch="zip">Download ZIP</button>
        <button type="button" class="fs-btn fs-btn-danger" data-write="1" data-batch="delete">Delete</button>
        <button type="button" class="fs-btn" data-batch="clear">Clear</button>
      </div>
      <main class="fs-main"></main>
      <div class="fs-drop-overlay hidden">
        <div class="fs-drop-box">Drop files or folders to upload</div>
      </div>
      <div class="fs-upload-drawer hidden">
        <div class="fs-upload-head">
          <span>Uploads</span>
          <button type="button" class="fs-btn" data-act="clear-uploads" style="height:26px;font-size:12px;padding:0 8px;">Clear done</button>
        </div>
        <div class="fs-upload-list"></div>
      </div>
      <input type="file" multiple hidden data-input="files" />
      <input type="file" multiple webkitdirectory hidden data-input="folder" />
    `;

    this._breadcrumbsEl = this._root.querySelector(".fs-breadcrumbs")!;
    this._roBadgeEl = this._root.querySelector(".fs-ro-badge")!;
    this._searchInputEl = this._root.querySelector(".fs-search-input")!;
    this._searchClearEl = this._root.querySelector(".fs-search-clear")!;
    this._hiddenBtnEl = this._root.querySelector('[data-act="toggle-hidden"]')!;
    this._themeBtnEl = this._root.querySelector('[data-act="theme"]')!;
    this._zipDirLinkEl = this._root.querySelector('[data-act="zip-dir"]')!;
    this._writeBtns = Array.from(this._root.querySelectorAll("[data-write]"));
    this._batchBarEl = this._root.querySelector(".fs-batch-bar")!;
    this._batchCountEl = this._root.querySelector(".fs-batch-count")!;
    this._mainEl = this._root.querySelector(".fs-main")!;
    this._dropOverlayEl = this._root.querySelector(".fs-drop-overlay")!;
    this._uploadDrawerEl = this._root.querySelector(".fs-upload-drawer")!;
    this._uploadListEl = this._root.querySelector(".fs-upload-list")!;
    this._fileInputEl = this._root.querySelector('[data-input="files"]')!;
    this._folderInputEl = this._root.querySelector('[data-input="folder"]')!;

    this._hiddenBtnEl.classList.toggle("active", this._showHidden);
    this._syncReadonlyUI();

    this._root.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest<HTMLElement>("[data-act]");
      if (!btn) return;
      const act = btn.dataset.act;
      if (act === "terminal") this._callbacks.onSwitchToTerminal();
      else if (act === "upload-files") this._fileInputEl.click();
      else if (act === "upload-folder") this._folderInputEl.click();
      else if (act === "mkdir") void this._promptNewFolder();
      else if (act === "mkfile") void this._promptNewFile();
      else if (act === "toggle-hidden") {
        this._showHidden = !this._showHidden;
        localStorage.setItem(SHOW_HIDDEN_KEY, String(this._showHidden));
        this._hiddenBtnEl.classList.toggle("active", this._showHidden);
        this._renderTable();
      } else if (act === "refresh") void this.refresh();
      else if (act === "theme") this.cycleThemeMode();
      else if (act === "qr") void this._showQrModal();
      else if (act === "clear-uploads") {
        this._uploads = this._uploads.filter((u) => u.status === "uploading");
        this._renderUploads();
      }
    });

    this._batchBarEl.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest<HTMLElement>(
        "[data-batch]",
      );
      if (!btn) return;
      const act = btn.dataset.batch;
      const paths = Array.from(this._selected);
      if (act === "clear") {
        this._selected.clear();
        this._updateBatchBar();
        this._renderTable();
      } else if (act === "zip" && paths.length > 0) {
        const rels = paths.map((p) =>
          this._currentPath && p.startsWith(`${this._currentPath}/`)
            ? p.slice(this._currentPath.length + 1)
            : p,
        );
        void downloadSelectedZip(this._currentPath, rels).catch((err) =>
          showToast(err instanceof Error ? err.message : "ZIP failed", 2200),
        );
      } else if (act === "delete" && paths.length > 0) {
        void this._deleteBatchSelected(paths);
      }
    });

    this._searchInputEl.addEventListener("input", () => {
      const val = this._searchInputEl.value;
      this._searchClearEl.hidden = val.length === 0;
      if (this._searchTimer) window.clearTimeout(this._searchTimer);
      this._searchTimer = window.setTimeout(() => {
        void this._runSearch(val);
      }, 250);
    });
    this._searchInputEl.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        if (this._searchTimer) window.clearTimeout(this._searchTimer);
        void this._runSearch(this._searchInputEl.value);
      }
    });
    this._searchClearEl.addEventListener("click", () => {
      this._searchQuery = "";
      this._searchInputEl.value = "";
      this._searchClearEl.hidden = true;
      void this.refresh();
    });

    this._fileInputEl.addEventListener("change", () => {
      if (this._fileInputEl.files && this._fileInputEl.files.length > 0) {
        const items = Array.from(this._fileInputEl.files).map((f) => ({
          file: f,
          rel: f.name,
        }));
        this._enqueueUploads(items);
        this._fileInputEl.value = "";
      }
    });

    this._folderInputEl.addEventListener("change", () => {
      if (this._folderInputEl.files && this._folderInputEl.files.length > 0) {
        const items = Array.from(this._folderInputEl.files).map((f) => ({
          file: f,
          rel: f.webkitRelativePath || f.name,
        }));
        this._enqueueUploads(items);
        this._folderInputEl.value = "";
      }
    });

    // Drag & Drop
    this._root.addEventListener("dragenter", (e) => {
      if (this._readonly) return;
      e.preventDefault();
      this._dragCounter += 1;
      this._dropOverlayEl.classList.remove("hidden");
    });
    this._root.addEventListener("dragover", (e) => {
      if (this._readonly) return;
      e.preventDefault();
    });
    this._root.addEventListener("dragleave", (e) => {
      if (this._readonly) return;
      e.preventDefault();
      this._dragCounter = Math.max(0, this._dragCounter - 1);
      if (this._dragCounter === 0) {
        this._dropOverlayEl.classList.add("hidden");
      }
    });
    this._root.addEventListener("drop", (e) => {
      if (this._readonly) return;
      e.preventDefault();
      this._dragCounter = 0;
      this._dropOverlayEl.classList.add("hidden");
      if (e.dataTransfer) {
        void this._handleDropTransfer(e.dataTransfer);
      }
    });
  }

  private _syncReadonlyUI() {
    this._roBadgeEl.hidden = !this._readonly;
    for (const el of this._writeBtns) {
      el.hidden = this._readonly;
    }
  }

  private _updateThemeButton() {
    const label =
      this._themeMode === "auto"
        ? "Auto"
        : this._themeMode === "light"
          ? "Light"
          : "Dark";
    this._themeBtnEl.textContent = label;
    this._themeBtnEl.title = `Theme: ${label} (click to switch)`;
  }

  private _renderBreadcrumbs() {
    this._breadcrumbsEl.innerHTML = "";
    const rootBtn = document.createElement("button");
    rootBtn.type = "button";
    rootBtn.className = `fs-crumb${this._currentPath === "" ? " current" : ""}`;
    rootBtn.textContent = "/";
    rootBtn.addEventListener("click", () => void this.navigate(""));
    this._breadcrumbsEl.appendChild(rootBtn);

    if (!this._currentPath) return;
    const parts = this._currentPath.split("/");
    let acc = "";
    parts.forEach((seg, idx) => {
      const sep = document.createElement("span");
      sep.className = "fs-crumb-sep";
      sep.textContent = "/";
      this._breadcrumbsEl.appendChild(sep);

      acc = acc ? `${acc}/${seg}` : seg;
      const target = acc;
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `fs-crumb${idx === parts.length - 1 ? " current" : ""}`;
      btn.textContent = seg;
      btn.addEventListener("click", () => void this.navigate(target));
      this._breadcrumbsEl.appendChild(btn);
    });
  }

  private _visibleEntries(): FileEntry[] {
    const filtered = this._showHidden
      ? this._entries
      : this._entries.filter((e) => !e.name.startsWith("."));

    const dirRank = (e: FileEntry) =>
      e.pathType === "Dir" || e.pathType === "SymlinkDir" ? 0 : 1;

    return [...filtered].sort((a, b) => {
      const dr = dirRank(a) - dirRank(b);
      if (dr !== 0) return dr;
      let cmp: number;
      if (this._sortField === "name") {
        cmp = a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
      } else if (this._sortField === "size") {
        cmp = a.size - b.size;
      } else {
        cmp = a.mtime - b.mtime;
      }
      return this._sortAsc ? cmp : -cmp;
    });
  }

  private _renderTable() {
    const rows = this._visibleEntries();
    let bannerHtml = "";
    if (this._searchQuery) {
      bannerHtml = `
        <div class="fs-search-banner">
          <span>Search results for <strong>${escapeHtml(this._searchQuery)}</strong> (${rows.length}${this._searchTruncated ? "+" : ""})</span>
          <button type="button" class="fs-btn" data-act="clear-search-banner" style="height:28px;font-size:12px;">Clear search</button>
        </div>
      `;
    }

    if (rows.length === 0) {
      this._mainEl.innerHTML = `${bannerHtml}<div class="fs-empty">This folder is empty.</div>`;
      this._mainEl
        .querySelector('[data-act="clear-search-banner"]')
        ?.addEventListener("click", () => {
          this._searchQuery = "";
          this._searchInputEl.value = "";
          this._searchClearEl.hidden = true;
          void this.refresh();
        });
      return;
    }

    const sortMark = (f: SortField) =>
      this._sortField === f ? (this._sortAsc ? " ▲" : " ▼") : "";

    const allChecked = rows.every((r) => this._selected.has(r.path));

    this._mainEl.innerHTML = `
      ${bannerHtml}
      <div class="fs-table-card">
        <table class="fs-table">
          <thead>
            <tr>
              <th class="fs-col-check"><input type="checkbox" data-check-all ${allChecked ? "checked" : ""} aria-label="Select all" /></th>
              <th><button type="button" class="fs-th-sort" data-sort="name">Name${sortMark("name")}</button></th>
              <th class="fs-col-size"><button type="button" class="fs-th-sort" data-sort="size">Size${sortMark("size")}</button></th>
              <th class="fs-col-mtime"><button type="button" class="fs-th-sort" data-sort="mtime">Modified${sortMark("mtime")}</button></th>
              <th class="fs-col-actions">Actions</th>
            </tr>
          </thead>
          <tbody></tbody>
        </table>
      </div>
    `;

    this._mainEl
      .querySelector('[data-act="clear-search-banner"]')
      ?.addEventListener("click", () => {
        this._searchQuery = "";
        this._searchInputEl.value = "";
        this._searchClearEl.hidden = true;
        void this.refresh();
      });

    this._mainEl
      .querySelector("[data-check-all]")!
      .addEventListener("change", (e) => {
        const checked = (e.target as HTMLInputElement).checked;
        if (checked) {
          rows.forEach((r) => this._selected.add(r.path));
        } else {
          rows.forEach((r) => this._selected.delete(r.path));
        }
        this._updateBatchBar();
        this._renderTable();
      });

    this._mainEl.querySelectorAll<HTMLElement>("[data-sort]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const f = btn.dataset.sort as SortField;
        if (this._sortField === f) {
          this._sortAsc = !this._sortAsc;
        } else {
          this._sortField = f;
          this._sortAsc = true;
        }
        this._renderTable();
      });
    });

    const tbody = this._mainEl.querySelector("tbody")!;
    for (const entry of rows) {
      const isDir = entry.pathType === "Dir" || entry.pathType === "SymlinkDir";
      const tr = document.createElement("tr");
      const displayLabel = this._searchQuery ? entry.path : entry.name;
      tr.innerHTML = `
        <td class="fs-col-check"><input type="checkbox" ${this._selected.has(entry.path) ? "checked" : ""} aria-label="Select ${escapeHtml(entry.name)}" /></td>
        <td>
          <button type="button" class="fs-name-btn">
            <span class="fs-file-icon ${isDir ? "dir" : ""}">${iconForEntry(entry)}</span>
            <span>${escapeHtml(displayLabel)}${isDir ? "/" : ""}</span>
          </button>
        </td>
        <td class="fs-col-size">${isDir ? "—" : formatBytes(entry.size)}</td>
        <td class="fs-col-mtime">${formatMtime(entry.mtime)}</td>
        <td class="fs-col-actions">
          <div class="fs-row-actions">
            <a class="fs-row-btn" href="${isDir ? zipDirectoryUrl(entry.path) : downloadFileUrl(entry.path)}" title="${isDir ? "Download ZIP" : "Download"}" aria-label="Download">
              <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z"/></svg>
            </a>
            <button type="button" class="fs-row-btn" data-row="copy-link" title="Copy link" aria-label="Copy link">
              <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M3.9 12c0-1.71 1.39-3.1 3.1-3.1h4V7H7c-2.76 0-5 2.24-5 5s2.24 5 5 5h4v-1.9H7c-1.71 0-3.1-1.39-3.1-3.1zM8 13h8v-2H8v2zm9-6h-4v1.9h4c1.71 0 3.1 1.39 3.1 3.1s-1.39 3.1-3.1 3.1h-4V17h4c2.76 0 5-2.24 5-5s-2.24-5-5-5z"/></svg>
            </button>
            ${
              this._readonly
                ? ""
                : `<button type="button" class="fs-row-btn" data-row="rename" title="Rename / Move" aria-label="Rename">
                     <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a.996.996 0 0 0 0-1.41l-2.34-2.34a.996.996 0 0 0-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z"/></svg>
                   </button>
                   <button type="button" class="fs-row-btn danger" data-row="delete" title="Delete" aria-label="Delete">
                     <svg viewBox="0 0 24 24" width="15" height="15"><path fill="currentColor" d="M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z"/></svg>
                   </button>`
            }
          </div>
        </td>
      `;

      tr.querySelector('input[type="checkbox"]')!.addEventListener(
        "change",
        (e) => {
          if ((e.target as HTMLInputElement).checked) {
            this._selected.add(entry.path);
          } else {
            this._selected.delete(entry.path);
          }
          this._updateBatchBar();
        },
      );

      tr.querySelector(".fs-name-btn")!.addEventListener("click", () => {
        if (isDir) {
          void this.navigate(entry.path);
        } else {
          void this._openPreviewModal(entry);
        }
      });

      tr.querySelector('[data-row="copy-link"]')!.addEventListener(
        "click",
        () => {
          const enc = encodeFilePath(entry.path);
          const url = `${window.location.origin}/files/${enc}`;
          void copyText(url).then((ok) =>
            showToast(ok ? "Link copied" : url, 1600),
          );
        },
      );

      tr.querySelector('[data-row="rename"]')?.addEventListener(
        "click",
        async () => {
          const next = window.prompt(
            "Rename or move to relative path:",
            entry.path,
          );
          if (!next || !next.trim() || next.trim() === entry.path) return;
          try {
            await movePath(entry.path, next.trim());
            showToast("Moved", 1400);
            await this.refresh();
          } catch (err) {
            showToast(err instanceof Error ? err.message : "Move failed", 2200);
          }
        },
      );

      tr.querySelector('[data-row="delete"]')?.addEventListener(
        "click",
        async () => {
          if (!window.confirm(`Delete "${entry.name}"?`)) return;
          try {
            await deletePath(entry.path);
            this._selected.delete(entry.path);
            this._updateBatchBar();
            showToast(`Deleted ${entry.name}`, 1400);
            await this.refresh();
          } catch (err) {
            showToast(
              err instanceof Error ? err.message : "Delete failed",
              2200,
            );
          }
        },
      );

      tbody.appendChild(tr);
    }
  }

  private _updateBatchBar() {
    const count = this._selected.size;
    this._batchBarEl.classList.toggle("hidden", count === 0);
    this._batchCountEl.textContent = `${count} selected`;
  }

  private async _deleteBatchSelected(paths: string[]) {
    if (!window.confirm(`Delete ${paths.length} selected item(s)?`)) return;
    try {
      await deleteBatch("", paths);
      this._selected.clear();
      this._updateBatchBar();
      showToast(`Deleted ${paths.length} item(s)`, 1600);
      await this.refresh();
    } catch (err) {
      showToast(
        err instanceof Error ? err.message : "Batch delete failed",
        2200,
      );
    }
  }

  private async _promptNewFolder() {
    const name = window.prompt("New folder name:");
    if (!name || !name.trim()) return;
    const rel = this._currentPath
      ? `${this._currentPath}/${name.trim()}`
      : name.trim();
    try {
      await createDirectory(rel);
      showToast(`Created ${name.trim()}`, 1400);
      await this.refresh();
    } catch (err) {
      showToast(
        err instanceof Error ? err.message : "Failed to create folder",
        2200,
      );
    }
  }

  private async _promptNewFile() {
    const name = window.prompt("New file name:");
    if (!name || !name.trim()) return;
    const rel = this._currentPath
      ? `${this._currentPath}/${name.trim()}`
      : name.trim();
    try {
      await saveTextContent(rel, "");
      await this.refresh();
      await this._openPreviewModal({
        name: name.trim(),
        path: rel,
        pathType: "File",
        size: 0,
        mtime: Date.now(),
        mime: "text/plain; charset=utf-8",
      });
    } catch (err) {
      showToast(
        err instanceof Error ? err.message : "Failed to create file",
        2200,
      );
    }
  }

  private async _handleDropTransfer(dt: DataTransfer) {
    const collected: Array<{ file: File; rel: string }> = [];
    const items = Array.from(dt.items || []);

    const readEntry = async (
      entry: FileSystemEntry,
      prefix: string,
    ): Promise<void> => {
      if (entry.isFile) {
        const f = await new Promise<File>((res, rej) =>
          (entry as FileSystemFileEntry).file(res, rej),
        );
        collected.push({
          file: f,
          rel: prefix ? `${prefix}/${entry.name}` : entry.name,
        });
      } else if (entry.isDirectory) {
        const reader = (entry as FileSystemDirectoryEntry).createReader();
        const nextPrefix = prefix ? `${prefix}/${entry.name}` : entry.name;
        const readAll = async (): Promise<FileSystemEntry[]> => {
          const all: FileSystemEntry[] = [];
          while (true) {
            const batch = await new Promise<FileSystemEntry[]>((res, rej) =>
              reader.readEntries(res, rej),
            );
            if (batch.length === 0) break;
            all.push(...batch);
          }
          return all;
        };
        const children = await readAll();
        for (const ch of children) {
          await readEntry(ch, nextPrefix);
        }
      }
    };

    const entries = items
      .map((i) => i.webkitGetAsEntry?.())
      .filter((e): e is FileSystemEntry => Boolean(e));

    if (entries.length > 0) {
      for (const e of entries) {
        await readEntry(e, "");
      }
    } else {
      for (const f of Array.from(dt.files)) {
        collected.push({ file: f, rel: f.name });
      }
    }

    if (collected.length > 0) {
      this._enqueueUploads(collected);
    }
  }

  private _enqueueUploads(items: Array<{ file: File; rel: string }>) {
    for (const item of items) {
      const targetRel = this._currentPath
        ? `${this._currentPath}/${item.rel}`
        : item.rel;
      const task: UploadTask = {
        id: this._nextUploadId++,
        relPath: targetRel,
        file: item.file,
        loaded: 0,
        total: item.file.size,
        status: "uploading",
        controller: new AbortController(),
      };
      this._uploads.push(task);
      void this._startUploadTask(task);
    }
    this._renderUploads();
  }

  private async _startUploadTask(task: UploadTask) {
    task.status = "uploading";
    task.error = undefined;
    task.controller = new AbortController();
    this._renderUploads();
    try {
      await uploadFileResumable(
        task.relPath,
        task.file,
        (loaded, total) => {
          task.loaded = loaded;
          task.total = total;
          this._renderUploads();
        },
        task.controller.signal,
      );
      task.status = "done";
      task.loaded = task.total;
      this._renderUploads();
      void this.refresh();
    } catch (err) {
      if (err instanceof DOMException && err.name === "AbortError") {
        task.status = "canceled";
      } else {
        task.status = "error";
        task.error = err instanceof Error ? err.message : "Upload failed";
      }
      this._renderUploads();
    }
  }

  private _renderUploads() {
    this._uploadDrawerEl.classList.toggle("hidden", this._uploads.length === 0);
    this._uploadListEl.innerHTML = "";
    for (const t of this._uploads) {
      const pct =
        t.total > 0
          ? Math.min(100, Math.round((t.loaded / t.total) * 100))
          : 100;
      const item = document.createElement("div");
      item.className = "fs-upload-item";
      item.innerHTML = `
        <div class="fs-upload-row">
          <span class="fs-upload-name" title="${escapeHtml(t.relPath)}">${escapeHtml(t.file.name)}</span>
          <span>${pct}% ${
            t.status === "uploading"
              ? '<button type="button" class="fs-btn" data-up="cancel" style="height:22px;font-size:11px;padding:0 6px;">Cancel</button>'
              : t.status === "error" || t.status === "canceled"
                ? '<button type="button" class="fs-btn" data-up="retry" style="height:22px;font-size:11px;padding:0 6px;">Retry</button>'
                : "✓"
          }</span>
        </div>
        <div class="fs-progress-track">
          <div class="fs-progress-fill ${t.status === "done" ? "done" : t.status === "error" ? "error" : ""}" style="width:${pct}%"></div>
        </div>
      `;
      item
        .querySelector('[data-up="cancel"]')
        ?.addEventListener("click", () => t.controller.abort());
      item
        .querySelector('[data-up="retry"]')
        ?.addEventListener("click", () => void this._startUploadTask(t));
      this._uploadListEl.appendChild(item);
    }
  }

  private async _openPreviewModal(entry: FileEntry) {
    this._modalEl?.remove();
    const backdrop = document.createElement("div");
    backdrop.className = "fs-modal-backdrop";

    const rawUrl = rawFileUrl(entry.path);
    const dlUrl = downloadFileUrl(entry.path);
    const mime = entry.mime.split(";")[0].trim().toLowerCase();
    const isImage = mime.startsWith("image/");
    const isVideo = mime.startsWith("video/");
    const isAudio = mime.startsWith("audio/");
    const isPdf = mime === "application/pdf";
    const isText = isTextLike(entry.name, mime);

    backdrop.innerHTML = `
      <div class="fs-modal" role="dialog" aria-modal="true" aria-label="${escapeHtml(entry.name)}">
        <div class="fs-modal-head">
          <div class="fs-modal-title">${escapeHtml(entry.path)}</div>
          <div class="fs-modal-actions">
            ${
              isText && !this._readonly
                ? '<button type="button" class="fs-btn fs-btn-primary" data-m="save">Save</button>'
                : ""
            }
            ${
              isText
                ? '<button type="button" class="fs-btn" data-m="wrap">Wrap</button><button type="button" class="fs-btn" data-m="copy">Copy</button>'
                : ""
            }
            ${
              !this._readonly
                ? '<button type="button" class="fs-btn" data-m="copy-file">Duplicate</button>'
                : ""
            }
            <a class="fs-btn" href="${dlUrl}" style="text-decoration:none">Download</a>
            <button type="button" class="fs-btn" data-m="close">Close</button>
          </div>
        </div>
        <div class="fs-modal-body">Loading…</div>
      </div>
    `;

    let dirty = false;
    const close = () => {
      if (dirty && !window.confirm("Discard unsaved changes?")) return;
      document.removeEventListener("keydown", onKey);
      backdrop.remove();
      this._modalEl = null;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    document.addEventListener("keydown", onKey);

    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) close();
    });
    backdrop
      .querySelector('[data-m="close"]')!
      .addEventListener("click", close);

    backdrop
      .querySelector('[data-m="copy-file"]')
      ?.addEventListener("click", async () => {
        const dst = window.prompt("Copy file to path:", `${entry.path}.copy`);
        if (!dst || !dst.trim()) return;
        try {
          await copyPath(entry.path, dst.trim());
          showToast("Copied", 1400);
          await this.refresh();
        } catch (err) {
          showToast(err instanceof Error ? err.message : "Copy failed", 2000);
        }
      });

    this._root.appendChild(backdrop);
    this._modalEl = backdrop;

    const bodyEl = backdrop.querySelector<HTMLElement>(".fs-modal-body")!;
    if (isImage) {
      bodyEl.innerHTML = `<img class="fs-preview-img" src="${rawUrl}" alt="${escapeHtml(entry.name)}" />`;
    } else if (isVideo) {
      bodyEl.innerHTML = `<video class="fs-preview-video" src="${rawUrl}" controls></video>`;
    } else if (isAudio) {
      bodyEl.innerHTML = `<audio src="${rawUrl}" controls style="width:100%;max-width:480px"></audio>`;
    } else if (isPdf) {
      bodyEl.innerHTML = `<iframe class="fs-preview-pdf" src="${rawUrl}" title="${escapeHtml(entry.name)}"></iframe>`;
    } else if (isText && entry.size <= 4 * 1024 * 1024) {
      try {
        const text = await fetchTextContent(entry.path);
        const ta = document.createElement("textarea");
        ta.className = "fs-editor";
        ta.value = text;
        ta.readOnly = this._readonly;
        bodyEl.innerHTML = "";
        bodyEl.appendChild(ta);

        const saveBtn =
          backdrop.querySelector<HTMLButtonElement>('[data-m="save"]');
        const titleEl = backdrop.querySelector<HTMLElement>(".fs-modal-title")!;
        const save = async () => {
          if (this._readonly || !saveBtn) return;
          saveBtn.disabled = true;
          try {
            await saveTextContent(entry.path, ta.value);
            dirty = false;
            titleEl.textContent = entry.path;
            showToast("Saved", 1400);
            void this.refresh();
          } catch (err) {
            showToast(err instanceof Error ? err.message : "Save failed", 2200);
          } finally {
            saveBtn.disabled = false;
          }
        };

        ta.addEventListener("input", () => {
          if (!dirty) {
            dirty = true;
            titleEl.textContent = `${entry.path} •`;
          }
        });
        ta.addEventListener("keydown", (e) => {
          if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
            e.preventDefault();
            void save();
          }
        });
        saveBtn?.addEventListener("click", () => void save());
        backdrop
          .querySelector('[data-m="wrap"]')
          ?.addEventListener("click", (e) => {
            ta.classList.toggle("wrap");
            (e.currentTarget as HTMLElement).classList.toggle("active");
          });
        backdrop
          .querySelector('[data-m="copy"]')
          ?.addEventListener("click", () => {
            void copyText(ta.value).then((ok) =>
              showToast(ok ? "Copied" : "Copy failed", 1400),
            );
          });
      } catch (err) {
        bodyEl.textContent =
          err instanceof Error ? err.message : "Failed to load file";
      }
    } else {
      bodyEl.innerHTML = `
        <div class="fs-binary-box">
          <div>${escapeHtml(entry.name)} · ${formatBytes(entry.size)} · ${escapeHtml(mime)}</div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;justify-content:center">
            <a class="fs-btn fs-btn-primary" href="${dlUrl}" style="text-decoration:none">Download File</a>
            <button type="button" class="fs-btn" data-m="hash">Compute SHA-256</button>
          </div>
          <div class="fs-hash-out" hidden></div>
        </div>
      `;
      const hashBtn =
        bodyEl.querySelector<HTMLButtonElement>('[data-m="hash"]')!;
      const hashOut = bodyEl.querySelector<HTMLElement>(".fs-hash-out")!;
      hashBtn.addEventListener("click", async () => {
        hashBtn.disabled = true;
        try {
          const hex = await fetchFileHash(entry.path);
          hashOut.textContent = `SHA-256: ${hex}`;
          hashOut.hidden = false;
        } catch {
          hashOut.textContent = "Failed to compute hash";
          hashOut.hidden = false;
        } finally {
          hashBtn.disabled = false;
        }
      });
    }
  }

  private async _showQrModal() {
    this._qrModalEl?.remove();
    const enc = encodeFilePath(this._currentPath);
    const filesPath = enc ? `/files/${enc}` : "/files";
    const backdrop = document.createElement("div");
    backdrop.className = "fs-modal-backdrop";
    backdrop.innerHTML = `
      <div class="fs-modal" style="max-width:340px;height:auto;max-height:90vh;" role="dialog" aria-modal="true" aria-label="Mobile QR">
        <div class="fs-modal-head">
          <div class="fs-modal-title">Open Files on Mobile</div>
          <button type="button" class="fs-btn" data-m="close">Close</button>
        </div>
        <div class="fs-modal-body" style="flex-direction:column;gap:12px;padding:20px;">
          <div class="m3-qr-box">Loading QR…</div>
          <div class="m3-qr-url"></div>
        </div>
      </div>
    `;
    backdrop.addEventListener("click", (e) => {
      if (
        e.target === backdrop ||
        (e.target as HTMLElement).closest('[data-m="close"]')
      ) {
        backdrop.remove();
        this._qrModalEl = null;
      }
    });
    this._root.appendChild(backdrop);
    this._qrModalEl = backdrop;

    const box = backdrop.querySelector<HTMLElement>(".m3-qr-box")!;
    const urlEl = backdrop.querySelector<HTMLElement>(".m3-qr-url")!;
    try {
      const res = await fetch(`/api/qr?path=${encodeURIComponent(filesPath)}`, {
        credentials: "same-origin",
      });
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
}

function loadSavedTheme(): FilesThemeMode {
  const saved = localStorage.getItem(THEME_STORAGE_KEY);
  if (saved === "light" || saved === "dark" || saved === "auto") {
    return saved;
  }
  return "auto";
}

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let val = bytes / 1024;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(val >= 10 ? 1 : 2)} ${units[idx]}`;
}

function formatMtime(ms: number): string {
  if (!ms) return "—";
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const TEXT_EXTS = new Set([
  "txt",
  "md",
  "rs",
  "ts",
  "tsx",
  "js",
  "jsx",
  "mjs",
  "cjs",
  "json",
  "toml",
  "yaml",
  "yml",
  "xml",
  "html",
  "css",
  "scss",
  "sh",
  "bash",
  "zsh",
  "py",
  "go",
  "c",
  "cpp",
  "h",
  "hpp",
  "java",
  "kt",
  "sql",
  "ini",
  "cfg",
  "conf",
  "env",
  "log",
  "csv",
  "svg",
  "lock",
  "gitignore",
]);

function isTextLike(name: string, mime: string): boolean {
  if (
    mime.startsWith("text/") ||
    mime === "application/json" ||
    mime === "application/javascript" ||
    mime === "application/xml" ||
    mime === "application/toml" ||
    mime === "image/svg+xml"
  ) {
    return true;
  }
  const ext = name.includes(".") ? name.split(".").pop()!.toLowerCase() : "";
  return TEXT_EXTS.has(ext) || name.startsWith(".");
}

function iconForEntry(entry: FileEntry): string {
  if (entry.pathType === "Dir" || entry.pathType === "SymlinkDir") {
    return '<svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M10 4H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2h-8l-2-2z"/></svg>';
  }
  const mime = entry.mime.split(";")[0];
  if (mime.startsWith("image/")) {
    return '<svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2zM8.5 13.5l2.5 3.01L14.5 12l4.5 6H5l3.5-4.5z"/></svg>';
  }
  if (mime.startsWith("video/") || mime.startsWith("audio/")) {
    return '<svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/></svg>';
  }
  return '<svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M14 2H6c-1.1 0-1.99.9-1.99 2L4 20c0 1.1.89 2 1.99 2H18c1.1 0 2-.9 2-2V8l-6-6zm2 16H8v-2h8v2zm0-4H8v-2h8v2zm-3-5V3.5L18.5 9H13z"/></svg>';
}
