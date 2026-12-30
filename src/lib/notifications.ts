import { create } from "zustand";
import { toAppError } from "@/ipc/client";

export type Tone = "good" | "warn" | "bad" | "info";

export interface Notification {
  id: number;
  tone: Tone;
  title: string;
  body?: string;
  at: string;
  read: boolean;
  toast: boolean;
}

interface State {
  items: Notification[];
  dismiss: (id: number) => void;
  markRead: () => void;
  clear: () => void;
}

export const useNotifications = create<State>((set) => ({
  items: [],
  dismiss: (id) => set((s) => ({ items: s.items.map((n) => (n.id === id ? { ...n, toast: false } : n)) })),
  markRead: () => set((s) => ({ items: s.items.map((n) => ({ ...n, read: true, toast: false })) })),
  clear: () => set({ items: [] }),
}));

let nextId = 1;

export function notify(tone: Tone, title: string, body?: string) {
  const id = nextId++;
  const item: Notification = { id, tone, title, body, at: new Date().toISOString(), read: false, toast: true };
  useNotifications.setState((s) => ({ items: [item, ...s.items].slice(0, 50) }));
  if (tone !== "bad") setTimeout(() => useNotifications.getState().dismiss(id), 6000);
}

export const notifyError = (error: unknown) => {
  const { code, message } = toAppError(error);
  if (code !== "cancelled") notify("bad", message);
};
