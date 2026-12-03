let toastTimer: number | null = null;
let toastEl: HTMLElement | null = null;

export function showToast(message: string, durationMs = 2200) {
  if (!toastEl) {
    toastEl = document.createElement("div");
    toastEl.className = "m3-snackbar";
    toastEl.setAttribute("role", "status");
    toastEl.setAttribute("aria-live", "polite");
    document.body.appendChild(toastEl);
  }
  toastEl.textContent = message;
  toastEl.classList.add("visible");
  if (toastTimer !== null) {
    window.clearTimeout(toastTimer);
  }
  toastTimer = window.setTimeout(() => {
    toastEl?.classList.remove("visible");
    toastTimer = null;
  }, durationMs);
}
