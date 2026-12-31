import { create } from "zustand";
import { api } from "@/ipc/client";
import type { Deal, InspectionInput, PhysicalCheck } from "@/ipc/model";
import { notifyError } from "./notifications";

/** The inspection in progress. Survives a restart, and is cleared by "Start new inspection". */
export interface Draft {
  checks: Partial<Record<string, PhysicalCheck>>;
  notes: string;
  label: string;
  deal: Deal;
  /** The open step of the guided check. */
  step: number;
}

export const EMPTY_DRAFT: Draft = {
  checks: {},
  notes: "",
  label: "",
  deal: {
    condition: "used",
    usage: "everyday",
    price: null,
    reference_price: null,
    currency: "BDT",
    warranty_months: null,
    claims: { processor: "", memory_gb: null, ssd_gb: null, graphics: "" },
  },
  step: 0,
};

export const toInput = (draft: Draft): InspectionInput => ({
  label: draft.label,
  notes: draft.notes,
  deal: draft.deal,
  physical: Object.values(draft.checks).filter((c) => c !== undefined),
});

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
      const draft = saved as Partial<Draft>;
      // A draft of an older version has no claims.
      useDraft.setState({ draft: { ...EMPTY_DRAFT, ...draft, deal: { ...EMPTY_DRAFT.deal, ...draft.deal } } });
    }
  } catch (error) {
    notifyError(error);
  } finally {
    useDraft.setState({ loaded: true });
  }
}
