import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "@/ipc/client";
import { useSettings } from "./settings";

const INVENTORY = ["inventory"];

/** Static hardware data: collected once per launch, refreshed only on request. */
export function useInventory() {
  return useQuery({ queryKey: INVENTORY, queryFn: () => api.inventory(false), staleTime: Infinity });
}

export function useRescan() {
  const client = useQueryClient();
  return async () => {
    client.setQueryData(INVENTORY, await api.inventory(true));
    await client.invalidateQueries({ queryKey: ["evaluation"] });
  };
}

/** Live values. Polls only while the calling screen is mounted and the window is visible. */
export function useLive(enabled = true) {
  const { settings } = useSettings();
  const active = enabled && settings?.live_monitoring === true;
  return useQuery({
    queryKey: ["live"],
    queryFn: api.liveSample,
    enabled: enabled && settings !== undefined,
    refetchInterval: active ? settings.refresh_ms : false,
    refetchIntervalInBackground: false,
    staleTime: 0,
    gcTime: 0,
  });
}

export function useDiagnostics() {
  return useQuery({ queryKey: ["evaluation", "diagnostics"], queryFn: api.runDiagnostics, staleTime: Infinity });
}
