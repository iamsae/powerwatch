//! Power sensors: battery (all platforms), NVIDIA GPUs (NVML), CPU/RAM energy counters (Linux RAPL),
//! plus the logic that turns them into the rows shown in the Power tab.

use starship_battery::units::{power::watt, ratio::percent};
use starship_battery::{Manager, State};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuPower {
    pub index: usize,
    pub name: String,
    pub watts: f32,
    pub limit_w: Option<f32>,
    pub util_pct: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerReading {
    pub battery_w: Option<f32>,
    pub battery_pct: Option<f32>,
    pub discharging: bool,
    pub charging: bool,
    pub cpu_pkg_w: Option<f32>,
    pub dram_w: Option<f32>,
    pub gpus: Vec<GpuPower>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub label: String,
    pub watts: Option<f32>,
    pub measured: bool,
    pub gpu_index: Option<usize>,
    pub detail: String,
}

// ---------------------------------------------------------------- RAPL (Linux)

struct Counter {
    path: PathBuf,
    max: u64,
    last: Option<(Instant, u64)>,
}

impl Counter {
    fn open(dir: &std::path::Path) -> Option<Self> {
        let path = dir.join("energy_uj");
        std::fs::read_to_string(&path).ok()?.trim().parse::<u64>().ok()?; // must be readable
        let max = std::fs::read_to_string(dir.join("max_energy_range_uj"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(u64::MAX);
        Some(Self { path, max, last: None })
    }

    fn watts(&mut self) -> Option<f32> {
        let now = Instant::now();
        let uj: u64 = std::fs::read_to_string(&self.path).ok()?.trim().parse().ok()?;
        let out = self.last.and_then(|(t, prev)| {
            let dt = now.duration_since(t).as_secs_f64();
            if dt < 0.05 {
                return None;
            }
            let delta = if uj >= prev { uj - prev } else { self.max.saturating_sub(prev) + uj };
            Some((delta as f64 / 1e6 / dt) as f32)
        });
        self.last = Some((now, uj));
        out
    }
}

#[derive(Default)]
struct Rapl {
    pkg: Option<Counter>,
    dram: Option<Counter>,
}

impl Rapl {
    #[cfg(target_os = "linux")]
    fn detect() -> Self {
        let root = std::path::Path::new("/sys/class/powercap");
        let mut r = Rapl::default();
        let Ok(entries) = std::fs::read_dir(root) else { return r };
        for e in entries.flatten() {
            let fname = e.file_name().to_string_lossy().into_owned();
            if !fname.starts_with("intel-rapl:") {
                continue;
            }
            let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
            let name = name.trim();
            if name.starts_with("package") && r.pkg.is_none() {
                r.pkg = Counter::open(&e.path());
            }
            // The DRAM domain is nested under the package: intel-rapl:0:N
            if name == "dram" && r.dram.is_none() {
                r.dram = Counter::open(&e.path());
            }
        }
        r
    }

    #[cfg(not(target_os = "linux"))]
    fn detect() -> Self {
        Rapl::default()
    }
}

// ---------------------------------------------------------------- Sensors

pub struct Sensors {
    mgr: Option<Manager>,
    nvml: Option<nvml_wrapper::Nvml>,
    rapl: Rapl,
}

impl Sensors {
    /// Must be created on the thread that will use it (the OS battery handles are not Send).
    pub fn new() -> Self {
        Self {
            mgr: Manager::new().ok(),
            nvml: nvml_wrapper::Nvml::init().ok(),
            rapl: Rapl::detect(),
        }
    }

    /// `full`: window is open, read everything. Otherwise this is a tray tick: read as little as possible.
    pub fn read(&mut self, full: bool, tray_include_gpu: bool) -> PowerReading {
        let mut r = PowerReading::default();
        if let Some(mgr) = &self.mgr {
            read_battery(mgr, &mut r);
        }
        r.cpu_pkg_w = self.rapl.pkg.as_mut().and_then(Counter::watts);
        r.dram_w = self.rapl.dram.as_mut().and_then(Counter::watts);

        // Querying a sleeping laptop GPU can wake it, so a tray tick never does that on battery.
        let want_gpu = full || (tray_include_gpu && !r.discharging);
        if want_gpu {
            if let Some(nvml) = &self.nvml {
                r.gpus = read_gpus(nvml);
            }
        }
        r
    }
}

fn read_battery(mgr: &Manager, r: &mut PowerReading) {
    let Ok(batteries) = mgr.batteries() else { return };
    let mut watts = 0.0f32;
    let mut have_rate = false;
    let mut pcts = Vec::new();
    for b in batteries.flatten() {
        match b.state() {
            State::Discharging => r.discharging = true,
            State::Charging => r.charging = true,
            _ => {}
        }
        pcts.push(b.state_of_charge().get::<percent>());
        let w = b.energy_rate().get::<watt>();
        if w.is_finite() && w > 0.0 {
            watts += w;
            have_rate = true;
        }
    }
    r.battery_w = have_rate.then_some(watts);
    if !pcts.is_empty() {
        r.battery_pct = Some(pcts.iter().sum::<f32>() / pcts.len() as f32);
    }
}

fn read_gpus(nvml: &nvml_wrapper::Nvml) -> Vec<GpuPower> {
    let n = nvml.device_count().unwrap_or(0);
    (0..n)
        .filter_map(|i| {
            let d = nvml.device_by_index(i).ok()?;
            let mw = d.power_usage().ok()?;
            Some(GpuPower {
                index: i as usize,
                name: d.name().unwrap_or_else(|_| format!("GPU {i}")),
                watts: mw as f32 / 1000.0,
                limit_w: d.enforced_power_limit().ok().map(|m| m as f32 / 1000.0),
                util_pct: d.utilization_rates().ok().map(|u| u.gpu),
            })
        })
        .collect()
}

// ---------------------------------------------------------------- derived values

/// What the tray shows: whole-system battery draw when on battery, otherwise the sum of what we can measure.
pub fn tray_watts(p: &PowerReading) -> Option<(f32, &'static str)> {
    if p.discharging {
        if let Some(w) = p.battery_w {
            return Some((w, "battery draw"));
        }
    }
    let parts: Vec<f32> = [p.cpu_pkg_w, p.dram_w]
        .into_iter()
        .flatten()
        .chain(p.gpus.iter().map(|g| g.watts))
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some((parts.iter().sum(), "measured CPU + GPU"))
    }
}

/// Rough RAM power: ~1 W per 8 GB idle, up to ~3 W per 8 GB when full.
pub fn estimate_ram_watts(total_mb: f32, used_mb: f32) -> f32 {
    if total_mb <= 0.0 {
        return 0.0;
    }
    let frac = (used_mb / total_mb).clamp(0.0, 1.0);
    (total_mb / 1024.0 / 8.0) * (1.0 + 2.0 * frac)
}

pub fn build_components(p: &PowerReading, ram_used_mb: f32, ram_total_mb: f32, reserve_pct: f32) -> Vec<Component> {
    let mut out = Vec::new();
    let gpu_sum: f32 = p.gpus.iter().map(|g| g.watts).sum();

    // Remaining budget for CPU + RAM when we know whole-system draw.
    let compute_budget = match (p.discharging, p.battery_w) {
        (true, Some(sys)) => Some((sys - gpu_sum).max(0.0) * (1.0 - reserve_pct / 100.0)),
        _ => None,
    };

    let (ram_w, ram_measured) = match p.dram_w {
        Some(w) => (w, true),
        None => {
            let mut est = estimate_ram_watts(ram_total_mb, ram_used_mb);
            if let Some(b) = compute_budget {
                est = est.min(b * 0.3);
            }
            (est, false)
        }
    };

    let (cpu_w, cpu_measured) = match (p.cpu_pkg_w, compute_budget) {
        (Some(w), _) => (Some(w), true),
        (None, Some(b)) => (Some((b - ram_w).max(0.0)), false),
        (None, None) => (None, false),
    };

    out.push(Component {
        label: "CPU".into(),
        watts: cpu_w,
        measured: cpu_measured,
        gpu_index: None,
        detail: if cpu_measured {
            "package energy counter".into()
        } else if cpu_w.is_some() {
            "from battery draw, minus GPUs and system reserve".into()
        } else {
            "needs battery draw or a CPU energy counter".into()
        },
    });
    out.push(Component {
        label: "RAM".into(),
        watts: Some(ram_w),
        measured: ram_measured,
        gpu_index: None,
        detail: if ram_measured { "DRAM energy counter".into() } else { "from installed and used memory".into() },
    });
    for g in &p.gpus {
        let mut detail = g.name.clone();
        if let Some(l) = g.limit_w {
            detail.push_str(&format!(" · limit {l:.0} W"));
        }
        if let Some(u) = g.util_pct {
            detail.push_str(&format!(" · {u}% busy"));
        }
        out.push(Component {
            label: format!("GPU {}", g.index),
            watts: Some(g.watts),
            measured: true,
            gpu_index: Some(g.index),
            detail,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(i: usize, w: f32) -> GpuPower {
        GpuPower { index: i, name: format!("G{i}"), watts: w, limit_w: Some(100.0), util_pct: Some(50) }
    }

    #[test]
    fn tray_prefers_battery_when_discharging() {
        let p = PowerReading { battery_w: Some(14.2), discharging: true, gpus: vec![gpu(0, 30.0)], ..Default::default() };
        assert_eq!(tray_watts(&p), Some((14.2, "battery draw")));
    }

    #[test]
    fn tray_sums_measured_on_ac() {
        let p = PowerReading { cpu_pkg_w: Some(20.0), gpus: vec![gpu(0, 30.0), gpu(1, 5.0)], ..Default::default() };
        assert_eq!(tray_watts(&p), Some((55.0, "measured CPU + GPU")));
        assert_eq!(tray_watts(&PowerReading::default()), None);
    }

    #[test]
    fn components_estimate_from_battery() {
        let p = PowerReading { battery_w: Some(30.0), discharging: true, gpus: vec![gpu(0, 10.0)], ..Default::default() };
        let c = build_components(&p, 8192.0, 16384.0, 50.0);
        assert_eq!(c.len(), 3);
        let cpu = c[0].watts.unwrap();
        let ram = c[1].watts.unwrap();
        assert!(!c[0].measured && !c[1].measured && c[2].measured);
        assert!((cpu + ram - 10.0).abs() < 1e-3, "cpu+ram should equal the compute budget");
    }

    #[test]
    fn cpu_unknown_without_any_source() {
        let c = build_components(&PowerReading::default(), 4096.0, 8192.0, 40.0);
        assert!(c[0].watts.is_none());
        assert!(c[1].watts.is_some());
    }

    #[test]
    fn measured_counters_win() {
        let p = PowerReading { cpu_pkg_w: Some(12.0), dram_w: Some(2.0), battery_w: Some(50.0), discharging: true, ..Default::default() };
        let c = build_components(&p, 1.0, 1.0, 40.0);
        assert_eq!((c[0].watts, c[0].measured), (Some(12.0), true));
        assert_eq!((c[1].watts, c[1].measured), (Some(2.0), true));
    }
}
