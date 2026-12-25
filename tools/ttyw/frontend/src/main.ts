import { fetchAuthStatus, showAuthPrompt } from "./auth-ui";
import { encodeFilePath } from "./files-api";
import { FilesUI } from "./files-ui";
import { TerminalClient } from "./terminal";
import "./main.css";
import "./files.css";

function parseFilesPath(pathname: string): string | null {
  if (pathname === "/files" || pathname === "/files/") return "";
  if (pathname.startsWith("/files/")) {
    return decodeURIComponent(pathname.slice("/files/".length)).replace(
      /^\/+|\/+$/g,
      "",
    );
  }
  return null;
}

function setThemeColorMeta(color: string) {
  const meta = document.querySelector<HTMLMetaElement>(
    'meta[name="theme-color"]',
  );
  if (meta) meta.content = color;
}

async function bootstrap() {
  const status = await fetchAuthStatus();
  if (status.authRequired && !status.authenticated && status.mode !== "none") {
    await showAuthPrompt(status.mode);
  }

  const appShell = document.getElementById("app-shell");
  const wrapper = document.getElementById("terminal-wrapper");
  const termEl = document.getElementById("term");
  const mobileKeysRoot = document.getElementById("mobile-keys-root");
  const filesRoot = document.getElementById("files-root");

  if (!appShell || !wrapper || !termEl || !mobileKeysRoot || !filesRoot) {
    console.error("Required DOM elements not found");
    return;
  }

  let client: TerminalClient | null = null;
  let filesUI: FilesUI | null = null;
  let activeView: "terminal" | "files" = "terminal";

  const ensureTerminal = () => {
    if (!client) {
      client = new TerminalClient(
        termEl,
        wrapper,
        appShell,
        mobileKeysRoot,
        status.filesEnabled ? () => openFiles("", true) : undefined,
      );
      void document.fonts.load('14px "CaskaydiaMono Nerd Font"').then(() => {
        client?.term.clearTextureAtlas();
        client?.resize(true);
      });
    }
    return client;
  };

  const ensureFilesUI = () => {
    if (!filesUI) {
      filesUI = new FilesUI(filesRoot, status.filesReadonly, {
        onSwitchToTerminal: () => openTerminal(true),
        onNavigate: (relPath) => {
          const enc = encodeFilePath(relPath);
          const nextUrl = enc ? `/files/${enc}` : "/files";
          if (window.location.pathname !== nextUrl) {
            history.pushState({ view: "files", path: relPath }, "", nextUrl);
          }
          document.title = relPath
            ? `${relPath} — Files — ttyw`
            : "Files — ttyw";
        },
        onThemeChange: (eff) => {
          if (activeView === "files") {
            setThemeColorMeta(eff === "dark" ? "#161920" : "#f8fafc");
          }
        },
      });
    }
    return filesUI;
  };

  const openFiles = (relPath: string, pushHistory: boolean) => {
    if (!status.filesEnabled) return;
    activeView = "files";
    appShell.classList.add("hidden");
    filesRoot.classList.remove("hidden");
    const ui = ensureFilesUI();
    setThemeColorMeta(ui.effectiveTheme() === "dark" ? "#161920" : "#f8fafc");
    if (pushHistory) {
      const enc = encodeFilePath(relPath);
      const nextUrl = enc ? `/files/${enc}` : "/files";
      if (window.location.pathname !== nextUrl) {
        history.pushState({ view: "files", path: relPath }, "", nextUrl);
      }
    }
    document.title = relPath ? `${relPath} — Files — ttyw` : "Files — ttyw";
    void ui.navigate(relPath, false);
  };

  const openTerminal = (pushHistory: boolean) => {
    activeView = "terminal";
    filesRoot.classList.add("hidden");
    appShell.classList.remove("hidden");
    setThemeColorMeta("#1d2026");
    if (pushHistory && window.location.pathname !== "/") {
      history.pushState({ view: "terminal" }, "", "/");
    }
    document.title = "ttyw";
    const c = ensureTerminal();
    c.resize(true);
    c.term.focus();
  };

  window.addEventListener("popstate", () => {
    const fPath = parseFilesPath(window.location.pathname);
    if (fPath !== null && status.filesEnabled) {
      openFiles(fPath, false);
    } else {
      openTerminal(false);
    }
  });

  window
    .matchMedia("(prefers-color-scheme: dark)")
    .addEventListener("change", () => {
      filesUI?.notifySystemThemeChange();
    });

  const initialFilesPath = parseFilesPath(window.location.pathname);
  if (initialFilesPath !== null && status.filesEnabled) {
    openFiles(initialFilesPath, false);
  } else {
    openTerminal(false);
  }
}

void bootstrap();
