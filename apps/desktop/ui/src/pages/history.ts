import type { ChangeRecord } from "../../../../../contracts/typescript/ChangeRecord";
import { call, isErrorReport } from "../api";
import { button, card, h, run, status } from "../dom";
import { date, errorText, t } from "../text";
import { changeLines } from "./optimize";
import type { Page } from "./page";

export const history: Page = (main) => {
  const message = status();
  const list = h("ul", { class: "list" });
  const page = card(t("ui.history.title"), t("ui.history.hint"), list, message);

  /** Startup programs have no translated name: their identifier is the name. */
  function name({ subject }: ChangeRecord): string {
    const key = `optimization.${subject}.name`;
    const text = t(key);
    return text === key ? subject : text;
  }

  function restore(record: ChangeRecord, force: boolean): void {
    void run(page, message, async () => {
      try {
        await call("restore", { record: record.id, force });
        message.show(t("changes.restored", { item: name(record) }));
      } catch (error) {
        message.show(errorText(error));
        if (isErrorReport(error) && error.code === "changed_externally") {
          message.append(" ", button(t("ui.restore_anyway"), () => restore(record, true)));
        }
      }
      await load();
    });
  }

  async function load(): Promise<void> {
    const records = await call("history");
    records.sort((a, b) => b.timestamp_ms - a.timestamp_ms);
    list.replaceChildren(
      ...(records.length === 0
        ? [h("li", {}, t("changes.none"))]
        : records.map((record) =>
            h(
              "li",
              {},
              h(
                "div",
                { class: "main" },
                h("strong", {}, name(record)),
                h("p", {}, `${date(record.timestamp_ms)} · ${t(`record.${record.status}`)}`),
                h("div", { class: "muted" }, changeLines(record.changes)),
              ),
              (record.status === "applied" || record.status === "pending") &&
                button(t("ui.restore"), () => restore(record, false), {
                  "aria-label": `${t("ui.restore")}: ${name(record)}`,
                }),
            ),
          )),
    );
  }

  main.append(page);
  void run(page, message, load);
};
