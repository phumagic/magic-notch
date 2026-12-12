import vi from "./vi.json";
import en from "./en.json";

const dicts: Record<string, Record<string, string>> = { vi, en };
export const i18n = $state({ lang: "vi" });

export function t(key: string): string {
  return dicts[i18n.lang]?.[key] ?? dicts.vi[key] ?? key;
}
