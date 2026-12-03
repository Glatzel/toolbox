import type { IDisposable, Terminal } from "@xterm/xterm";
import { clampFontSize, DEFAULT_FONT_SIZE } from "./keyboard";

const SCROLL_SLOP_PX = 8;
const IDLE_HIDE_MS = 1500;
const MOMENTUM_FRICTION = 0.92;
const MOMENTUM_MIN_VEL = 0.35; // px per frame

export class MobileScrollController {
  private _track: HTMLElement;
  private _thumb: HTMLElement;
  private _jumpBtn: HTMLButtonElement;

  private _disposables: IDisposable[] = [];
  private _rafSync: number | null = null;
  private _hideTimer: number | null = null;
  private _momentumRaf: number | null = null;

  private _draggingThumb = false;
  private _touchScrolling = false;
  private _pinching = false;
  private _pinchStartDist = 0;
  private _pinchStartFontSize = DEFAULT_FONT_SIZE;
  private _pinchLastApplied = 0;
  private _touchStartX = 0;
  private _touchStartY = 0;
  private _lastTouchY = 0;
  private _lastTouchTime = 0;
  private _velocityPxPerFrame = 0;
  private _accumPx = 0;

  private _onTouchStart = (e: TouchEvent) => this._handleTouchStart(e);
  private _onTouchMove = (e: TouchEvent) => this._handleTouchMove(e);
  private _onTouchEnd = (e: TouchEvent) => this._handleTouchEnd(e);

  constructor(
    private _wrapperEl: HTMLElement,
    private _termEl: HTMLElement,
    private _term: Terminal,
    private _onFontSizeChange: (size: number) => void,
  ) {
    this._track = document.createElement("div");
    this._track.className = "m3-scroll-track hidden";
    this._track.setAttribute("aria-hidden", "true");
    this._track.innerHTML = `<div class="m3-scroll-thumb"></div>`;
    this._thumb = this._track.querySelector<HTMLElement>(".m3-scroll-thumb")!;

    this._jumpBtn = document.createElement("button");
    this._jumpBtn.type = "button";
    this._jumpBtn.className = "m3-jump-bottom hidden";
    this._jumpBtn.setAttribute("aria-label", "Jump to bottom");
    this._jumpBtn.title = "Jump to bottom";
    this._jumpBtn.innerHTML = `<svg viewBox="0 0 24 24" width="18" height="18"><path fill="currentColor" d="M20 12l-1.41-1.41L13 16.17V4h-2v12.17l-5.58-5.59L4 12l8 8 8-8z"/></svg>`;

    this._wrapperEl.appendChild(this._track);
    this._wrapperEl.appendChild(this._jumpBtn);

    this._bindEvents();
    this._scheduleSync();
  }

  private _bindEvents() {
    this._disposables.push(
      this._term.onScroll(() => {
        this._revealTrack();
        this._scheduleSync();
      }),
      this._term.onWriteParsed(() => this._scheduleSync()),
      this._term.onRender(() => this._scheduleSync()),
    );

    // Touch swipe scrolling on terminal canvas
    this._termEl.addEventListener("touchstart", this._onTouchStart, {
      passive: true,
    });
    this._termEl.addEventListener("touchmove", this._onTouchMove, {
      passive: false,
    });
    this._termEl.addEventListener("touchend", this._onTouchEnd, {
      passive: true,
    });
    this._termEl.addEventListener("touchcancel", this._onTouchEnd, {
      passive: true,
    });

    // Right-edge fast-scroll scrubber
    this._track.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      this._stopMomentum();
      this._draggingThumb = true;
      this._track.classList.add("dragging");
      this._track.setPointerCapture(e.pointerId);
      this._scrubToClientY(e.clientY);
    });

    this._track.addEventListener("pointermove", (e) => {
      if (!this._draggingThumb) return;
      e.preventDefault();
      this._scrubToClientY(e.clientY);
    });

    const endDrag = (e: PointerEvent) => {
      if (!this._draggingThumb) return;
      this._draggingThumb = false;
      this._track.classList.remove("dragging");
      if (this._track.hasPointerCapture(e.pointerId)) {
        this._track.releasePointerCapture(e.pointerId);
      }
      this._scheduleHide();
    };
    this._track.addEventListener("pointerup", endDrag);
    this._track.addEventListener("pointercancel", endDrag);

    // Jump to bottom FAB (pointerdown prevents blurring xterm's textarea)
    this._jumpBtn.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      this._stopMomentum();
      this._term.scrollToBottom();
      this._scheduleSync();
    });
  }

  private _cellHeightPx(): number {
    const screen = this._term.element?.querySelector(
      ".xterm-screen",
    ) as HTMLElement | null;
    const h = screen?.getBoundingClientRect().height ?? 0;
    if (h > 0 && this._term.rows > 0) {
      return h / this._term.rows;
    }
    return Math.max(14, (this._term.options.fontSize ?? 14) * 1.2);
  }

  private _canScrollNormalBuffer(): boolean {
    const buf = this._term.buffer.active;
    return buf.type === "normal" && buf.baseY > 0;
  }

  private _handleTouchStart(e: TouchEvent) {
    this._stopMomentum();
    if (e.touches.length === 2) {
      this._touchScrolling = false;
      this._pinching = true;
      this._pinchStartDist = Math.max(
        1,
        touchDistance(e.touches[0], e.touches[1]),
      );
      this._pinchStartFontSize =
        this._term.options.fontSize ?? DEFAULT_FONT_SIZE;
      this._pinchLastApplied = this._pinchStartFontSize;
      return;
    }
    if (e.touches.length !== 1) {
      this._touchScrolling = false;
      this._pinching = false;
      return;
    }
    if (this._pinching) return;
    const t = e.touches[0];
    this._touchStartX = t.clientX;
    this._touchStartY = t.clientY;
    this._lastTouchY = t.clientY;
    this._lastTouchTime = performance.now();
    this._velocityPxPerFrame = 0;
    this._accumPx = 0;
    this._touchScrolling = false;
  }

  private _handleTouchMove(e: TouchEvent) {
    if (this._draggingThumb) return;
    if (e.touches.length === 2) {
      e.preventDefault();
      if (!this._pinching) {
        this._pinching = true;
        this._touchScrolling = false;
        this._pinchStartDist = Math.max(
          1,
          touchDistance(e.touches[0], e.touches[1]),
        );
        this._pinchStartFontSize =
          this._term.options.fontSize ?? DEFAULT_FONT_SIZE;
        this._pinchLastApplied = this._pinchStartFontSize;
      }
      const dist = touchDistance(e.touches[0], e.touches[1]);
      const next = clampFontSize(
        this._pinchStartFontSize * (dist / this._pinchStartDist),
      );
      if (next !== this._pinchLastApplied) {
        this._pinchLastApplied = next;
        this._onFontSizeChange(next);
      }
      return;
    }
    if (this._pinching) return;
    if (e.touches.length !== 1) return;
    if (!this._canScrollNormalBuffer()) return;

    const t = e.touches[0];
    const totalDx = t.clientX - this._touchStartX;
    const totalDy = t.clientY - this._touchStartY;

    if (!this._touchScrolling) {
      if (
        Math.abs(totalDy) >= SCROLL_SLOP_PX &&
        Math.abs(totalDy) > Math.abs(totalDx)
      ) {
        this._touchScrolling = true;
        this._lastTouchY = t.clientY;
        this._lastTouchTime = performance.now();
      } else {
        return;
      }
    }

    e.preventDefault();
    const now = performance.now();
    const dt = Math.max(1, now - this._lastTouchTime);
    const dy = t.clientY - this._lastTouchY;
    this._lastTouchY = t.clientY;
    this._lastTouchTime = now;

    // Normalize velocity to ~16.67ms frame
    const instVel = (dy / dt) * 16.67;
    this._velocityPxPerFrame = this._velocityPxPerFrame * 0.4 + instVel * 0.6;

    this._scrollByPixels(dy);
    this._revealTrack();
  }

  private _handleTouchEnd(e: TouchEvent) {
    if (this._pinching) {
      if (e.touches.length === 0) {
        this._pinching = false;
      }
      return;
    }
    if (!this._touchScrolling) return;
    this._touchScrolling = false;
    if (Math.abs(this._velocityPxPerFrame) > 1.2) {
      this._startMomentum();
    } else {
      this._scheduleHide();
    }
  }

  private _scrollByPixels(dy: number) {
    // Swipe down (dy > 0) scrolls UP into older history (negative lines)
    this._accumPx += -dy;
    const cellH = this._cellHeightPx();
    const lines = Math.trunc(this._accumPx / cellH);
    if (lines !== 0) {
      this._accumPx -= lines * cellH;
      this._term.scrollLines(lines);
    }
  }

  private _startMomentum() {
    this._stopMomentum();
    const step = () => {
      if (Math.abs(this._velocityPxPerFrame) < MOMENTUM_MIN_VEL) {
        this._momentumRaf = null;
        this._scheduleHide();
        return;
      }
      this._scrollByPixels(this._velocityPxPerFrame);
      this._velocityPxPerFrame *= MOMENTUM_FRICTION;

      const buf = this._term.buffer.active;
      if (buf.viewportY <= 0 || buf.viewportY >= buf.baseY) {
        this._momentumRaf = null;
        this._scheduleHide();
        return;
      }
      this._momentumRaf = window.requestAnimationFrame(step);
    };
    this._momentumRaf = window.requestAnimationFrame(step);
  }

  private _stopMomentum() {
    if (this._momentumRaf !== null) {
      window.cancelAnimationFrame(this._momentumRaf);
      this._momentumRaf = null;
    }
  }

  private _scrubToClientY(clientY: number) {
    const buf = this._term.buffer.active;
    if (buf.baseY <= 0) return;

    const rect = this._track.getBoundingClientRect();
    const thumbH = this._thumb.getBoundingClientRect().height || 36;
    const usable = Math.max(1, rect.height - thumbH);
    const ratio = Math.min(
      1,
      Math.max(0, (clientY - rect.top - thumbH / 2) / usable),
    );
    this._term.scrollToLine(Math.round(ratio * buf.baseY));
    this._revealTrack();
    this._scheduleSync();
  }

  private _revealTrack() {
    if (!this._canScrollNormalBuffer()) return;
    this._track.classList.remove("hidden");
    this._track.classList.add("active");
    if (!this._draggingThumb) {
      this._scheduleHide();
    }
  }

  private _scheduleHide() {
    if (this._hideTimer !== null) {
      window.clearTimeout(this._hideTimer);
    }
    this._hideTimer = window.setTimeout(() => {
      this._hideTimer = null;
      if (!this._draggingThumb) {
        this._track.classList.remove("active");
      }
    }, IDLE_HIDE_MS);
  }

  private _scheduleSync() {
    if (this._rafSync !== null) return;
    this._rafSync = window.requestAnimationFrame(() => {
      this._rafSync = null;
      this._syncUI();
    });
  }

  private _syncUI() {
    const buf = this._term.buffer.active;
    const hasScrollback = buf.type === "normal" && buf.baseY > 0;

    if (!hasScrollback) {
      this._track.classList.add("hidden");
      this._jumpBtn.classList.add("hidden");
      return;
    }

    this._track.classList.remove("hidden");

    const trackH = this._track.clientHeight;
    if (trackH > 0) {
      const totalLines = buf.baseY + this._term.rows;
      const thumbH = Math.max(
        32,
        Math.round((this._term.rows / totalLines) * trackH),
      );
      const maxTop = Math.max(0, trackH - thumbH);
      const ratio = buf.baseY > 0 ? buf.viewportY / buf.baseY : 1;
      const top = Math.round(ratio * maxTop);
      this._thumb.style.height = `${thumbH}px`;
      this._thumb.style.transform = `translateY(${top}px)`;
    }

    const linesFromBottom = buf.baseY - buf.viewportY;
    this._jumpBtn.classList.toggle("hidden", linesFromBottom < 3);
  }

  dispose() {
    this._stopMomentum();
    if (this._rafSync !== null) window.cancelAnimationFrame(this._rafSync);
    if (this._hideTimer !== null) window.clearTimeout(this._hideTimer);
    this._termEl.removeEventListener("touchstart", this._onTouchStart);
    this._termEl.removeEventListener("touchmove", this._onTouchMove);
    this._termEl.removeEventListener("touchend", this._onTouchEnd);
    this._termEl.removeEventListener("touchcancel", this._onTouchEnd);
    for (const d of this._disposables) d.dispose();
    this._track.remove();
    this._jumpBtn.remove();
  }
}

function touchDistance(a: Touch, b: Touch): number {
  return Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
}
