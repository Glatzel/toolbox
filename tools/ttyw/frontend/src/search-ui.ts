import type { SearchAddon } from "@xterm/addon-search";
import type { Terminal } from "@xterm/xterm";

export class SearchUI {
  private _el: HTMLElement;
  private _input: HTMLInputElement;
  private _caseSensitive = false;
  private _regex = false;
  private _visible = false;

  constructor(
    container: HTMLElement,
    private _term: Terminal,
    private _getSearchAddon: () => SearchAddon | null,
  ) {
    this._el = document.createElement("div");
    this._el.className = "m3-find-bar hidden";
    this._el.innerHTML = `
      <input type="search" class="m3-find-input" placeholder="Find in terminal" aria-label="Find in terminal" />
      <button type="button" class="m3-icon-toggle" data-opt="case" title="Match case">Aa</button>
      <button type="button" class="m3-icon-toggle" data-opt="regex" title="Regular expression">.*</button>
      <button type="button" class="m3-icon-btn" data-act="prev" title="Previous (Shift+Enter)" aria-label="Previous match">
        <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M7.41 15.41 12 10.83l4.59 4.58L18 14l-6-6-6 6z"/></svg>
      </button>
      <button type="button" class="m3-icon-btn" data-act="next" title="Next (Enter)" aria-label="Next match">
        <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M7.41 8.59 12 13.17l4.59-4.58L18 10l-6 6-6-6z"/></svg>
      </button>
      <button type="button" class="m3-icon-btn" data-act="close" title="Close (Esc)" aria-label="Close find bar">
        <svg viewBox="0 0 24 24" width="16" height="16"><path fill="currentColor" d="M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/></svg>
      </button>
    `;
    container.appendChild(this._el);

    this._input = this._el.querySelector<HTMLInputElement>(".m3-find-input")!;

    this._input.addEventListener("input", () => this.findNext());
    this._input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        if (e.shiftKey) {
          this.findPrev();
        } else {
          this.findNext();
        }
      } else if (e.key === "Escape") {
        e.preventDefault();
        this.hide();
      }
    });

    this._el.addEventListener("click", (e) => {
      const btn = (e.target as HTMLElement).closest("button");
      if (!btn) return;
      const opt = btn.dataset.opt;
      if (opt === "case") {
        this._caseSensitive = !this._caseSensitive;
        btn.classList.toggle("active", this._caseSensitive);
        this.findNext();
        return;
      }
      if (opt === "regex") {
        this._regex = !this._regex;
        btn.classList.toggle("active", this._regex);
        this.findNext();
        return;
      }
      const act = btn.dataset.act;
      if (act === "next") this.findNext();
      else if (act === "prev") this.findPrev();
      else if (act === "close") this.hide();
    });
  }

  toggle() {
    if (this._visible) this.hide();
    else this.show();
  }

  show() {
    this._visible = true;
    this._el.classList.remove("hidden");
    this._input.focus();
    this._input.select();
  }

  hide() {
    this._visible = false;
    this._el.classList.add("hidden");
    this._getSearchAddon()?.clearDecorations();
    this._term.focus();
  }

  private _opts() {
    return {
      caseSensitive: this._caseSensitive,
      regex: this._regex,
      incremental: true,
    };
  }

  findNext() {
    const addon = this._getSearchAddon();
    if (!addon) return;
    const q = this._input.value;
    if (!q) {
      addon.clearDecorations();
      return;
    }
    addon.findNext(q, this._opts());
  }

  findPrev() {
    const addon = this._getSearchAddon();
    if (!addon) return;
    const q = this._input.value;
    if (!q) {
      addon.clearDecorations();
      return;
    }
    addon.findPrevious(q, this._opts());
  }

  dispose() {
    this._el.remove();
  }
}
