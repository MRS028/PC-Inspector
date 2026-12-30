import { readFileSync } from "node:fs";
import type { InspectionDocument, Inventory, Reading } from "@/ipc/model";

const read = (name: string): unknown => JSON.parse(readFileSync(`tests/fixtures/${name}.json`, "utf8"));

/** Fresh copies, so a test can change them. */
export const inventory = (name: "laptop" | "desktop" | "minimal") => read(name) as Inventory;
export const inspection = (name: "document" | "document-minimal" = "document") => read(name) as InspectionDocument;

export const available = <T>(value: T): Reading<T> => ({ state: "available", value, source: "test" });
export const missing = <T>(): Reading<T> => ({ state: "unavailable", reason: "test" });
