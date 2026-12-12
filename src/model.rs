//! Plain data types plus the pure filtering / sorting / grouping logic (unit tested).

#[derive(Clone, Debug, PartialEq)]
pub struct ProcRow {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub ram_mb: f32,
    pub watts: Option<f32>,
    pub runtime_secs: u64,
    pub status: String,
}

/// One program = all processes that share a name (e.g. every chrome process).
#[derive(Clone, Debug, PartialEq)]
pub struct AppRow {
    pub name: String,
    pub pids: Vec<u32>,
    pub cpu: f32,
    pub ram_mb: f32,
    pub watts: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Name,
    Pid,
    Cpu,
    Ram,
    Watts,
}

#[derive(Clone, Debug, Default)]
pub struct Filters {
    pub text: String,
    pub min_cpu: f32,
    pub min_ram_mb: f32,
    pub min_watts: f32,
}

impl Filters {
    fn pass(&self, name: &str, pid_text: Option<&str>, cpu: f32, ram: f32, watts: Option<f32>) -> bool {
        if cpu < self.min_cpu || ram < self.min_ram_mb {
            return false;
        }
        if self.min_watts > 0.0 && watts.unwrap_or(0.0) < self.min_watts {
            return false;
        }
        let q = self.text.trim();
        if q.is_empty() {
            return true;
        }
        let q = q.to_lowercase();
        name.to_lowercase().contains(&q) || pid_text.is_some_and(|p| p.contains(&q))
    }

    pub fn matches_proc(&self, p: &ProcRow) -> bool {
        self.pass(&p.name, Some(&p.pid.to_string()), p.cpu, p.ram_mb, p.watts)
    }

    pub fn matches_app(&self, a: &AppRow) -> bool {
        self.pass(&a.name, None, a.cpu, a.ram_mb, a.watts)
    }

    pub fn is_active(&self) -> bool {
        !self.text.trim().is_empty() || self.min_cpu > 0.0 || self.min_ram_mb > 0.0 || self.min_watts > 0.0
    }
}

fn cmp_f(a: f32, b: f32) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
}

pub fn sort_procs(rows: &mut [&ProcRow], key: SortKey, desc: bool) {
    rows.sort_by(|a, b| {
        let o = match key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Pid => a.pid.cmp(&b.pid),
            SortKey::Cpu => cmp_f(a.cpu, b.cpu),
            SortKey::Ram => cmp_f(a.ram_mb, b.ram_mb),
            SortKey::Watts => cmp_f(a.watts.unwrap_or(-1.0), b.watts.unwrap_or(-1.0)),
        };
        if desc { o.reverse() } else { o }
    });
}

pub fn sort_apps(rows: &mut [AppRow], key: SortKey, desc: bool) {
    rows.sort_by(|a, b| {
        let o = match key {
            SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortKey::Pid => a.pids.len().cmp(&b.pids.len()),
            SortKey::Cpu => cmp_f(a.cpu, b.cpu),
            SortKey::Ram => cmp_f(a.ram_mb, b.ram_mb),
            SortKey::Watts => cmp_f(a.watts.unwrap_or(-1.0), b.watts.unwrap_or(-1.0)),
        };
        if desc { o.reverse() } else { o }
    });
}

/// Names that are kernel / OS plumbing rather than something a person would think of as a program.
const SYSTEM_NAMES: &[&str] = &[
    "system", "system idle process", "idle", "registry", "memory compression", "secure system",
    "kernel_task", "launchd", "kthreadd", "systemd", "init", "dwm.exe", "csrss.exe", "wininit.exe",
    "smss.exe", "services.exe", "lsass.exe", "fontdrvhost.exe", "windowserver",
];

pub fn is_system_name(name: &str) -> bool {
    let n = name.to_lowercase();
    SYSTEM_NAMES.contains(&n.as_str())
}

/// Merge processes by name. `skip_system` drops OS plumbing (used by the Basic window).
pub fn group_by_app(procs: &[ProcRow], skip_system: bool) -> Vec<AppRow> {
    use std::collections::HashMap;
    let mut map: HashMap<&str, AppRow> = HashMap::new();
    for p in procs {
        if skip_system && is_system_name(&p.name) {
            continue;
        }
        let e = map.entry(p.name.as_str()).or_insert_with(|| AppRow {
            name: p.name.clone(),
            pids: Vec::new(),
            cpu: 0.0,
            ram_mb: 0.0,
            watts: None,
        });
        e.pids.push(p.pid);
        e.cpu += p.cpu;
        e.ram_mb += p.ram_mb;
        if let Some(w) = p.watts {
            e.watts = Some(e.watts.unwrap_or(0.0) + w);
        }
    }
    map.into_values().collect()
}

/// Spread the app share of the measured draw across processes in proportion to CPU use.
/// This is an estimate, not a per-process hardware measurement.
pub fn allocate_watts(procs: &mut [ProcRow], measured_watts: Option<f32>, reserve_pct: f32) {
    let total: f32 = procs.iter().map(|p| p.cpu).sum();
    match measured_watts {
        Some(w) if w > 0.0 && total > 0.0 => {
            let budget = w * (1.0 - reserve_pct / 100.0);
            for p in procs.iter_mut() {
                p.watts = Some(budget * p.cpu / total);
            }
        }
        _ => procs.iter_mut().for_each(|p| p.watts = None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str, cpu: f32, ram: f32) -> ProcRow {
        ProcRow { pid, name: name.into(), cpu, ram_mb: ram, watts: None, runtime_secs: 0, status: "Run".into() }
    }

    #[test]
    fn filters_combine() {
        let f = Filters { text: "chr".into(), min_cpu: 1.0, min_ram_mb: 100.0, min_watts: 0.0 };
        assert!(f.matches_proc(&p(1, "Chrome", 5.0, 300.0)));
        assert!(!f.matches_proc(&p(2, "Chrome", 0.5, 300.0)));
        assert!(!f.matches_proc(&p(3, "Chrome", 5.0, 10.0)));
        assert!(!f.matches_proc(&p(4, "firefox", 5.0, 300.0)));
    }

    #[test]
    fn text_filter_matches_pid() {
        let f = Filters { text: "42".into(), ..Default::default() };
        assert!(f.matches_proc(&p(4242, "x", 0.0, 0.0)));
        assert!(!f.matches_proc(&p(7, "x", 0.0, 0.0)));
    }

    #[test]
    fn watt_filter_hides_unknown() {
        let f = Filters { min_watts: 0.5, ..Default::default() };
        let mut a = p(1, "a", 1.0, 1.0);
        assert!(!f.matches_proc(&a));
        a.watts = Some(1.0);
        assert!(f.matches_proc(&a));
    }

    #[test]
    fn grouping_sums_and_skips_system() {
        let rows = vec![p(1, "chrome", 2.0, 100.0), p(2, "chrome", 3.0, 50.0), p(3, "System", 9.0, 1.0)];
        let g = group_by_app(&rows, true);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].pids, vec![1, 2]);
        assert_eq!(g[0].cpu, 5.0);
        assert_eq!(g[0].ram_mb, 150.0);
        assert_eq!(group_by_app(&rows, false).len(), 2);
    }

    #[test]
    fn allocation_respects_reserve() {
        let mut rows = vec![p(1, "a", 30.0, 0.0), p(2, "b", 10.0, 0.0)];
        allocate_watts(&mut rows, Some(20.0), 50.0);
        assert_eq!(rows[0].watts, Some(7.5));
        assert_eq!(rows[1].watts, Some(2.5));
        allocate_watts(&mut rows, None, 50.0);
        assert!(rows.iter().all(|r| r.watts.is_none()));
    }

    #[test]
    fn sorting_works_both_ways() {
        let rows = [p(1, "b", 1.0, 5.0), p(2, "a", 9.0, 1.0)];
        let mut refs: Vec<&ProcRow> = rows.iter().collect();
        sort_procs(&mut refs, SortKey::Cpu, true);
        assert_eq!(refs[0].pid, 2);
        sort_procs(&mut refs, SortKey::Name, false);
        assert_eq!(refs[0].name, "a");
    }
}
