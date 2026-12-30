import type { Optimization } from "../../../../../contracts/typescript/Optimization";
import type { Profile } from "../../../../../contracts/typescript/Profile";
import type { ValueChange } from "../../../../../contracts/typescript/ValueChange";
import { call, isErrorReport } from "../api";
import { button, card, h, run, status } from "../dom";
import { errorText, t } from "../text";
import type { Page } from "./page";

export function changeLines(changes: readonly ValueChange[]): HTMLElement {
  const show = (value: string | null) => value ?? t("changes.missing_value");
  return h(
    "div",
    {},
    ...changes.map(({ target, from, to }) =>
      h("div", {}, h("code", {}, `${target}: ${show(from)} → ${show(to)}`)),
    ),
  );
}

export const optimize: Page = (main) => {
  const message = status();
  const list = h("ul", { class: "list" });
  const filters = h("div", { class: "actions", role: "group", "aria-label": t("ui.optimize.profiles") });
  let items: Optimization[] = [];
  let profiles: Profile[] = [];
  let profile: Profile | undefined;
  /** What is waiting for confirmation: one item, or every one of the profile. */
  let pending: string | undefined;

  const all = button(t("ui.optimize.apply_profile"), () => {
    pending = "*";
    render();
  });
  const page = card(
    t("ui.optimize.title"),
    t("ui.optimize.hint"),
    filters,
    list,
    h("div", { class: "actions" }, all, message),
  );

  const shown = () =>
    profile ? items.filter(({ id }) => profile?.optimizations.includes(id)) : items;
  const applicable = () => shown().filter(({ state }) => state === "not_applied");

  async function load(): Promise<void> {
    [items, profiles] = await Promise.all([call("optimizations"), call("profiles")]);
    render();
  }

  function apply(ids: string[]): void {
    void run(page, message, async () => {
      pending = undefined;
      const lines: string[] = [];
      try {
        // One after another: each one leaves its own record.
        for (const id of ids) {
          const record = await call("apply", { id });
          const item = t(`optimization.${id}.name`);
          lines.push(record ? t("ui.applied", { item }) : t("changes.already", { item }));
        }
      } catch (error) {
        lines.push(errorText(error));
      }
      message.show(lines.join(" "));
      await load();
    });
  }

  function restore(record: string, force: boolean): void {
    void run(page, message, async () => {
      try {
        const { subject } = await call("restore", { record, force });
        message.show(t("changes.restored", { item: t(`optimization.${subject}.name`) }));
      } catch (error) {
        message.show(errorText(error));
        if (isErrorReport(error) && error.code === "changed_externally") {
          message.append(" ", button(t("ui.restore_anyway"), () => restore(record, true)));
        }
      }
      await load();
    });
  }

  function confirmation(changes: readonly ValueChange[], ids: string[]): HTMLElement {
    const confirm = button(t("ui.confirm"), () => apply(ids));
    const cancel = () => {
      pending = undefined;
      render();
    };
    queueMicrotask(() => confirm.focus());
    return h("div", { class: "preview" }, changeLines(changes), confirm, button(t("ui.cancel"), cancel));
  }

  function row(item: Optimization): HTMLElement {
    const supported = item.state !== "unsupported";
    const { record } = item;
    const name = t(`optimization.${item.id}.name`);
    const notes = [t(`category.${item.category}`), t(`risk.${item.risk}`)];
    if (item.state !== "not_applied") notes.push(t(`state.${item.state}`));
    return h(
      "li",
      {},
      h(
        "div",
        { class: "main" },
        h("strong", {}, name),
        h("p", {}, t(`optimization.${item.id}.description`)),
        h("p", {}, notes.join(" · ")),
      ),
      record
        ? button(t("ui.restore"), () => restore(record, false), { "aria-label": `${t("ui.restore")}: ${name}` })
        : button(
            t("ui.apply"),
            () => {
              pending = item.id;
              render();
            },
            {
              disabled: !supported || item.state === "applied",
              "aria-label": `${t("ui.apply")}: ${name}`,
            },
          ),
      pending === item.id && confirmation(item.changes, [item.id]),
    );
  }

  function render(): void {
    filters.replaceChildren(
      ...[undefined, ...profiles].map((entry) =>
        button(
          entry ? t(`profile.${entry.id}`) : t("ui.optimize.all"),
          () => {
            profile = entry;
            pending = undefined;
            render();
          },
          { "aria-pressed": String(entry === profile) },
        ),
      ),
    );
    const waiting = applicable();
    list.replaceChildren(...shown().map(row));
    if (pending === "*") {
      list.prepend(
        h("li", {}, confirmation(waiting.flatMap(({ changes }) => changes), waiting.map(({ id }) => id))),
      );
      list.scrollTop = 0;
    }
    all.hidden = !profile;
    all.disabled = waiting.length === 0;
  }

  main.append(page);
  void run(page, message, load);
};
