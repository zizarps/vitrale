import { appWindow, call, listen } from "./api";
import { button, card, h, icon, run, status } from "./dom";
import { clean } from "./pages/clean";
import { games } from "./pages/games";
import { history } from "./pages/history";
import { optimize } from "./pages/optimize";
import { overview } from "./pages/overview";
import type { Page } from "./pages/page";
import { settings } from "./pages/settings";
import { startup } from "./pages/startup";
import { Surface } from "./surface";
import { errorText, loadTexts, t } from "./text";

const PAGES: [name: string, icon: string, page: Page][] = [
  ["overview", "widget-5", overview],
  ["optimize", "tuning-2", optimize],
  ["clean", "trash-bin-minimalistic", clean],
  ["startup", "rocket-2", startup],
  ["games", "gamepad", games],
  ["history", "history", history],
  [
    "settings",
    "settings",
    settings((config, name) => {
      if (name === "interface.transparency") surface.setTransparency(config.interface.transparency);
      if (name === "language") void loadTexts().then(() => build("settings"));
    }),
  ],
];

const app = document.querySelector<HTMLElement>("#app")!;
const surface = new Surface();
let leave: (() => void) | void;

function drawing(path: string, size: number, name: string): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", `0 0 ${size} ${size}`);
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", name);
  const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
  line.setAttribute("d", path);
  svg.append(line);
  return svg;
}

function titleBar(): HTMLElement {
  const control = (name: string, path: string, action: () => Promise<void>) =>
    h(
      "button",
      { type: "button", "aria-label": t(`ui.window.${name}`), click: () => void action() },
      drawing(path, 10, "control"),
    );
  return h(
    "div",
    { class: "title-bar", "data-tauri-drag-region": "" },
    control("minimize", "M0 5h10", () => appWindow().minimize()),
    control("maximize", "M.5.5h9v9h-9z", () => appWindow().toggleMaximize()),
    control("close", "M0 0l10 10M10 0L0 10", () => appWindow().close()),
  );
}

/** Offers the new version above the overview, if it is ready. */
async function offerUpdate(): Promise<void> {
  const version = await call("update_ready");
  const main = document.querySelector("main");
  const shown = app.querySelector('[data-page="overview"][aria-current]');
  document.querySelector("#update")?.remove();
  if (!version || !main || !shown) return;
  const message = status();
  const notice = card(t("ui.update.ready", { version }), t("ui.update.hint"));
  notice.id = "update";
  const restart = button(t("ui.update.restart"), () =>
    run(notice, message, async () => {
      await call("update_restart");
    }),
  );
  notice.append(h("div", { class: "actions" }, restart, message));
  main.prepend(notice);
  surface.observe();
}

function open(name: string, main: HTMLElement, bar: HTMLElement): void {
  const found = PAGES.find(([id]) => id === name);
  if (!found) return;
  leave?.();
  main.replaceChildren();
  main.scrollTop = 0;
  main.setAttribute("aria-label", t(`ui.nav.${name}`));
  for (const button of bar.querySelectorAll("button")) {
    if (button.dataset.page === name) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  leave = found[2](main);
  surface.observe();
  if (name === "overview") void offerUpdate();
}

/** Builds everything again, for example in another language. */
function build(page: string): void {
  const main = h("main", { tabindex: "-1", scroll: () => surface.schedule() });
  // A ring with a rising mark. Provisional, like the icon of the application.
  const logo = drawing(
    "M16 2a14 14 0 1 0 14 14h-4a10 10 0 1 1-10-10zM20 2h10v10h-4V8.8L17.4 17.4l-2.8-2.8L23.2 6H20z",
    32,
    "logo",
  );
  logo.setAttribute("fill", "currentColor");
  const bar = h("nav", { class: "side-bar", "data-glass": "bar", "aria-label": t("ui.nav") }, logo);
  for (const [name, drawn] of PAGES) {
    bar.append(
      h(
        "button",
        {
          type: "button",
          "data-page": name,
          "aria-label": t(`ui.nav.${name}`),
          click: () => open(name, main, bar),
        },
        icon(drawn),
        icon(drawn, true),
      ),
    );
  }
  app.replaceChildren(titleBar(), bar, main);
  open(page, main, bar);
}

try {
  const [config] = await Promise.all([call("get_config"), loadTexts()]);
  surface.setTransparency(config.interface.transparency);
  await listen("update_ready", () => void offerUpdate());
  build("overview");
} catch (error) {
  app.textContent = errorText(error);
}
