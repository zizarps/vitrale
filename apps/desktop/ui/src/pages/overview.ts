import type { Snapshot } from "../../../../../contracts/typescript/Snapshot";
import type { SystemInfo } from "../../../../../contracts/typescript/SystemInfo";
import { call, listen } from "../api";
import { button, card, h, run, status } from "../dom";
import { bytes, errorText, localized, percent, reading, t } from "../text";
import type { Page } from "./page";

function metric(label: string) {
  const value = h("div", { class: "value" }, "…");
  const detail = h("p", {}, "\u00a0");
  const element = h("section", { class: "card metric", "data-glass": "card" }, h("p", {}, label), value, detail);
  return {
    element,
    show(text: string, more: string) {
      value.textContent = text;
      detail.textContent = more;
      detail.title = more;
    },
  };
}

export const overview: Page = (main) => {
  const cpu = metric(t("label.processor"));
  const memory = metric(t("label.memory"));
  const gpu = metric(t("label.gpu"));
  const disk = metric(t("ui.overview.disk"));
  const message = status();
  const findings = h("ul", { class: "list plain" });
  const processes = h("ul", { class: "list plain" });
  let info: SystemInfo | undefined;

  function show(sample: Snapshot): void {
    const { usage_percent, frequency_mhz } = sample.cpu;
    cpu.show(
      usage_percent.status === "available" ? percent(usage_percent.value) : "–",
      usage_percent.status === "available"
        ? reading(frequency_mhz, (mhz) => `${(mhz / 1000).toFixed(2)} GHz`)
        : reading(usage_percent, percent),
    );
    const { used_bytes, total_bytes } = sample.memory;
    memory.show(
      percent((used_bytes / total_bytes) * 100),
      t("ui.used_of", { used: bytes(used_bytes), total: bytes(total_bytes) }),
    );
    // The busiest adapter that reports its use.
    let busiest: { value: number; id: string } | undefined;
    for (const { usage_percent: usage, adapter_id: id } of sample.gpus) {
      if (usage.status === "available" && usage.value >= (busiest?.value ?? 0)) {
        busiest = { value: usage.value, id };
      }
    }
    const first = sample.gpus[0]?.usage_percent;
    if (busiest) {
      const name = info?.gpus.find(({ adapter_id }) => adapter_id === busiest.id)?.name;
      gpu.show(percent(busiest.value), name ?? "\u00a0");
    } else {
      gpu.show("–", first ? reading(first, percent) : t("reason.not_exposed_by_hardware"));
    }
    processes.replaceChildren(
      ...sample.top_processes.map((process) =>
        h(
          "li",
          {},
          h("span", { class: "path" }, process.name),
          h("span", { class: "muted" }, `${reading(process.cpu_percent, percent)} · ${bytes(process.memory_bytes)}`),
        ),
      ),
    );
  }

  const diagnosis = card(
    t("ui.overview.diagnosis"),
    t("ui.overview.diagnosis_hint"),
    findings,
    h("div", { class: "actions" }, button(t("ui.overview.analyze"), () => analyze()), message),
  );

  async function analyze(): Promise<void> {
    await run(diagnosis, message, async () => {
      message.show("");
      const found = await call("diagnose");
      findings.replaceChildren(
        ...(found.length === 0
          ? [h("li", {}, t("diagnosis.none"))]
          : found.map((finding) =>
              h(
                "li",
                {},
                h("span", {}, localized(finding.message)),
                h("span", { class: "muted" }, t(`severity.${finding.severity}`)),
              ),
            )),
      );
    });
  }

  main.append(
    h("div", { class: "row-of-cards" }, cpu.element, memory.element, gpu.element, disk.element),
    h(
      "div",
      { class: "row-of-cards wide" },
      diagnosis,
      card(t("label.processes"), t("ui.overview.processes_hint"), processes),
    ),
  );

  let left = false;
  let stop: (() => void) | undefined;
  const visibility = () => {
    void call(document.hidden ? "monitor_pause" : "monitor_resume");
  };
  document.addEventListener("visibilitychange", visibility);

  async function start(): Promise<void> {
    const unlisten = await listen("snapshot", show);
    if (left) return unlisten();
    stop = unlisten;
    info = await call("system_info");
    // The fullest volume is the one that matters.
    const volume = info.volumes
      .filter(({ total_bytes }) => total_bytes > 0)
      .sort((a, b) => a.available_bytes / a.total_bytes - b.available_bytes / b.total_bytes)[0];
    if (volume) {
      disk.show(
        percent((1 - volume.available_bytes / volume.total_bytes) * 100),
        t("ui.overview.free", {
          volume: volume.mount_point,
          free: bytes(volume.available_bytes),
        }),
      );
    } else {
      disk.show("–", t("reason.query_failed"));
    }
    if (!left) await call("monitor_start");
  }
  start().catch((error: unknown) => message.show(errorText(error)));
  void analyze();

  return () => {
    left = true;
    stop?.();
    document.removeEventListener("visibilitychange", visibility);
    void call("monitor_pause");
  };
};
