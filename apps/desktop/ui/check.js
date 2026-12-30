"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const show = (id, value) => {
  document.getElementById(id).textContent = JSON.stringify(value, null, 2);
};

(async () => {
  try {
    await listen("snapshot", ({ payload }) =>
      show("live", { cpu: payload.cpu.usage_percent, memory: payload.memory }),
    );
    await invoke("monitor_start");
    document.addEventListener("visibilitychange", () =>
      invoke(document.hidden ? "monitor_pause" : "monitor_resume"),
    );
    show("info", {
      system: await invoke("system_info"),
      optimizations: await invoke("optimizations"),
    });
  } catch (error) {
    show("info", error);
  }
})();
