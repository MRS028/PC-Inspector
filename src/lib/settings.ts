import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { api } from "@/ipc/client";
import type { Settings } from "@/ipc/model";
import { useLanguage } from "./i18n";
import { notifyError } from "./notifications";

const KEY = ["settings"];

export function useSettings() {
  const client = useQueryClient();
  const query = useQuery({ queryKey: KEY, queryFn: api.getSettings, staleTime: Infinity });
  const mutation = useMutation({
    mutationFn: api.saveSettings,
    onMutate: (next) => {
      const previous = client.getQueryData<Settings>(KEY);
      client.setQueryData(KEY, next);
      return { previous };
    },
    onSuccess: async (saved, _next, context) => {
      client.setQueryData(KEY, saved);
      if (saved.cpu_temperature !== context.previous?.cpu_temperature) {
        await client.invalidateQueries({ queryKey: ["live"] });
        await client.invalidateQueries({ queryKey: ["evaluation"] });
      }
    },
    onError: (error, _next, context) => {
      client.setQueryData(KEY, context?.previous);
      notifyError(error);
    },
  });
  const update = (change: Partial<Settings>) => {
    const current = client.getQueryData<Settings>(KEY);
    if (current) mutation.mutate({ ...current, ...change });
  };
  return { settings: query.data, error: query.error, update };
}

/** Applies theme and language to the document. Mounted once by the shell. */
export function useApplyAppearance(settings: Settings | undefined) {
  const theme = settings?.theme ?? "system";
  const language = settings?.language ?? "en";
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && media.matches);
      document.documentElement.classList.toggle("dark", dark);
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = language;
    useLanguage.setState({ language });
  }, [language]);
}
