import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { errorMessage, translate } from "./i18n";
import { Preview, exportImages } from "./Preview";
import "./App.css";
import { icons, categories, searchIcons } from "./icons";

const thumbnails = import.meta.glob<string>("./assets/*.svg", { query: "?url", import: "default", eager: true });
const badgeTabs = ["icon", "text", "image"] as const;

import { sameDraft, settingsBlocked } from "./session";
import { useSession } from "./useSession";
import type { Effect, PreparedOperation, PrepareOperation, RenderParams } from "./contracts";
import { TextBadge } from "./TextBadge";
import { Adjustments } from "./Adjustments";
import { ShortcutSettings } from "./ShortcutSettings";
import { FolderSelectionMenu } from "./FolderSelectionMenu";
import { allowsApply, defaultParams } from "./renderParams";
import { operationSucceeded, operationSummary } from "./operationSummary";
import type { AppearanceController } from "./appearance";
import { acceptLanguage, type LanguagePreference, type LanguageStatus } from "./language";
export default function App({ appearance }: { appearance: AppearanceController }) {
  const {
    session,
    loaded: sessionLoaded,
    failure,
    refresh: refreshSession,
    capture: captureSession,
    isCurrent: isCurrentSession,
    clearFailure,
    reportFailure,
    failInContext,
    runCommand: command,
  } = useSession();
  const [language, setLanguage] = useState<LanguageStatus | null>(null);
  const [languageLoaded, setLanguageLoaded] = useState(false);
  const languageRef = useRef<LanguageStatus | null>(null);
  const applyLanguage = useCallback((value: LanguageStatus) => {
    const accepted = acceptLanguage(languageRef.current, value);
    if (accepted === languageRef.current) return;
    languageRef.current = accepted;
    setLanguage(accepted);
  }, []);
  const [localParams, setLocalParams] = useState<RenderParams | null>(null);
  const [paramsPending, setParamsPending] = useState(false);
  const paramsEpoch = useRef(0);
  const onParamsChange = useCallback((params: RenderParams | null, pending: boolean) => {
    ++paramsEpoch.current; setLocalParams(params); setParamsPending(pending);
  }, []);
  const [readyBadgeId, setReadyBadgeId] = useState<string | null>(null);
  const [imported, setImported] = useState<{ id: string; url: string } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [adjustmentsOpen, setAdjustmentsOpen] = useState(false);
  const settingsButton = useRef<HTMLButtonElement>(null);
  const [badgeTab, setBadgeTab] = useState<(typeof badgeTabs)[number]>("icon");
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const onPreviewReady = useCallback((id: string, ready: boolean) => setReadyBadgeId(ready ? id : null), []);
  const [submitting, setSubmitting] = useState(false);
  const [textQueued, setTextQueued] = useState(false);
  const textEpoch = useRef(0);
  const onTextPending = useCallback((pending: boolean) => { ++textEpoch.current; setTextQueued(pending); }, []);
  const submitGuard = useRef(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const locale = language?.locale ?? session?.locale ?? "en";
  useEffect(() => { document.documentElement.lang = locale; }, [locale]);
  const matchingIcons = searchIcons(query, category);
  const entry = session?.entry;
  const badgeId = entry?.badge.id ?? "";
  const badgeSource = imported?.id === badgeId ? imported.url : null;
  const imageBadge = !!entry && !!badgeId && entry.badge.text == null && !icons.some(icon => icon.id === badgeId);
  const renderParams = localParams ?? entry?.params ?? defaultParams;
  const badgeReady = badgeId ? !!badgeSource : allowsApply(badgeId, renderParams);
  const previewReady = !paramsPending && readyBadgeId === JSON.stringify([badgeId, renderParams]) && badgeReady && !entry?.badgeError && !entry?.importing && !textQueued;
  const textBadgeError = entry?.badgeError?.code === "text_error" ? entry.badgeError : null;
  const imageBadgeError = entry?.badgeError && entry.badgeError.code !== "text_error" ? entry.badgeError : null;
  // An inactive Finder is expected guidance after a wake, not a failed action.
  const finderInactiveError = entry?.error?.code === "entry_error" && entry.error.params.reason === "finderInactive" ? entry.error : null;
  // An empty selection repeats the persistent hint, so it needs no separate error line.
  const emptyError = entry?.error?.code === "entry_error" && entry.error.params.reason === "empty";
  const errorTab = entry?.badgeError ? (entry.badgeError.code === "text_error" ? "text" : "image") : null;
  const textErrorRecoverable = ["missing", "render", "timeout"].includes(String(textBadgeError?.params.reason ?? ""));
  useEffect(() => {
    let active = true;
    let url: string | undefined;
    setImported(null);
    if (entry && badgeId) {
      void invoke<string>("get_badge_mask", { badgeId }).then(png => {
        if (!active) return;
        const bytes = Uint8Array.from(atob(png), c => c.charCodeAt(0));
        url = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
        setImported({ id: badgeId, url });
      }).catch(error => { if (active) reportFailure(error); });
    }
    return () => { active = false; if (url) URL.revokeObjectURL(url); };
  }, [badgeId, !!entry, reportFailure]);
  const operation = session?.operation;
  const t = (key: string) => translate(locale, key);
  useEffect(() => {
    let active = true;
    const listener = listen<LanguageStatus>("language-changed", event => {
      if (active) applyLanguage(event.payload);
    });
    void listener.then(unlisten => {
      if (!active) { unlisten(); return; }
      return invoke<LanguageStatus>("get_language").then(value => {
        if (active) applyLanguage(value);
      });
    }).catch((error: unknown) => {
      if (active) reportFailure(error);
    }).finally(() => {
      if (active) setLanguageLoaded(true);
    });
    return () => { active = false; void listener.then(unlisten => unlisten()).catch(() => {}); };
  }, [applyLanguage, reportFailure]);
  useEffect(() => {
    if (sessionLoaded && languageLoaded) {
      void invoke("panel_ready").catch(reportFailure);
    }
  }, [sessionLoaded, languageLoaded, reportFailure]);
  const selectLanguage = useCallback(async (preference: LanguagePreference) => {
    applyLanguage(await invoke<LanguageStatus>("set_language", { preference }));
  }, [applyLanguage]);
  const prepared = operation?.prepared;
  const progress = operation?.progress;
  const running = !!progress && progress.phase !== "completed";
  useEffect(() => {
    if (prepared?.confirmationToken && !dialog.current?.open) dialog.current?.showModal();
    if (!prepared?.confirmationToken && dialog.current?.open) dialog.current.close();
  }, [prepared]);
  const busy = submitting || !!prepared || running || !entry || !session || entry.choosing || entry.reading || entry.checking || entry.preparing;
  const blockSettings = settingsBlocked(session, submitting);
  const showSettings = settingsOpen && !blockSettings;
  useEffect(() => { if (showSettings) setAdjustmentsOpen(false); }, [showSettings]);
  // Hiding the panel ends the settings session, so a late close must not restore focus.
  const settingsFocusAllowed = useRef(true);
  useEffect(() => {
    const listener = listen<boolean>("panel-visibility", event => {
      if (event.payload) return;
      settingsFocusAllowed.current = false;
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      setAdjustmentsOpen(false);
    });
    return () => { void listener.then(fn => fn()).catch(() => {}); };
  }, []);
  const restoreSettingsFocus = useRef(false);
  useEffect(() => {
    if (showSettings) {
      restoreSettingsFocus.current = false;
      settingsFocusAllowed.current = true;
      return;
    }
    if (!restoreSettingsFocus.current) return;
    restoreSettingsFocus.current = false;
    if (settingsFocusAllowed.current) settingsButton.current?.focus();
  }, [showSettings]);
  const recoverBadge = () => {
    if (!entry || busy || textQueued || paramsPending) return;
    command("select_badge", { expectedEditRevision: entry.editRevision, operationId: progress?.operationId ?? null, badgeId });
  };
  const effectGuard = useRef(false);
  const [effectPending, setEffectPending] = useState(false);
  const pasteDisabled = busy || settingsOpen || adjustmentsOpen || textQueued || paramsPending || effectPending || !!entry?.importing;
  const pasteBadge = useCallback(() => {
    if (pasteDisabled || !entry || dialog.current?.open || submitGuard.current) return;
    setBadgeTab("image");
    command("paste_badge", { expectedEditRevision: entry.editRevision, operationId: progress?.operationId ?? null });
  }, [pasteDisabled, entry, command, progress?.operationId]);
  useEffect(() => {
    const onPaste = (event: KeyboardEvent | ClipboardEvent) => {
      if (event.defaultPrevented || pasteDisabled || dialog.current?.open) return;
      if (event.target instanceof HTMLElement && (event.target.matches("input, textarea") || event.target.isContentEditable)) return;
      if (event instanceof KeyboardEvent && (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey ||
        event.repeat || event.isComposing || event.key.toLowerCase() !== "v")) return;
      event.preventDefault();
      pasteBadge();
    };
    window.addEventListener("keydown", onPaste);
    // The native Edit menu can deliver Paste directly to the WebView.
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onPaste);
      window.removeEventListener("paste", onPaste);
    };
  }, [pasteBadge, pasteDisabled]);
  const changeEffect = async (effect: Effect | "toggleBackground") => {
    if (effectGuard.current || busy || paramsPending || !entry) return;
    effectGuard.current = true;
    setEffectPending(true);
    const { generation, session: before } = captureSession();
    clearFailure();
    const context = { expectedEditRevision: entry.editRevision, operationId: progress?.operationId ?? null };
    try {
      if (effect === "toggleBackground") {
        onParamsChange(null, true);
        await invoke("set_remove_solid_background", { ...context, enabled: !entry.badge.removeSolidBackground });
      } else {
        onParamsChange({ ...entry.params, effect }, true);
        await invoke("set_render_params", { ...context, params: { ...entry.params, effect } });
      }
      await refreshSession(generation);
    } catch (error) {
      await refreshSession(generation).catch(() => null);
      failInContext(generation, before, error);
    } finally {
      effectGuard.current = false;
      setEffectPending(false);
      onParamsChange(null, false);
    }
  };
  const commit = async (p: PreparedOperation, generation: number) => {
    if (!isCurrentSession(generation)) return;
    await invoke("commit_operation", { operationId: p.operationId, confirmationToken: p.confirmationToken });
    await refreshSession(generation);
  };
  const start = async (restore: boolean) => {
    if (submitGuard.current || busy || textQueued || paramsPending || !entry?.items.length || progress || (!restore && !previewReady) || !session) return;
    submitGuard.current = true; setSubmitting(true); clearFailure();
    const { generation } = captureSession();
    const draft = session;
    const textVersion = textEpoch.current;
    const paramsVersion = paramsEpoch.current;
    const frozenParams = { ...renderParams };
    const targetIds = entry.items.map(item => item.id);
    try {
      const action: PrepareOperation["action"] = restore ? { type: "restore" } : { type: "apply", templateId: "big-sur-light-blue", badgeId, params: frozenParams, images: await exportImages(badgeSource, frozenParams, entry.badge.opaque) };
      const latest = await refreshSession(generation);
      if (paramsVersion !== paramsEpoch.current || textVersion !== textEpoch.current || !sameDraft(draft, latest, restore)) return;
      const p = await invoke<PreparedOperation>("prepare_operation", { request: JSON.stringify({ revision: latest!.entry.revision, targetIds, action }) });
      if (!isCurrentSession(generation)) return;
      if (p.confirmationToken) await refreshSession(generation);
      else await commit(p, generation);
    } catch (error) {
      failInContext(generation, draft, error);
      await refreshSession(generation).catch(() => {});
    } finally {
      if (isCurrentSession(generation)) { submitGuard.current = false; setSubmitting(false); }
    }
  };
  const recover = async (mode: "retry_failed" | "continue_pending") => {
    if (submitGuard.current || busy || textQueued || paramsPending || !progress || !session) return;
    const { generation, session: before } = captureSession();
    submitGuard.current = true; setSubmitting(true); clearFailure();
    try {
      const p = await invoke<PreparedOperation>("prepare_recovery", { operationId: progress.operationId, expectedRevision: session.entry.revision, mode });
      if (!isCurrentSession(generation)) return;
      if (p.confirmationToken) await refreshSession(generation);
      else await commit(p, generation);
    } catch (error) {
      failInContext(generation, before, error);
      await refreshSession(generation).catch(() => {});
    } finally {
      if (isCurrentSession(generation)) { submitGuard.current = false; setSubmitting(false); }
    }
  };
  const confirm = async (cancel: boolean) => {
    if (!prepared || submitGuard.current) return;
    const { generation, session: before } = captureSession();
    submitGuard.current = true; setSubmitting(true); clearFailure();
    try {
      if (cancel) { await invoke("cancel_prepared", { operationId: prepared.operationId }); await refreshSession(generation); }
      else await commit(prepared, generation);
    } catch (error) { failInContext(generation, before, error); }
    finally { if (isCurrentSession(generation)) { submitGuard.current = false; setSubmitting(false); } }
  };
  const effectOptions = (tab: "image" | "text") => (["engraved", "original"] as const).map(effect =>
    <label key={effect}><input type="radio" name={`${tab}-badge-effect`} value={effect}
      checked={renderParams.effect === effect} disabled={!entry?.badge.effects.includes(effect)}
      aria-describedby={effect === "engraved" && entry?.badge.opaque ? "badge-opaque-hint" : undefined}
      onChange={() => void changeEffect(effect)} />{t(`badge.effect.${effect}`)}</label>);
  const name = (path: string) => path.substring(path.lastIndexOf("/") + 1) || path;
  return (
    <main className="panel">
      <header className="panel-header" hidden={showSettings}>
        <h1>{t("app.name")}</h1>
        <button ref={settingsButton} className="quiet settings-button" disabled={blockSettings} aria-label={t("settings.title")} onClick={() => command("open_settings")}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" aria-hidden="true"><path d="m9 3-1 3-3 1-2 5 2 5 3 1 1 3h6l1-3 3-1 2-5-2-5-3-1-1-3Z" /><circle cx="12" cy="12" r="3" /></svg>
        </button>
      </header>
      <ShortcutSettings locale={locale} version={session?.version ?? ""} blocked={!!session && blockSettings} onOpenChange={setSettingsOpen} onClosed={() => { restoreSettingsFocus.current = true; }} appearance={appearance} language={language} onSelectLanguage={selectLanguage} />
      <div className="editor" hidden={showSettings}>
      <div className="editor-scroll">
      <section className="target card" aria-labelledby="target-heading" aria-busy={entry?.choosing || entry?.reading || entry?.checking || entry?.preparing}>
        <div className="target-overview">
        <div className="target-preview"><Preview locale={locale} source={badgeSource} badgeId={badgeId} params={renderParams} cover={entry?.badge.opaque ?? false} onReady={onPreviewReady} /><span className="sr-only">{t("preview.heading")}</span></div>
        <div className="target-info">
        <h2 id="target-heading">{t("entry.heading")}</h2>
        {entry?.items.length ? <>
          <p className="target-summary" title={entry.items.length === 1 ? entry.items[0].path : undefined}>
            {entry.items.length === 1 ? name(entry.items[0].path) : translate(locale, "entry.count", { count: entry.items.length })}
          </p>
          {entry.items.length === 1 ? <p className="target-path" title={entry.items[0].path}>{entry.items[0].path}</p> : <p className="muted">{t("preview.batch")}</p>}

        </> : <p role={finderInactiveError ? "status" : undefined} className="empty">
          {finderInactiveError ? errorMessage(locale, finderInactiveError) : t("entry.empty")}
        </p>}
        <div className="target-actions">
          <button disabled={busy || paramsPending} onClick={() => command("choose_targets")}>{t("entry.choose")}</button>
          <FolderSelectionMenu locale={locale} disabled={busy || paramsPending || showSettings} onSelect={() => command("finder_selection")} />
        </div>
        </div>
        </div>
        <div className="target-details">
        {!!entry?.items.length && <>
          <details>
            <summary>{t("entry.details")}</summary>
            {entry.items.length > 1 && <div className="target-list-actions"><button className="quiet" disabled={busy || paramsPending}
              onClick={() => command("clear_targets", { expectedRevision: entry.revision })}>{t("entry.removeAll")}</button></div>}
            <ul className="target-list">{entry.items.map((item) => <li key={item.id}>
              <div><strong>{name(item.path)}</strong><p className="path">{item.path}</p>{item.linked && <><p className="path">{translate(locale, "entry.actualPath", { path: item.actualPath })}</p><p>{t("entry.linkConfirmation")}</p></>}</div>
              <button className="quiet" disabled={busy || paramsPending} aria-label={translate(locale, "entry.removeName", { name: name(item.path) })}
                onClick={() => command("remove_target", { expectedRevision: entry.revision, targetId: item.id })}>{t("entry.remove")}</button>
            </li>)}</ul>
          </details>
        </>}
        {entry?.reading && <p role="status" className="muted">{t("entry.reading")}</p>}
        {entry?.checking && <p role="status" className="muted">{t("entry.checking")}</p>}
        {entry?.error && !finderInactiveError && !emptyError && <p role="alert" className="error">{errorMessage(locale, entry.error)}</p>}
        {!!entry?.issues.length && <ul aria-label={t("entry.invalidItems")}>{entry.issues.map((issue, index) => <li key={`${index}:${issue.path}`}><span className="path">{issue.path}</span><p role="alert">{errorMessage(locale, issue.error)}</p></li>)}</ul>}
        </div>
      </section>
      <section className="badge-section" aria-labelledby="badge-heading">
        <div className="badge-toolbar">
        <h2 id="badge-heading" className="sr-only">{t("badge.heading")}</h2>
        <div className="badge-tabs" role="tablist" aria-label={t("badge.heading")}>
          {badgeTabs.map((tab, index) => <button key={tab} id={`badge-tab-${tab}`} role="tab" aria-selected={badgeTab === tab} aria-controls={`badge-panel-${tab}`} tabIndex={badgeTab === tab ? 0 : -1}
            onClick={() => { setAdjustmentsOpen(false); setBadgeTab(tab); }} onKeyDown={event => {
              if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
              event.preventDefault();
              const next = badgeTabs[event.key === "Home" ? 0 : event.key === "End" ? badgeTabs.length - 1 : (index + (event.key === "ArrowRight" ? 1 : -1) + badgeTabs.length) % badgeTabs.length];
              setAdjustmentsOpen(false); setBadgeTab(next); document.getElementById(`badge-tab-${next}`)?.focus();
            }}>{t(`badge.tab.${tab}`)}{errorTab === tab && <><span className="badge-tab-error" aria-hidden="true" /><span className="sr-only">{t("badge.hasError")}</span></>}</button>)}
        </div>
        {session && <Adjustments locale={locale} session={session} disabled={busy || effectPending || textQueued || !!entry?.importing} refresh={refreshSession} onChange={onParamsChange} open={adjustmentsOpen} onOpenChange={setAdjustmentsOpen} />}
        </div>
        <div id="badge-panel-icon" role="tabpanel" aria-labelledby="badge-tab-icon" hidden={badgeTab !== "icon"}>
        <div className="icon-filters">
          <input type="search" aria-label={t("icons.search")} placeholder={t("icons.search")} value={query} onChange={event => setQuery(event.target.value)} />
          <select aria-label={t("icons.category")} value={category} onChange={event => setCategory(event.target.value)}>
            <option value="">{t("icons.all")}</option>
            {categories.map(id => <option key={id} value={id}>{t(`category.${id}`)}</option>)}
          </select>
        </div>
        <div className="icon-grid" role="group" aria-label={t("badge.heading")}>
          {matchingIcons.map(icon => <button key={icon.id} disabled={busy || textQueued || paramsPending} className="badge-choice" aria-pressed={badgeId === icon.id}
            title={badgeId === icon.id ? t("icons.toggleOff") : undefined}
            onClick={() => badgeId === icon.id
              ? command("clear_badge", { expectedEditRevision: entry!.editRevision, operationId: progress?.operationId ?? null })
              : command("select_badge", { expectedEditRevision: entry!.editRevision, operationId: progress?.operationId ?? null, badgeId: icon.id })}>
            <img src={thumbnails[`./assets/${icon.id}.svg`]} alt="" />{t(icon.name)}
          </button>)}
        </div>
        {matchingIcons.length === 0 && <p role="status" className="empty">{t("icons.empty")}</p>}
        </div>
        <div id="badge-panel-text" role="tabpanel" aria-labelledby="badge-tab-text" hidden={badgeTab !== "text"}>
        {session && <TextBadge locale={locale} session={session} disabled={busy || paramsPending} refresh={refreshSession} onPending={onTextPending} />}
        {textBadgeError && <div className="badge-error">
          <p role="alert" className="error">{errorMessage(locale, textBadgeError)}</p>
          {textErrorRecoverable && !!badgeId && <button disabled={busy || textQueued || paramsPending} onClick={recoverBadge}>{t("badge.recover")}</button>}
        </div>}
        {entry?.badge.text != null && entry.badge.effects.includes("original") && !entry.badgeError &&
          <fieldset className="badge-effects" disabled={busy || textQueued || paramsPending || entry.importing}>
            <legend>{t("badge.effect")}</legend>
            {effectOptions("text")}
          </fieldset>}
        {entry?.badge.text != null && <p className="muted">{translate(locale, "text.active", { text: entry.badge.text })}</p>}
        </div>
        <div id="badge-panel-image" className="image-badge" role="tabpanel" aria-labelledby="badge-tab-image" hidden={badgeTab !== "image"}>
          <div className="image-import">
            {imageBadge && badgeSource && <img className="image-thumbnail" src={badgeSource} alt={t("badge.imported")} />}
            <button aria-describedby="badge-image-hint" disabled={busy || textQueued || paramsPending || entry?.importing} onClick={() => command("choose_badge")}>{t(imageBadge ? "badge.replace" : "badge.import")}</button>
            <button className="quiet" aria-keyshortcuts="Meta+V" disabled={pasteDisabled} onClick={pasteBadge}>{t("badge.paste")}</button>
            {imageBadge && <button className="quiet" disabled={busy || textQueued || paramsPending || entry?.importing}
              onClick={() => command("clear_badge", { expectedEditRevision: entry!.editRevision, operationId: progress?.operationId ?? null })}>{t("badge.removeImage")}</button>}
          </div>
          <p id="badge-image-hint" className="muted">{t("badge.importHint")}</p>
          <fieldset className="badge-effects" disabled={!imageBadge || busy || textQueued || paramsPending || entry?.importing}>
            <legend>{t("badge.effect")}</legend>
            {imageBadge && entry && <>
              <label><input type="checkbox" checked={entry.badge.removeSolidBackground} disabled={!!entry.badgeError}
                aria-describedby="badge-background-hint" onChange={() => void changeEffect("toggleBackground")} />{t("badge.removeSolidBackground")}</label>
              <p id="badge-background-hint" className="muted">{t("badge.removeSolidBackgroundHint")}</p>
            </>}
            {effectOptions("image")}
            <p className="muted">{t(renderParams.effect === "original" ? "badge.originalHint" : "badge.engravedHint")}</p>
          </fieldset>
          {entry?.badge.opaque && <p id="badge-opaque-hint" role="status" className="muted">{t("badge.opaque")}</p>}
          {imageBadgeError && <div className="badge-error">
            <p role="alert" className="error">{errorMessage(locale, imageBadgeError)}</p>
            {!!badgeId && <button disabled={busy || textQueued || paramsPending} onClick={recoverBadge}>{t("badge.recover")}</button>}
          </div>}
        </div>
        {entry?.importing && <p role="status" className="muted">{t("badge.loading")}</p>}
      </section>
      </div>
      {(failure || progress || (prepared && !prepared.confirmationToken)) && <div className="operation-feedback">
      {failure && <p role="alert" className="error">{errorMessage(locale, failure.error)}</p>}
      {progress && <section className="card" aria-live="polite" aria-atomic="true">
        <p>{operationSummary(locale, progress)}</p>
        {progress.phase === "checking" && <p>{t("operation.checking")}</p>}
        {progress.slow && <p>{t("operation.slow")}</p>}
        {progress.items.some(item => item.status === "unknown") && <p role="alert">{t(progress.phase === "running" ? "operation.waiting" : "operation.uncertain")}</p>}
        {progress.stopped && <p>{t("operation.stopped")}</p>}
        {progress.items.filter(item => item.status === "running" || item.status === "unknown").map(item => <p className="path" key={item.targetId}>{entry?.items.find(t => t.id === item.targetId)?.path}</p>)}
        {!operationSucceeded(progress) && <details><summary>{t("operation.details")}</summary><ul className="operation-results">{progress.items.map(item => <li key={item.targetId}>
          <p className="path">{entry?.items.find(t => t.id === item.targetId)?.path}</p><p>{t(`operation.${item.status}`)}</p>
          {item.error && <p className="error">{errorMessage(locale, item.error)}</p>}
        </li>)}</ul></details>}
      </section>}
      {prepared && !prepared.confirmationToken && <button disabled={submitting} onClick={() => void confirm(true)}>{t("operation.cancel")}</button>}
      </div>}
      <footer className="action-bar">
        {operation?.canStop && <button disabled={submitting} onClick={() => command("stop_operation", { operationId: progress!.operationId })}>{t("operation.stop")}</button>}
        {operation?.canRetry && <button disabled={busy || textQueued || paramsPending} onClick={() => void recover("retry_failed")}>{t("operation.retry")}</button>}
        {operation?.canContinue && <button disabled={busy || textQueued || paramsPending} onClick={() => void recover("continue_pending")}>{t("operation.continue")}</button>}
        {!progress && <>
        <button className="quiet" disabled={busy || textQueued || paramsPending || entry?.importing || !entry?.items.length || !!progress} onClick={() => void start(true)}>{t("operation.restore")}</button>
        <button className="primary" disabled={busy || !entry?.items.length || !previewReady || !!progress} onClick={() => void start(false)}>{t("apply.action")}</button>
        </>}
      </footer>
      </div>
      <dialog ref={dialog} aria-labelledby="confirm-title" aria-describedby="confirm-warning confirm-count" onCancel={event => { event.preventDefault(); void confirm(true); }}>
        <h2 id="confirm-title">{t(prepared?.restore ? "operation.confirmRestore" : "operation.confirmApply")}</h2>
        <div id="confirm-warning">{(prepared?.restore || !!prepared?.overwriteTargetIds.length) && <p>{t(prepared?.restore ? "operation.restoreWarning" : "operation.overwriteWarning")}</p>}</div>
        <p id="confirm-count">{translate(locale, "operation.confirmCount", { total: prepared?.targetIds.length ?? 0 })}</p>
        <ul className="confirmation-targets">{prepared?.targetIds.map(id => {
          const target = entry?.items.find(item => item.id === id);
          return <li key={id}><p className="path">{target?.path}</p>
            {!prepared.restore && prepared.overwriteTargetIds.includes(id) && <p>{t("operation.overwrite")}</p>}
            {target && target.path !== target.actualPath && <p className="path">{translate(locale, "operation.actualPath", { path: target.actualPath })}</p>}
          </li>;
        })}</ul>
        {failure && <p role="alert" className="error">{errorMessage(locale, failure.error)}</p>}
        <div className="target-actions"><button autoFocus disabled={submitting} onClick={() => void confirm(true)}>{t("operation.cancel")}</button><button className="primary" disabled={submitting} onClick={() => void confirm(false)}>{t("operation.confirm")}</button></div>
      </dialog>
    </main>
  );
}
