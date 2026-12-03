import type { IClipboardProvider } from "@xterm/addon-clipboard";

export async function copyText(text: string): Promise<boolean> {
  if (!text) return false;
  if (navigator.clipboard && window.isSecureContext) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall through to legacy textarea copy
    }
  }
  return legacyCopy(text);
}

function legacyCopy(text: string): boolean {
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.left = "-9999px";
  ta.style.top = "0";
  document.body.appendChild(ta);
  const prevFocus = document.activeElement as HTMLElement | null;
  ta.select();
  let ok: boolean;
  try {
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  }
  document.body.removeChild(ta);
  prevFocus?.focus?.();
  return ok;
}

export async function readClipboardText(): Promise<string | null> {
  if (!navigator.clipboard || !window.isSecureContext) {
    return null;
  }
  try {
    return await navigator.clipboard.readText();
  } catch {
    return null;
  }
}

export class FallbackClipboardProvider implements IClipboardProvider {
  async readText(selection: string): Promise<string> {
    if (selection !== "c") return "";
    return (await readClipboardText()) ?? "";
  }

  async writeText(selection: string, text: string): Promise<void> {
    if (selection !== "c") return;
    await copyText(text);
  }
}
