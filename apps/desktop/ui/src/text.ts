import type { LocalizedText } from "../../../../contracts/typescript/LocalizedText";
import type { Reading } from "../../../../contracts/typescript/Reading";
import { call, isErrorReport } from "./api";

let texts: Record<string, string> = {};

export async function loadTexts(): Promise<void> {
  texts = await call("translations");
  document.documentElement.lang = texts["ui.language_tag"] ?? "en";
}

export function t(key: string, params: Record<string, string | number> = {}): string {
  const text = texts[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (all, name: string) => String(params[name] ?? all));
}

export function localized(text: LocalizedText): string {
  return t(text.key, text.params);
}

export function errorText(error: unknown): string {
  return isErrorReport(error) ? localized(error.message) : String(error);
}

/** The value, or why there is none. Never a zero in its place. */
export function reading<T>(value: Reading<T>, show: (value: T) => string): string {
  return value.status === "available" ? show(value.value) : t(`reason.${value.reason}`);
}

export function percent(value: number): string {
  return `${value.toFixed(0)} %`;
}

/** Like the texts that come from the core, which also use a point. */
export function bytes(value: number): string {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let amount = value;
  let unit = 0;
  while (amount >= 1024 && unit < units.length - 1) {
    amount /= 1024;
    unit += 1;
  }
  return `${amount.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

export function date(timestamp: number): string {
  return new Date(timestamp).toLocaleString(document.documentElement.lang, {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
