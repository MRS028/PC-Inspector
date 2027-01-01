import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { api } from "@/ipc/client";
import type { DriveKind } from "@/ipc/model";
import { toInput, useDraft } from "./draft";
import { useLanguage } from "./i18n";
import { useSettings } from "./settings";

export const DRIVE_KIND: Record<DriveKind, string> = {
  hdd: "Hard disk (HDD)",
  sata_ssd: "SATA SSD",
  nvme_ssd: "NVMe SSD",
  ssd: "SSD",
  usb: "USB drive",
  memory_card: "Memory card",
  virtual: "Virtual drive",
  other: "Other",
};

/** The core writes findings and reasons in the language of the interface, so each language has its own entry. */
const useCoreLanguage = () => useLanguage((s) => s.language);

/** Static hardware data: collected once per launch, refreshed only on request. */
export function useInventory() {
  const language = useCoreLanguage();
  return useQuery({
    queryKey: ["inventory", language],
    queryFn: () => api.inventory(false, language),
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  });
}

export function useRescan() {
  const client = useQueryClient();
  const language = useCoreLanguage();
  return async () => {
    client.setQueryData(["inventory", language], await api.inventory(true, language));
    client.removeQueries({ queryKey: ["inventory"], type: "inactive" });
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
  const language = useCoreLanguage();
  return useQuery({
    queryKey: ["evaluation", "diagnostics", language],
    queryFn: () => api.runDiagnostics(language),
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  });
}

/** This computer with everything entered so far, including the assessment. Follows changes of the draft. */
export function useCurrentDocument() {
  const { draft, loaded } = useDraft();
  const language = useCoreLanguage();
  const [input, setInput] = useState(() => toInput(draft));
  // Waits for a pause in typing.
  useEffect(() => {
    const timer = setTimeout(() => setInput(toInput(draft)), 350);
    return () => clearTimeout(timer);
  }, [draft]);
  return useQuery({
    queryKey: ["evaluation", "document", language, input],
    queryFn: () => api.currentDocument(input, language),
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
