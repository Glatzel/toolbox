export interface AuthStatus {
  authRequired: boolean;
  mode: "none" | "token" | "basic";
  authenticated: boolean;
  filesEnabled: boolean;
  filesReadonly: boolean;
}

export async function fetchAuthStatus(): Promise<AuthStatus> {
  const res = await fetch("/api/auth/status", { credentials: "same-origin" });
  if (!res.ok) {
    return {
      authRequired: false,
      mode: "none",
      authenticated: true,
      filesEnabled: true,
      filesReadonly: false,
    };
  }
  return (await res.json()) as AuthStatus;
}

export function showAuthPrompt(mode: "token" | "basic"): Promise<void> {
  return new Promise((resolve) => {
    const backdrop = document.createElement("div");
    backdrop.className = "m3-auth-backdrop";

    const isToken = mode === "token";
    backdrop.innerHTML = `
      <form class="m3-card m3-auth-card" novalidate>
        <div class="m3-auth-brand">
          <span class="m3-brand-dot"></span>
          <span>ttyw</span>
        </div>
        <h1 class="m3-title">Sign in</h1>
        <p class="m3-subtitle">${
          isToken
            ? "Enter the access token printed in the server terminal, or scan the QR code."
            : "Enter your username and password to access this terminal."
        }</p>
        ${
          isToken
            ? `<label class="m3-field">
                 <span>Access token</span>
                 <input name="token" type="password" autocomplete="current-password" autofocus required placeholder="Paste token" />
               </label>`
            : `<label class="m3-field">
                 <span>Username</span>
                 <input name="username" type="text" autocomplete="username" autofocus required placeholder="Username" />
               </label>
               <label class="m3-field">
                 <span>Password</span>
                 <input name="password" type="password" autocomplete="current-password" required placeholder="Password" />
               </label>`
        }
        <div class="m3-error-text" hidden></div>
        <div class="m3-actions-end">
          <button type="submit" class="m3-btn m3-btn-filled">Continue</button>
        </div>
      </form>
    `;

    document.body.appendChild(backdrop);

    const form = backdrop.querySelector<HTMLFormElement>("form")!;
    const errorEl = backdrop.querySelector<HTMLElement>(".m3-error-text")!;
    const submitBtn = backdrop.querySelector<HTMLButtonElement>(
      'button[type="submit"]',
    )!;
    const firstInput = form.querySelector<HTMLInputElement>("input");
    window.setTimeout(() => firstInput?.focus(), 20);

    form.addEventListener("submit", async (e) => {
      e.preventDefault();
      errorEl.hidden = true;
      submitBtn.disabled = true;

      const data = new FormData(form);
      const payload = isToken
        ? { token: String(data.get("token") ?? "") }
        : {
            username: String(data.get("username") ?? ""),
            password: String(data.get("password") ?? ""),
          };

      try {
        const res = await fetch("/api/login", {
          method: "POST",
          credentials: "same-origin",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
        if (res.ok) {
          backdrop.remove();
          resolve();
          return;
        }
        const errBody = (await res.json().catch(() => ({}))) as {
          error?: string;
        };
        errorEl.textContent = errBody.error ?? "Authentication failed";
        errorEl.hidden = false;
      } catch {
        errorEl.textContent = "Network error while signing in";
        errorEl.hidden = false;
      } finally {
        submitBtn.disabled = false;
      }
    });
  });
}
