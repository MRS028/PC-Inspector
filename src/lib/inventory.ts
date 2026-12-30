import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { api } from "@/ipc/client";
import { toInput, useDraft } from "./draft";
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

/** This computer with everything entered so far, including the assessment. Follows changes of the draft. */
export function useCurrentDocument() {
  const { draft, loaded } = useDraft();
  const [input, setInput] = useState(() => toInput(draft));
  // Waits for a pause in typing.
  useEffect(() => {
    const timer = setTimeout(() => setInput(toInput(draft)), 350);
    return () => clearTimeout(timer);
  }, [draft]);
  return useQuery({
    queryKey: ["evaluation", "document", input],
    queryFn: () => api.currentDocument(input),
    enabled: loaded,
    staleTime: Infinity,
    gcTime: 60_000,
    placeholderData: keepPreviousData,
  });
}

export function useSavedInspections() {
  return useQuery({ queryKey: ["inspections"], queryFn: api.listInspections });
}

/** Saved documents never change, so they are read once. */
export const savedInspection = (id: string) => ({
  queryKey: ["inspection", id],
  queryFn: () => api.getInspection(id),
  staleTime: Infinity,
});
