import type {
  BatteryStateDto,
  SupportLevel,
} from "../services/contracts.ts";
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

export type NavIconName =
  | "device"
  | "performance"
  | "buttons"
  | "macros"
  | "profiles"
  | "inspector";

const SVG_NS = "http://www.w3.org/2000/svg";

export function createNavIcon(name: NavIconName): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "18");
  svg.setAttribute("height", "18");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.8");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.classList.add("nav-icon");
  svg.setAttribute("aria-hidden", "true");

  const addPath = (d: string): void => {
    const p = document.createElementNS(SVG_NS, "path");
    p.setAttribute("d", d);
    svg.appendChild(p);
  };
  const addRect = (x: number, y: number, w: number, h: number, rx = 2): void => {
    const r = document.createElementNS(SVG_NS, "rect");
    r.setAttribute("x", String(x));
    r.setAttribute("y", String(y));
    r.setAttribute("width", String(w));
    r.setAttribute("height", String(h));
    r.setAttribute("rx", String(rx));
    svg.appendChild(r);
  };

  switch (name) {
    case "device":
      addRect(7, 3, 10, 18, 5);
      addPath("M12 7v3");
      break;
    case "buttons":
      addRect(6, 3, 12, 18, 6);
      addPath("M6 10h12M12 3v7");
      break;
    case "performance":
      addPath("M4 17a8 8 0 1 1 16 0");
      addPath("M12 13l4-4");
      addPath("M12 17h.01");
      break;
    case "macros":
      addRect(3, 5, 18, 14, 2);
      addPath("M7 10h2M11 10h2M15 10h2M8 14h8");
      break;
    case "profiles":
      addPath("M4 6h10l4 4v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6z");
      addPath("M8 6v4h6V6M8 15h8");
      break;
    case "inspector":
      addPath("M4 7h16M4 12h10M4 17h16");
      addPath("M17 10l3 2-3 2");
      break;
  }
  return svg;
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
  const tagText =
    severity === "error" ? "ERRO" : severity === "warning" ? "AVISO" : "INFO";
  container.appendChild(el("span", "alert-tag", tagText));
  container.appendChild(el("span", "alert-text", message));
}

/**
 * 4-segment battery meter inspired by `YJXUI::BatteryCtrl`:
 * >=75: 4 bars, 50..74: 3 bars, 25..49: 2 bars, 1..24: 1 red bar, <=0 or unavailable: 0 bars.
 */
export function createBatteryMeter(battery: BatteryStateDto): HTMLElement {
  const wrap = el("div", "battery-meter");
  let filledBars = 0;
  let tierClass = "battery-tier-unknown";

  if (battery.status === "Valid" && battery.percentage !== null) {
    const pct = battery.percentage;
    if (pct >= 75) {
      filledBars = 4;
      tierClass = "battery-tier-high";
    } else if (pct >= 50) {
      filledBars = 3;
      tierClass = "battery-tier-high";
    } else if (pct >= 25) {
      filledBars = 2;
      tierClass = "battery-tier-mid";
    } else if (pct > 0) {
      filledBars = 1;
      tierClass = "battery-tier-low";
    }
  }

  wrap.classList.add(tierClass);
  const shell = el("div", "battery-shell");
  for (let i = 1; i <= 4; i += 1) {
    const bar = el(
      "span",
      i <= filledBars ? "battery-bar battery-bar-filled" : "battery-bar",
    );
    shell.appendChild(bar);
  }
  wrap.appendChild(shell);
  wrap.appendChild(el("span", "battery-cap"));
  return wrap;
}
