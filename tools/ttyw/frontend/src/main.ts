import { fetchAuthStatus, showAuthPrompt } from "./auth-ui";
import { TerminalClient } from "./terminal";
import "./main.css";

async function bootstrap() {
  const status = await fetchAuthStatus();
  if (status.authRequired && !status.authenticated && status.mode !== "none") {
    await showAuthPrompt(status.mode);
  }

  const appShell = document.getElementById("app-shell");
  const wrapper = document.getElementById("terminal-wrapper");
  const termEl = document.getElementById("term");
  const mobileKeysRoot = document.getElementById("mobile-keys-root");

  if (!appShell || !wrapper || !termEl || !mobileKeysRoot) {
    console.error("Required terminal DOM elements not found");
    return;
  }

  const client = new TerminalClient(termEl, wrapper, appShell, mobileKeysRoot);

  void document.fonts.load('14px "CaskaydiaMono Nerd Font"').then(() => {
    client.term.clearTextureAtlas();
    client.resize(true);
  });
}

void bootstrap();
