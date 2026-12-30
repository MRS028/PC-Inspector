import { create } from "zustand";
import { api } from "@/ipc/client";
import type { PhysicalCheck } from "@/ipc/model";
import { notifyError } from "./notifications";

/** The inspection in progress. Survives a restart, and is cleared by "Start new inspection". */
export interface Draft {
  checks: Partial<Record<string, PhysicalCheck>>;
  notes: string;
}

export const EMPTY_DRAFT: Draft = { checks: {}, notes: "" };

interface State {
  draft: Draft;
  loaded: boolean;
  change: (change: Partial<Draft>) => void;
  setCheck: (check: Omit<PhysicalCheck, "at">) => void;
  reset: () => void;
}

let timer: ReturnType<typeof setTimeout> | undefined;

function persist(draft: Draft) {
  clearTimeout(timer);
  timer = setTimeout(() => void api.saveDraft(draft).catch(notifyError), 400);
}

export const useDraft = create<State>((set, get) => ({
  draft: EMPTY_DRAFT,
  loaded: false,
  change: (change) => {
    const draft = { ...get().draft, ...change };
    set({ draft });
    persist(draft);
  },
  setCheck: (check) =>
    get().change({
      checks: { ...get().draft.checks, [check.id]: { ...check, at: new Date().toISOString() } },
    }),
  reset: () => get().change(EMPTY_DRAFT),
}));

export async function loadDraft() {
  try {
    const saved = await api.getDraft();
    if (typeof saved === "object" && saved !== null) {
      useDraft.setState({ draft: { ...EMPTY_DRAFT, ...(saved as Partial<Draft>) } });
    }
  } catch (error) {
    notifyError(error);
  } finally {
    useDraft.setState({ loaded: true });
  }
}
