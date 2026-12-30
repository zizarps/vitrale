import { call } from "../api";
import { card, h, run, status, toggle } from "../dom";
import { t } from "../text";
import type { Page } from "./page";

export const startup: Page = (main) => {
  const message = status();
  const list = h("ul", { class: "list" });
  const page = card(t("ui.startup.title"), t("ui.startup.hint"), list, message);

  async function load(): Promise<void> {
    const entries = await call("startup_entries");
    list.replaceChildren(
      ...(entries.length === 0
        ? [h("li", {}, t("ui.startup.none"))]
        : entries.map((entry) => {
            const control = toggle(entry.name, entry.enabled, (enabled) =>
              run(page, message, async () => {
                message.show("");
                try {
                  await call("set_startup", { id: entry.id, enabled });
                } finally {
                  // Shows what the system has, also after an error.
                  await load();
                }
              }),
            );
            control.disabled = !entry.can_change;
            return h(
              "li",
              {},
              h(
                "div",
                { class: "main" },
                h("strong", {}, entry.name),
                h("p", { class: "path", title: entry.command }, entry.command),
                !entry.can_change && h("p", {}, t("startup.needs_admin")),
              ),
              control,
            );
          })),
    );
  }

  main.append(page);
  void run(page, message, load);
};
