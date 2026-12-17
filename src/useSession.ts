import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import type { Session } from "./contracts";
import { acceptSession, sameContext } from "./session";

export type SessionContext = {
  generation: number;
  session: Session | null;
};

/** Subscribes to backend session updates and guards async errors against stale contexts. */
export function useSession() {
  const [session, setSession] = useState<Session | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [failure, setFailure] = useState<{ error: unknown } | null>(null);
  const current = useRef<Session | null>(null);
  const epoch = useRef(0);

  const refresh = useCallback(async (generation = epoch.current) => {
    const value = await invoke<Session>("get_session");
    if (generation !== epoch.current) return null;
    const next = acceptSession(current.current, value);
    if (!sameContext(current.current, next)) setFailure(null);
    current.current = next;
    setSession(current.current);
    return current.current;
  }, []);

  useEffect(() => {
    const generation = ++epoch.current;
    const sync = () => {
      const before = current.current;
      return refresh(generation).catch((error: unknown) => {
        if (generation === epoch.current && current.current === before) setFailure({ error });
      }).finally(() => {
        if (generation === epoch.current) setLoaded(true);
      });
    };
    const listener = listen("entry-changed", sync);
    void listener.then(sync).catch((error: unknown) => {
      if (generation === epoch.current) { setFailure({ error }); setLoaded(true); }
    });
    return () => { ++epoch.current; void listener.then(unlisten => unlisten()).catch(() => {}); };
  }, [refresh]);

  const capture = useCallback((): SessionContext => ({
    generation: epoch.current,
    session: current.current,
  }), []);

  const isCurrent = useCallback((generation: number) => generation === epoch.current, []);

  const clearFailure = useCallback(() => setFailure(null), []);

  const reportFailure = useCallback((error: unknown) => setFailure({ error }), []);

  const failInContext = useCallback((generation: number, before: Session | null, error: unknown) => {
    if (generation === epoch.current && sameContext(before, current.current)) setFailure({ error });
  }, []);

  const runCommand = useCallback((name: string, args?: Record<string, unknown>) => {
    const generation = epoch.current;
    const before = current.current;
    setFailure(null);
    void invoke(name, args).then(() => refresh(generation)).catch(error => {
      failInContext(generation, before, error);
    });
  }, [refresh, failInContext]);

  return {
    session,
    loaded,
    failure,
    refresh,
    capture,
    isCurrent,
    clearFailure,
    reportFailure,
    failInContext,
    runCommand,
  };
}
