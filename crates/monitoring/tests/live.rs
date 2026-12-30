//! Samples the machine running the tests. Read-only.

use std::sync::mpsc;
use std::thread::sleep;
use std::time::Duration;

use optimizer_monitoring::{Monitor, Sampler, SamplerOptions, capabilities};
use optimizer_shared::{Reading, UnavailableReason};

const OPTIONS: SamplerOptions = SamplerOptions {
    top_processes: 5,
    nvidia_sensors: false,
};

#[test]
fn second_sample_has_rates() {
    let mut sampler = Sampler::new(OPTIONS).expect("sampler");
    let first = sampler.sample();
    assert_eq!(
        first.cpu.usage_percent.reason(),
        Some(UnavailableReason::NotYetSampled)
    );
    assert!(first.cpu.per_core_percent.is_empty());

    sleep(Duration::from_millis(400));
    let second = sampler.sample();
    let usage = second.cpu.usage_percent.value().expect("cpu usage");
    assert!((0.0..=100.0).contains(usage));
    assert!(!second.cpu.per_core_percent.is_empty());
    assert!(second.memory.used_bytes <= second.memory.total_bytes);
    assert!(second.process_count > 1);
    assert_eq!(second.top_processes.len(), 5);
    assert!(second.timestamp_ms > first.timestamp_ms);
    for gpu in &second.gpus {
        if let Some(usage) = gpu.usage_percent.value() {
            assert!((0.0..=100.0).contains(usage));
        }
    }
}

#[test]
fn own_process_is_listed_with_its_path() {
    let mut sampler = Sampler::new(OPTIONS).expect("sampler");
    let processes = sampler.processes();
    let own = processes
        .iter()
        .find(|process| process.pid == std::process::id())
        .expect("own process");
    // The program may have been started through a link.
    let listed = own.executable.as_deref().expect("path");
    let expected = std::env::current_exe().expect("current executable");
    assert_eq!(
        std::fs::canonicalize(listed).expect("listed path"),
        std::fs::canonicalize(expected).expect("expected path")
    );
}

#[test]
fn capabilities_come_from_measurements() {
    let mut sampler = Sampler::new(OPTIONS).expect("sampler");
    sampler.sample();
    sleep(Duration::from_millis(300));
    let found = capabilities(&sampler.sample(), false);
    assert_eq!(found[0].state, Reading::available(true));
}

#[test]
fn monitor_pauses_resumes_and_stops() {
    let (sender, receiver) = mpsc::channel();
    let monitor = Monitor::start(OPTIONS, Duration::from_millis(1), move |snapshot| {
        let _ = sender.send(snapshot.timestamp_ms);
    })
    .expect("monitor");
    let wait = Duration::from_secs(20);

    // One millisecond was requested; the minimum interval applies.
    let first = receiver.recv_timeout(wait).expect("first sample");
    let second = receiver.recv_timeout(wait).expect("second sample");
    assert!(second - first >= 200, "{}", second - first);

    monitor.pause();
    // A sample may already be in progress.
    sleep(Duration::from_millis(600));
    while receiver.try_recv().is_ok() {}
    assert!(receiver.recv_timeout(Duration::from_millis(700)).is_err());

    monitor.resume();
    receiver.recv_timeout(wait).expect("sample after resuming");

    drop(monitor);
    while receiver.try_recv().is_ok() {}
    assert_eq!(receiver.recv(), Err(mpsc::RecvError));
}

#[test]
fn a_busy_thread_uses_about_one_core() {
    let mut sampler = Sampler::new(OPTIONS).expect("sampler");
    sampler.processes();
    let end = std::time::Instant::now() + Duration::from_millis(1_500);
    while std::time::Instant::now() < end {
        std::hint::spin_loop();
    }
    let processes = sampler.processes();
    let own = processes
        .iter()
        .find(|process| process.pid == std::process::id())
        .expect("own process");
    let cores = std::thread::available_parallelism().expect("cores").get() as f32;
    let used = own.cpu_percent.value().expect("cpu") * cores / 100.0;
    // The other tests share the process, so only the lower bound is tight.
    assert!((0.5..=4.0).contains(&used), "{used} cores");
}
