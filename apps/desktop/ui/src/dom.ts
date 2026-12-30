import icons from "solar:";
import { errorText } from "./text";

type Child = Node | string | false | null | undefined;
type Attributes = Record<string, string | boolean | ((event: Event) => void)>;

/** Creates an element. Text is always inserted as text, never as HTML. */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attributes: Attributes = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (typeof value === "function") element.addEventListener(name, value);
    else if (typeof value === "string") element.setAttribute(name, value);
    else element.toggleAttribute(name, value);
  }
  for (const child of children) if (child) element.append(child);
  return element;
}

export function icon(name: string, bold = false): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  // From the icon package, at build time.
  svg.innerHTML = icons[name]?.[bold ? 1 : 0] ?? "";
  return svg;
}

export function button(label: string, onClick: () => unknown, attributes: Attributes = {}) {
  return h("button", { type: "button", class: "button", click: onClick, ...attributes }, label);
}

export function toggle(label: string, checked: boolean, onChange: (on: boolean) => unknown) {
  const input = h("input", { type: "checkbox", role: "switch", class: "switch", "aria-label": label });
  input.checked = checked;
  input.addEventListener("change", () => onChange(input.checked));
  return input;
}

/** A glass card with its heading. */
export function card(title: string, description: string, ...children: Child[]): HTMLElement {
  return h(
    "section",
    { class: "card", "data-glass": "panel" },
    h("header", {}, h("h2", {}, title), h("p", {}, description)),
    ...children,
  );
}

/** Announces the result of an action to everyone, screen readers included. */
export function status(): HTMLElement & { show(text: string): void } {
  const element = h("p", { class: "status", role: "status" });
  return Object.assign(element, {
    show(text: string) {
      element.textContent = text;
    },
  });
}

/** Runs an action with its buttons disabled, and shows its error if it fails. */
export async function run(
  scope: HTMLElement,
  output: { show(text: string): void },
  action: () => Promise<void>,
): Promise<void> {
  if (scope.inert) return;
  scope.inert = true;
  scope.setAttribute("aria-busy", "true");
  try {
    await action();
  } catch (error) {
    output.show(errorText(error));
  } finally {
    scope.inert = false;
    scope.removeAttribute("aria-busy");
  }
}
