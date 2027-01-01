//! Реальне навантаження: наш процес разом із дочірніми (WebView2, згодом Local TTS).

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, get_current_pid};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    /// Частка всього процесора, як у Диспетчері завдань: 0–100.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    /// Пам'ять самого ядра, без вікна.
    pub core_memory_bytes: u64,
    pub process_count: usize,
}

pub struct Meter {
    system: System,
    pid: Pid,
    cores: f32,
}

impl Meter {
    pub fn new() -> Result<Self> {
        let cores = std::thread::available_parallelism().map_or(1, usize::from) as f32;
        Ok(Self {
            system: System::new().map_err(|_| Error::Metrics("system is unavailable"))?,
            pid: get_current_pid().map_err(|_| Error::Metrics("own pid is unavailable"))?,
            cores,
        })
    }

    /// CPU рахується між двома викликами, тому перше значення завжди 0.
    pub fn sample(&mut self) -> Result<Metrics> {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory().without_tasks(),
        );
        let processes = self.system.processes();
        let core = processes.get(&self.pid).ok_or(Error::Metrics("own process not found"))?;
        let family = descendants(self.pid, processes.iter().map(|(pid, p)| (*pid, p.parent())));
        let members = family.iter().filter_map(|pid| processes.get(pid));
        let (cpu, memory) = members.fold((0.0, 0), |(c, m), p| (c + p.cpu_usage(), m + p.memory()));
        Ok(Metrics {
            cpu_percent: (cpu / self.cores).clamp(0.0, 100.0),
            memory_bytes: memory,
            core_memory_bytes: core.memory(),
            process_count: family.len(),
        })
    }
}

fn descendants<P: Copy + Eq + std::hash::Hash>(
    root: P,
    processes: impl Iterator<Item = (P, Option<P>)>,
) -> HashSet<P> {
    let mut children: HashMap<P, Vec<P>> = HashMap::new();
    for (pid, parent) in processes {
        if let Some(parent) = parent {
            children.entry(parent).or_default().push(pid);
        }
    }
    let mut found = HashSet::from([root]);
    let mut queue = vec![root];
    while let Some(pid) = queue.pop() {
        for &child in children.get(&pid).into_iter().flatten() {
            if found.insert(child) {
                queue.push(child);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_nested_children_only() {
        let tree = [(1, None), (2, Some(1)), (3, Some(2)), (4, Some(9)), (9, None)];
        assert_eq!(descendants(1, tree.into_iter()), HashSet::from([1, 2, 3]));
    }

    #[test]
    fn parent_cycle_does_not_hang() {
        let tree = [(1, Some(2)), (2, Some(1))];
        assert_eq!(descendants(1, tree.into_iter()).len(), 2);
    }

    #[test]
    fn measures_this_process() {
        let mut meter = Meter::new().unwrap();
        let sample = meter.sample().unwrap();
        assert!(sample.core_memory_bytes > 0);
        assert!(sample.memory_bytes >= sample.core_memory_bytes);
    }
}
