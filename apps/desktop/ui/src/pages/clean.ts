import type { CleanupReport } from "../../../../../contracts/typescript/CleanupReport";
import { call } from "../api";
import { button, card, h, icon, run, status } from "../dom";
import { bytes, t } from "../text";
import type { Page } from "./page";

export const clean: Page = (main) => {
  const message = status();
  const list = h("ul", { class: "list" });
  const footer = h("div", { class: "actions" });
  const page = card(t("ui.clean.title"), t("ui.clean.hint"), list, footer, message);
  const chosen = new Set<string>();
  let reports: CleanupReport[] = [];
  let confirming = false;

  const total = () =>
    reports.reduce((sum, { id, bytes: size }) => (chosen.has(id) ? sum + size : sum), 0);

  async function scan(): Promise<void> {
    reports = await call("scan_cleanup", { kinds: [] });
    chosen.clear();
    for (const { id, default: usual, items } of reports) if (usual && items > 0) chosen.add(id);
    render();
  }

  function row(report: CleanupReport): HTMLElement {
    const box = h("input", { type: "checkbox", id: `kind-${report.id}`, disabled: report.items === 0 });
    box.checked = chosen.has(report.id);
    box.addEventListener("change", () => {
      if (box.checked) chosen.add(report.id);
      else chosen.delete(report.id);
      confirming = false;
      renderFooter();
    });
    const notes = [
      t("cleanup.found", { count: report.items, size: bytes(report.bytes) }),
      t("ui.clean.age", { days: report.minimum_age_days }),
    ];
    if (report.skipped > 0) notes.push(t("cleanup.skipped", { count: report.skipped }));
    return h(
      "li",
      {},
      box,
      h(
        "div",
        { class: "main" },
        h("label", { for: box.id }, h("strong", {}, t(`cleanup.${report.id}.name`))),
        h("p", {}, t(`cleanup.${report.id}.description`)),
        h("p", {}, notes.join(" · ")),
      ),
    );
  }

  function renderFooter(): void {
    const size = bytes(total());
    if (!confirming) {
      const start = button(
        t("ui.clean.delete", { size }),
        () => {
          confirming = true;
          renderFooter();
        },
        { disabled: chosen.size === 0 },
      );
      start.prepend(icon("trash-bin-minimalistic"));
      footer.replaceChildren(start, button(t("ui.clean.scan"), () => run(page, message, scan)));
      return;
    }
    const cancel = button(t("ui.cancel"), () => {
      confirming = false;
      renderFooter();
    });
    footer.replaceChildren(
      h("p", { class: "status" }, t("ui.clean.irreversible", { size })),
      button(t("ui.clean.confirm"), remove),
      cancel,
    );
    // The safe answer is the one that Enter gives.
    cancel.focus();
  }

  function remove(): void {
    void run(page, message, async () => {
      confirming = false;
      const done = await call("clean", { kinds: [...chosen] });
      const freed = done.reduce((sum, report) => sum + report.bytes, 0);
      const failed = done.reduce((sum, report) => sum + report.failed, 0);
      await scan();
      message.show(
        [t("ui.clean.done", { size: bytes(freed) }), failed > 0 && t("cleanup.failed", { count: failed })]
          .filter(Boolean)
          .join(" "),
      );
    });
  }

  function render(): void {
    list.replaceChildren(
      ...(reports.length === 0 ? [h("li", {}, t("cleanup.nothing"))] : reports.map(row)),
    );
    renderFooter();
  }

  main.append(page);
  void run(page, message, scan);
};
