import type { Optimization } from "../../../../../contracts/typescript/Optimization";
import { call, listen } from "../api";
import { button, card, h, run, status, toggle } from "../dom";
import { errorText, t } from "../text";
import type { Page } from "./page";

/** Lasts while the application is open, also on other pages. */
let watching = false;

export const games: Page = (main) => {
  const message = status();
  const list = h("ul", { class: "list" });
  const choices = h("div", { class: "actions" });
  const process = h("input", {
    class: "field",
    name: "process",
    required: true,
    autocomplete: "off",
    spellcheck: "false",
    placeholder: t("ui.games.process"),
    "aria-label": t("ui.games.process"),
  });
  const save = h("button", { type: "submit", class: "button" }, t("ui.games.add"));
  const form = h("form", { submit: add }, choices, h("div", { class: "actions" }, process, save));
  const watch = toggle(t("ui.games.watch"), watching, (on) =>
    run(page, message, async () => {
      await call(on ? "games_watch_start" : "games_watch_stop");
      watching = on;
      message.show(t(on ? "ui.games.watching" : "ui.games.stopped"));
    }),
  );
  const page = card(
    t("ui.games.title"),
    t("ui.games.hint"),
    h("label", { class: "check" }, watch, t("ui.games.watch")),
    list,
    form,
    message,
  );

  /** The watcher reads the list when it starts. */
  async function reload(): Promise<void> {
    if (watching) await call("games_watch_start");
    await load();
  }

  async function load(): Promise<void> {
    const [profiles, items] = await Promise.all([call("games"), call("optimizations")]);
    list.replaceChildren(
      ...(profiles.length === 0
        ? [h("li", { class: "muted" }, t("games.none"))]
        : profiles.map((game) =>
            h(
              "li",
              {},
              h(
                "div",
                { class: "main" },
                h("strong", {}, game.process),
                h("p", {}, game.optimizations.map((id) => t(`optimization.${id}.name`)).join(" · ")),
              ),
              button(
                t("ui.games.remove"),
                () =>
                  run(page, message, async () => {
                    await call("remove_game", { process: game.process });
                    message.show(t("games.removed", { process: game.process }));
                    await reload();
                  }),
                { "aria-label": `${t("ui.games.remove")}: ${game.process}` },
              ),
            ),
          )),
    );
    if (choices.childElementCount === 0) choices.append(...items.filter(isUsable).map(choice));
  }

  function isUsable({ state, category }: Optimization): boolean {
    return state !== "unsupported" && (category === "gaming" || category === "performance");
  }

  function choice({ id, category }: Optimization): HTMLElement {
    const box = h("input", { type: "checkbox", name: "optimization", value: id });
    box.checked = category === "gaming";
    return h("label", { class: "check" }, box, t(`optimization.${id}.name`));
  }

  function add(event: Event): void {
    event.preventDefault();
    void run(page, message, async () => {
      const optimizations = [...choices.querySelectorAll<HTMLInputElement>("input:checked")].map(
        ({ value }) => value,
      );
      if (optimizations.length === 0) return message.show(t("ui.games.choose"));
      const name = process.value.trim();
      await call("set_game", { game: { process: name, optimizations } });
      message.show(t("games.saved", { process: name }));
      process.value = "";
      await reload();
    });
  }

  main.append(page);
  void run(page, message, load);

  let left = false;
  const stops: (() => void)[] = [];
  const keep = (stop: () => void) => (left ? stop() : stops.push(stop));
  void listen("game", (event) => {
    if (event.event === "failed") {
      message.show(t("games.failed", { item: event.item, detail: event.detail }));
    } else {
      const count = event.event === "started" ? event.applied.length : event.restored.length;
      message.show(t(`games.${event.event}`, { process: event.process, count }));
    }
  }).then(keep);
  void listen("game_watch_failed", (error) => {
    watching = false;
    watch.checked = false;
    message.show(errorText(error));
  }).then(keep);
  return () => {
    left = true;
    for (const stop of stops) stop();
  };
};
