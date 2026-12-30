use std::collections::HashMap;

use optimizer_shared::{ProcessInfo, ProcessNode};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

/// Order of a process list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    /// Processor use, highest first.
    Cpu,
    /// Memory, highest first.
    Memory,
    /// Combined reads and writes, highest first.
    Disk,
    /// Name, alphabetical.
    Name,
}

/// Sorts in place; ties are broken by pid so the order does not flicker.
pub fn sort_processes(processes: &mut [ProcessInfo], sort: ProcessSort) {
    let cpu = |process: &ProcessInfo| process.cpu_percent.value().copied().unwrap_or(0.0);
    let disk = |process: &ProcessInfo| {
        let rate = |reading: &optimizer_shared::Reading<u64>| reading.value().copied().unwrap_or(0);
        rate(&process.read_bytes_per_second).saturating_add(rate(&process.write_bytes_per_second))
    };
    processes.sort_by(|left, right| {
        match sort {
            ProcessSort::Cpu => cpu(right).total_cmp(&cpu(left)),
            ProcessSort::Memory => right.memory_bytes.cmp(&left.memory_bytes),
            ProcessSort::Disk => disk(right).cmp(&disk(left)),
            ProcessSort::Name => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
        }
        .then(left.pid.cmp(&right.pid))
    });
}

/// Names of the running processes, without any other data.
///
/// Linux limits these names to 15 characters.
pub fn process_names() -> Result<Vec<String>, crate::MonitorError> {
    let mut system = System::new()?;
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    Ok(system
        .processes()
        .values()
        .map(|process| process.name().to_string_lossy().into_owned())
        .collect())
}

/// Forgets parents that are gone or whose identifier was reused.
///
/// Windows keeps the original parent pid forever, so a younger, unrelated
/// process may own that number now. A real parent never starts after its child.
pub(crate) fn drop_stale_parents(processes: &mut [ProcessInfo]) {
    let started: HashMap<u32, u64> = processes
        .iter()
        .map(|process| (process.pid, process.started_at))
        .collect();
    for process in processes {
        let valid = process.parent_pid.is_some_and(|parent| {
            parent != process.pid
                && started
                    .get(&parent)
                    .is_some_and(|parent_start| *parent_start <= process.started_at)
        });
        if !valid {
            process.parent_pid = None;
        }
    }
}

/// Arranges processes under their parents, keeping the input order among siblings.
///
/// Every process appears exactly once, even if the parent links form a cycle.
pub fn build_tree(processes: Vec<ProcessInfo>) -> Vec<ProcessNode> {
    let index: HashMap<u32, usize> = processes
        .iter()
        .enumerate()
        .map(|(position, process)| (process.pid, position))
        .collect();
    let parents: Vec<Option<usize>> = processes
        .iter()
        .map(|process| process.parent_pid.and_then(|pid| index.get(&pid).copied()))
        .collect();

    let mut children = vec![Vec::new(); processes.len()];
    let mut roots = Vec::new();
    for position in 0..processes.len() {
        match parents[position] {
            Some(parent) if !in_cycle(position, &parents) => children[parent].push(position),
            _ => roots.push(position),
        }
    }

    // Parents are emitted before their children, so walking the list backwards
    // finds every subtree already complete. No recursion, so depth is not a risk.
    let mut order = roots.clone();
    let mut next = 0;
    while let Some(&position) = order.get(next) {
        order.extend(&children[position]);
        next += 1;
    }
    let mut pending: Vec<Option<ProcessInfo>> = processes.into_iter().map(Some).collect();
    let mut nodes: Vec<Option<ProcessNode>> = vec![None; pending.len()];
    for &position in order.iter().rev() {
        let subtree = children[position]
            .iter()
            .filter_map(|&child| nodes[child].take())
            .collect();
        nodes[position] = pending[position].take().map(|process| ProcessNode {
            process,
            children: subtree,
        });
    }
    roots
        .into_iter()
        .filter_map(|root| nodes[root].take())
        .collect()
}

fn in_cycle(start: usize, parents: &[Option<usize>]) -> bool {
    let mut current = parents[start];
    for _ in 0..parents.len() {
        match current {
            Some(position) if position == start => return true,
            Some(position) => current = parents[position],
            None => return false,
        }
    }
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use optimizer_shared::{Reading, UnavailableReason};

    use super::*;

    pub(crate) fn process(pid: u32, parent: Option<u32>, started_at: u64) -> ProcessInfo {
        let missing = Reading::unavailable(UnavailableReason::NotYetSampled);
        ProcessInfo {
            pid,
            parent_pid: parent,
            name: format!("process-{pid}"),
            executable: None,
            cpu_percent: Reading::available(pid as f32),
            memory_bytes: 1_000 - u64::from(pid),
            read_bytes_per_second: missing,
            write_bytes_per_second: missing,
            started_at,
        }
    }

    fn count(nodes: &[ProcessNode]) -> usize {
        nodes.iter().map(|node| 1 + count(&node.children)).sum()
    }

    #[test]
    fn children_hang_from_their_parent() {
        let tree = build_tree(vec![
            process(1, None, 0),
            process(2, Some(1), 1),
            process(3, Some(2), 2),
            process(4, Some(1), 3),
            process(5, Some(99), 3),
        ]);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].children.len(), 2);
        assert_eq!(tree[0].children[0].children[0].process.pid, 3);
        assert_eq!(tree[1].process.pid, 5);
    }

    #[test]
    fn cycles_lose_no_process_and_terminate() {
        let tree = build_tree(vec![
            process(1, Some(2), 0),
            process(2, Some(1), 0),
            process(3, Some(3), 0),
            process(4, Some(1), 0),
        ]);
        assert_eq!(count(&tree), 4);
    }

    #[test]
    fn reused_parent_identifier_is_discarded() {
        let mut list = vec![
            process(10, None, 500),
            process(11, Some(10), 100),
            process(12, Some(10), 600),
            process(13, Some(77), 600),
        ];
        drop_stale_parents(&mut list);
        let parents: Vec<_> = list.iter().map(|process| process.parent_pid).collect();
        assert_eq!(parents, [None, None, Some(10), None]);
    }

    #[test]
    fn sorting_is_stable_between_equal_values() {
        let mut list = vec![
            process(3, None, 0),
            process(1, None, 0),
            process(2, None, 0),
        ];
        sort_processes(&mut list, ProcessSort::Cpu);
        assert_eq!(list[0].pid, 3);
        sort_processes(&mut list, ProcessSort::Memory);
        assert_eq!(list[0].pid, 1);
        sort_processes(&mut list, ProcessSort::Disk);
        assert_eq!(list.iter().map(|p| p.pid).collect::<Vec<_>>(), [1, 2, 3]);
    }
}
