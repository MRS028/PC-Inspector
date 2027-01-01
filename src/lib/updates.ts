import { useQuery } from "@tanstack/react-query";
import { useSyncExternalStore } from "react";
import { create } from "zustand";
import { Channel } from "@tauri-apps/api/core";
import { api, toAppError } from "@/ipc/client";
import { notifyError } from "./notifications";
import { useSettings } from "./settings";

const HOUR = 3_600_000;

function subscribe(onChange: () => void) {
  window.addEventListener("online", onChange);
  window.addEventListener("offline", onChange);
  return () => {
    window.removeEventListener("online", onChange);
    window.removeEventListener("offline", onChange);
  };
}

/** Whether Windows reports a connection. The window itself still cannot use it: only the Rust side asks GitHub. */
const useOnline = () => useSyncExternalStore(subscribe, () => navigator.onLine);

/** Asks as soon as there is a connection, then every hour. After a failure it tries again sooner. */
export function useUpdateCheck() {
  const online = useOnline();
  const { settings } = useSettings();
  const automatic = settings?.check_updates ?? false;
  const query = useQuery({
    queryKey: ["update"],
    queryFn: api.checkUpdate,
    enabled: online && automatic,
    staleTime: HOUR / 12,
    gcTime: Infinity,
    refetchInterval: (q) => (q.state.status === "error" ? HOUR / 60 : HOUR),
    refetchIntervalInBackground: true,
    refetchOnMount: false,
  });
  return { ...query, online, automatic };
}

interface InstallState {
  /** Percent of the download, or `null` when nothing is being installed. */
  progress: number | null;
  error: string | null;
}
export const useInstall = create<InstallState>(() => ({ progress: null, error: null }));

/** Ends with a restart of the program. Only a failure or a cancelled download returns to the window. */
export async function installUpdate() {
  if (useInstall.getState().progress !== null) return;
  useInstall.setState({ progress: 0, error: null });
  const channel = new Channel<number>();
  channel.onmessage = (progress) => useInstall.setState((s) => (s.progress === null ? s : { progress }));
  try {
    await api.installUpdate(channel);
  } catch (error) {
    const { code, message } = toAppError(error);
    useInstall.setState({ progress: null, error: code === "cancelled" ? null : message });
  }
}

export const cancelUpdate = () => void api.cancelUpdate().catch(notifyError);
