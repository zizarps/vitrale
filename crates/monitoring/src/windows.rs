//! Windows performance counters (PDH), read without administrator rights.

use std::collections::HashMap;
use std::mem::size_of;

use optimizer_shared::{GpuSample, Reading, UnavailableReason};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT, PDH_FMT_COUNTERVALUE,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW,
};
use windows::core::{PCWSTR, w};

/// `PDH_FMT_NOCAP100` from pdh.h, missing in the bindings.
const PDH_FMT_NOCAP100: u32 = 0x8000;
/// Performance can exceed the nominal frequency, so the value must not be capped.
const DOUBLE_UNCAPPED: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100);

pub(crate) struct Counters {
    query: PDH_HQUERY,
    cpu_performance: Option<PDH_HCOUNTER>,
    cpu_nominal_mhz: Option<PDH_HCOUNTER>,
    page_file: Option<PDH_HCOUNTER>,
    gpu_engines: Option<PDH_HCOUNTER>,
    gpu_dedicated: Option<PDH_HCOUNTER>,
    gpu_shared: Option<PDH_HCOUNTER>,
}

impl Counters {
    pub(crate) fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: a null data source means live data; `query` receives the handle.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &raw mut query) };
        if status != 0 {
            tracing::warn!(status, "performance counters are not available");
            return None;
        }
        let add = |path: PCWSTR| {
            let mut counter = PDH_HCOUNTER::default();
            // SAFETY: the query is open and `path` is a static, terminated string.
            let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &raw mut counter) };
            if status != 0 {
                tracing::info!(status, "a performance counter is missing");
            }
            (status == 0).then_some(counter)
        };
        Some(Self {
            query,
            cpu_performance: add(w!(
                r"\Processor Information(_Total)\% Processor Performance"
            )),
            cpu_nominal_mhz: add(w!(r"\Processor Information(_Total)\Processor Frequency")),
            page_file: add(w!(r"\Paging File(_Total)\% Usage")),
            gpu_engines: add(w!(r"\GPU Engine(*)\Utilization Percentage")),
            gpu_dedicated: add(w!(r"\GPU Adapter Memory(*)\Dedicated Usage")),
            gpu_shared: add(w!(r"\GPU Adapter Memory(*)\Shared Usage")),
        })
    }

    pub(crate) fn collect(&self) -> bool {
        // SAFETY: the query stays open for the lifetime of `self`.
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }

    /// Nominal frequency scaled by the measured performance, as Task Manager does.
    pub(crate) fn cpu_frequency_mhz(&self) -> Option<u64> {
        let performance = scalar(self.cpu_performance?)?;
        let nominal = scalar(self.cpu_nominal_mhz?)?;
        Some((nominal * performance / 100.0).round() as u64)
    }

    /// Used share of the page file, 0 to 1.
    pub(crate) fn page_file_share(&self) -> Option<f64> {
        Some((scalar(self.page_file?)? / 100.0).clamp(0.0, 1.0))
    }

    pub(crate) fn gpus(&self, adapters: &[String]) -> Vec<GpuSample> {
        let engines = busiest_engine(&array(self.gpu_engines));
        let dedicated = adapter_memory(&array(self.gpu_dedicated));
        let shared = adapter_memory(&array(self.gpu_shared));
        let reason = |counter: Option<PDH_HCOUNTER>| {
            if counter.is_some() {
                UnavailableReason::NotYetSampled
            } else {
                // The GPU counters need a WDDM 2.0 driver.
                UnavailableReason::NotExposedByHardware
            }
        };
        adapters
            .iter()
            .map(|id| GpuSample {
                adapter_id: id.clone(),
                usage_percent: Reading::from_option(
                    engines.get(id).copied(),
                    reason(self.gpu_engines),
                ),
                dedicated_used_bytes: Reading::from_option(
                    dedicated.get(id).copied(),
                    reason(self.gpu_dedicated),
                ),
                shared_used_bytes: Reading::from_option(
                    shared.get(id).copied(),
                    reason(self.gpu_shared),
                ),
            })
            .collect()
    }
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `open` and is closed once, with its counters.
        unsafe { PdhCloseQuery(self.query) };
    }
}

const fn is_valid(status: u32) -> bool {
    matches!(status, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA)
}

fn scalar(counter: PDH_HCOUNTER) -> Option<f64> {
    let mut value = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: the counter belongs to an open query and `value` is a valid output.
    let status =
        unsafe { PdhGetFormattedCounterValue(counter, DOUBLE_UNCAPPED, None, &raw mut value) };
    if status != 0 || !is_valid(value.CStatus) {
        return None;
    }
    // SAFETY: the double format was requested, so that member of the union is the active one.
    Some(unsafe { value.Anonymous.doubleValue })
}

fn array(counter: Option<PDH_HCOUNTER>) -> Vec<(String, f64)> {
    let Some(counter) = counter else {
        return Vec::new();
    };
    let mut bytes = 0;
    let mut count = 0;
    // SAFETY: a null buffer with size zero asks for the required size.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            DOUBLE_UNCAPPED,
            &raw mut bytes,
            &raw mut count,
            None,
        )
    };
    if status != PDH_MORE_DATA {
        return Vec::new();
    }

    // The buffer holds the items followed by their names. Allocating whole
    // items guarantees the alignment the structure needs.
    let items = (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
    let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); items];
    // SAFETY: the buffer is at least `bytes` long and correctly aligned.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            DOUBLE_UNCAPPED,
            &raw mut bytes,
            &raw mut count,
            Some(buffer.as_mut_ptr()),
        )
    };
    if status != 0 {
        return Vec::new();
    }
    buffer
        .iter()
        .take(count as usize)
        .filter(|item| is_valid(item.FmtValue.CStatus))
        .filter_map(|item| {
            // SAFETY: on success each name is a terminated string inside `buffer`,
            // which is still alive, and the double member is the active one.
            unsafe {
                Some((
                    item.szName.to_string().ok()?,
                    item.FmtValue.Anonymous.doubleValue,
                ))
            }
        })
        .collect()
}

/// Extracts `luid_0x…_0x…` in the lowercase form used by `GpuInfo::adapter_id`.
fn adapter_id(instance: &str) -> Option<String> {
    let start = instance.find("luid_")?;
    let end = instance[start..].find("_phys")? + start;
    Some(instance[start..end].to_ascii_lowercase())
}

/// Adds the processes sharing each engine and keeps the busiest engine.
///
/// Engines work in parallel, so adding them would exceed 100 %.
fn busiest_engine(instances: &[(String, f64)]) -> HashMap<String, f32> {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in instances {
        if let Some(start) = name.find("luid_") {
            *engines.entry(&name[start..]).or_default() += value;
        }
    }
    let mut adapters = HashMap::new();
    for (engine, value) in engines {
        if let Some(id) = adapter_id(engine) {
            let busiest = adapters.entry(id).or_insert(0.0_f32);
            *busiest = busiest.max(crate::rate::percent(value as f32));
        }
    }
    adapters
}

fn adapter_memory(instances: &[(String, f64)]) -> HashMap<String, u64> {
    let mut adapters = HashMap::new();
    for (name, value) in instances {
        if let Some(id) = adapter_id(name) {
            *adapters.entry(id).or_insert(0) += value.max(0.0) as u64;
        }
    }
    adapters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instances(values: &[(&str, f64)]) -> Vec<(String, f64)> {
        values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), *value))
            .collect()
    }

    #[test]
    fn engines_are_not_added_together() {
        let usage = busiest_engine(&instances(&[
            (
                "pid_1_luid_0x00000000_0x0000ABCD_phys_0_eng_0_engtype_3D",
                40.0,
            ),
            (
                "pid_2_luid_0x00000000_0x0000ABCD_phys_0_eng_0_engtype_3D",
                30.0,
            ),
            (
                "pid_1_luid_0x00000000_0x0000ABCD_phys_0_eng_1_engtype_Copy",
                60.0,
            ),
            (
                "pid_1_luid_0x00000000_0x00001234_phys_0_eng_0_engtype_3D",
                5.0,
            ),
        ]));
        assert_eq!(usage["luid_0x00000000_0x0000abcd"], 70.0);
        assert_eq!(usage["luid_0x00000000_0x00001234"], 5.0);
    }

    #[test]
    fn memory_is_read_per_adapter() {
        let memory = adapter_memory(&instances(&[
            ("luid_0x00000000_0x0000ABCD_phys_0", 1024.0),
            ("unexpected", 7.0),
        ]));
        assert_eq!(memory.len(), 1);
        assert_eq!(memory["luid_0x00000000_0x0000abcd"], 1024);
    }
}
