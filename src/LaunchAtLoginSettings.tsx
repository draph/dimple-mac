import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage, translate, type Locale } from "./i18n";

type LoginState = "enabled" | "disabled" | "requiresApproval" | "unavailable";

export function LaunchAtLoginSettings({ locale, disabled }: { locale: Locale; disabled: boolean }) {
  const [state, setState] = useState<LoginState | null>(null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<unknown>(null);
  const request = useRef(0);
  const t = (key: string) => translate(locale, `login.${key}`);

  const sync = useCallback(async (enabled?: boolean) => {
    const id = ++request.current;
    setBusy(true);
    setFailure(null);
    try {
      const value = enabled === undefined
        ? await invoke<LoginState>("get_launch_at_login")
        : await invoke<LoginState>("set_launch_at_login", { enabled });
      if (id === request.current) setState(value);
    } catch (error) {
      if (id === request.current) {
        setFailure(error);
        if (enabled === undefined) setState(null);
      }
    } finally {
      if (id === request.current) setBusy(false);
    }
  }, []);

  useEffect(() => {
    const refresh = () => void sync();
    refresh();
    window.addEventListener("focus", refresh);
    return () => { request.current++; window.removeEventListener("focus", refresh); };
  }, [sync]);

  const pending = state === "requiresApproval";
  return <section className="settings-card" aria-labelledby="general-title">
    <div className="settings-card-heading">
      <span className="settings-icon" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round"><path d="M12 3v9M7 5a9 9 0 1 0 10 0" /></svg></span>
      <h2 className="settings-card-title" id="general-title">{t("general")}</h2>
    </div>
    <div className="settings-toggle">
      <span><span className="settings-label">{t("label")}</span>
        <span className="muted" role="status" id="login-status">{state ? t(state) : busy ? t("loading") : null}</span>
      </span>
      <input type="checkbox" role="switch" aria-label={t("label")} aria-describedby="login-status"
        checked={state === "enabled"} disabled={disabled || busy || !state || pending || state === "unavailable"}
        onChange={event => void sync(event.target.checked)} />
    </div>
    {pending && <div className="login-actions">
      <button disabled={disabled || busy} onClick={() => void invoke("open_login_items_settings").catch(setFailure)}>{t("open")}</button>
      <button className="quiet" disabled={disabled || busy} onClick={() => void sync(false)}>{t("remove")}</button>
    </div>}
    {failure != null && <p role="alert" className="error">{errorMessage(locale, failure)}</p>}
  </section>;
}
