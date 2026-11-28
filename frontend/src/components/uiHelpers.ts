import type { SupportLevel } from "../services/contracts.ts";
import { formatSupportLevelLabel } from "../services/contracts.ts";

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) {
    node.className = className;
  }
  if (text !== undefined) {
    node.textContent = text;
  }
  return node;
}

export function createSupportBadge(level: SupportLevel | undefined): HTMLSpanElement {
  const effective: SupportLevel = level ?? "Unimplemented";
  const badge = el("span", `badge badge-${effective.toLowerCase()}`);
  badge.textContent = formatSupportLevelLabel(effective);
  return badge;
}

export function renderAlertBanner(
  container: HTMLElement,
  severity: "info" | "warning" | "error",
  message: string,
): void {
  container.replaceChildren();
  if (!message.trim()) {
    container.className = "alert-banner hidden";
    return;
  }
  container.className = `alert-banner alert-${severity}`;
  container.textContent = message;
}
