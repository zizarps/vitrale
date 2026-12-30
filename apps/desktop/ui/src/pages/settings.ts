import type { Config } from "../../../../../contracts/typescript/Config";
import { call } from "../api";
import { card, h, run, status, toggle } from "../dom";
import { t } from "../text";
import type { Page } from "./page";

/** `changed` updates what the rest of the interface takes from the settings. */
export function settings(changed: (config: Config, name: string) => void): Page {
  return (main) => {
    const message = status();
    const list = h("ul", { class: "list" });
    const page = card(t("ui.settings.title"), t("ui.settings.hint"), list, message);

    function set(name: string, value: string): void {
      void run(page, message, async () => {
        message.show("");
        try {
          changed(await call("set_setting", { name, value }), name);
        } finally {
          await load();
        }
      });
    }

    function choice(name: string, current: string, options: [string, string][]): HTMLElement {
      const select = h("select", { class: "field", "aria-label": t(`ui.settings.${name}`) });
      for (const [value, label] of options) select.append(new Option(label, value));
      select.value = current;
      select.addEventListener("change", () => set(name, select.value));
      return select;
    }

    function row(name: string, control: HTMLElement): HTMLElement {
      return h(
        "li",
        {},
        h(
          "div",
          { class: "main" },
          h("strong", {}, t(`ui.settings.${name}`)),
          h("p", {}, t(`ui.settings.${name}.hint`)),
        ),
        control,
      );
    }

    async function load(): Promise<void> {
      const config = await call("get_config");
      const flag = (name: string, on: boolean) =>
        row(name, toggle(t(`ui.settings.${name}`), on, (value) => set(name, String(value))));
      const interval = config.monitoring.interval_ms;
      const seconds = [...new Set([500, 1000, 2000, 5000, interval])].sort((a, b) => a - b);
      list.replaceChildren(
        row(
          "language",
          choice("language", config.language, [
            ["auto", t("ui.settings.automatic")],
            ["en", "English"],
            ["es", "Español"],
            ["pt-BR", "Português (Brasil)"],
          ]),
        ),
        flag("interface.transparency", config.interface.transparency),
        row(
          "monitoring.interval_ms",
          choice(
            "monitoring.interval_ms",
            String(interval),
            seconds.map((ms) => [String(ms), `${ms / 1000} s`]),
          ),
        ),
        flag("monitoring.nvidia_sensors", config.monitoring.nvidia_sensors),
        flag("updates.automatic", config.updates.automatic),
        row(
          "logging.file",
          choice("logging.file", config.logging.file, [
            ["off", t("ui.settings.log_off")],
            ["warn", t("ui.settings.log_warn")],
            ["info", t("ui.settings.log_info")],
            ["debug", t("ui.settings.log_debug")],
          ]),
        ),
      );
    }

    main.append(page);
    void run(page, message, load);
  };
}
