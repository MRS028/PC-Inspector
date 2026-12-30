import { open, save } from "@tauri-apps/plugin-dialog";

export const pickFile = async (name: string, extensions: string[]) => {
  const path = await open({ multiple: false, directory: false, filters: [{ name, extensions }] });
  return typeof path === "string" ? path : null;
};

export const pickFolder = async () => {
  const path = await open({ multiple: false, directory: true });
  return typeof path === "string" ? path : null;
};

export const pickTarget = (defaultPath: string, name: string, extension: string) =>
  save({ defaultPath, filters: [{ name, extensions: [extension] }] });

export const stamp = () => new Date().toISOString().slice(0, 10);

/** A file name that Windows accepts. */
export const fileName = (name: string) =>
  name
    // eslint-disable-next-line no-control-regex
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, " ")
    .replace(/\s+/g, " ")
    .slice(0, 80)
    .replace(/[. ]+$/, "")
    .trim() || "inspection";
