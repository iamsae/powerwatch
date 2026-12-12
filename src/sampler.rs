//! Background sampler. It owns all the sensors and sleeps on a condvar, so when nothing needs
//! sampling (windows closed and tray wattage off) the thread is fully blocked and uses no CPU.

use crate::model::{allocate_watts, ProcRow};
use crate::power::{build_components, tray_watts, Component, PowerReading, Sensors};
use crate::settings::Settings;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub seq: u64,
    pub procs: Vec<ProcRow>,
    pub power: PowerReading,
    pub components: Vec<Component>,
    pub cpu_total: f32,
    pub ram_used_mb: f32,
    pub ram_total_mb: f32,
    pub tray_watts: Option<f32>,
    pub tray_source: &'static str,
}

pub enum Cmd {
    Kill(Vec<u32>),
}

struct State {
    ui_visible: bool,
    ui_interval: Duration,
    tray_interval: Option<Duration>,
    tray_include_gpu: bool,
    reserve: f32,
    cmds: Vec<Cmd>,
    dirty: bool,
    quit: bool,
}

pub struct Shared {
    st: Mutex<State>,
    cv: Condvar,
    snap: Mutex<Arc<Snapshot>>,
    notice: Mutex<Option<String>>,
    wake_ui: Mutex<Option<Box<dyn Fn() + Send>>>,
}

fn tray_interval(s: &Settings) -> Option<Duration> {
    s.tray_enabled.then(|| Duration::from_secs_f32(s.tray_refresh_secs))
}

impl Shared {
    pub fn new(s: &Settings) -> Arc<Self> {
        Arc::new(Self {
            st: Mutex::new(State {
                ui_visible: false,
                ui_interval: Duration::from_secs_f32(s.ui_refresh_secs),
                tray_interval: tray_interval(s),
                tray_include_gpu: s.tray_include_gpu,
                reserve: s.system_reserve_pct,
                cmds: Vec::new(),
                dirty: true,
                quit: false,
            }),
            cv: Condvar::new(),
            snap: Mutex::new(Arc::new(Snapshot::default())),
            notice: Mutex::new(None),
            wake_ui: Mutex::new(None),
        })
    }

    /// Callback used to ask the UI thread to run a frame after a new sample is published.
    pub fn set_waker(&self, f: impl Fn() + Send + 'static) {
        *self.wake_ui.lock().unwrap() = Some(Box::new(f));
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snap.lock().unwrap().clone()
    }

    pub fn take_notice(&self) -> Option<String> {
        self.notice.lock().unwrap().take()
    }

    pub fn set_ui_visible(&self, visible: bool) {
        let mut st = self.st.lock().unwrap();
        if st.ui_visible != visible {
            st.ui_visible = visible;
            st.dirty = true;
            self.cv.notify_all();
        }
    }

    pub fn apply_settings(&self, s: &Settings) {
        let mut st = self.st.lock().unwrap();
        st.ui_interval = Duration::from_secs_f32(s.ui_refresh_secs);
        st.tray_interval = tray_interval(s);
        st.tray_include_gpu = s.tray_include_gpu;
        st.reserve = s.system_reserve_pct;
        st.dirty = true;
        self.cv.notify_all();
    }

    pub fn kill(&self, pids: Vec<u32>) {
        let mut st = self.st.lock().unwrap();
        st.cmds.push(Cmd::Kill(pids));
        self.cv.notify_all();
    }

    pub fn shutdown(&self) {
        self.st.lock().unwrap().quit = true;
        self.cv.notify_all();
    }
}

pub fn spawn(shared: Arc<Shared>) {
    std::thread::Builder::new()
        .name("powerwatch-sampler".into())
        .stack_size(512 * 1024)
        .spawn(move || run(shared))
        .expect("failed to start sampler thread");
}

fn run(shared: Arc<Shared>) {
    let mut sensors = Sensors::new();
    let mut sys = System::new();
    let mut was_visible = false;
    let mut next = Instant::now();
    let mut seq = 0u64;

    loop {
        // ---- sleep until something is due; fully blocked when there is nothing to do
        let (visible, interval, reserve, include_gpu, cmds) = {
            let mut st = shared.st.lock().unwrap();
            loop {
                if st.quit {
                    return;
                }
                if st.dirty || !st.cmds.is_empty() {
                    break;
                }
                let iv = if st.ui_visible { Some(st.ui_interval) } else { st.tray_interval };
                match iv {
                    None => st = shared.cv.wait(st).unwrap(),
                    Some(_) => {
                        let now = Instant::now();
                        if now >= next {
                            break;
                        }
                        st = shared.cv.wait_timeout(st, next - now).unwrap().0;
                    }
                }
            }
            st.dirty = false;
            let iv = if st.ui_visible { Some(st.ui_interval) } else { st.tray_interval };
            (st.ui_visible, iv, st.reserve, st.tray_include_gpu, std::mem::take(&mut st.cmds))
        };

        // ---- Kill Program
        if !cmds.is_empty() {
            handle_kills(&mut sys, cmds, &shared);
        }

        let Some(interval) = interval else {
            // Nothing visible and tray wattage off: drop process data and go back to sleep.
            if was_visible {
                sys = System::new();
                was_visible = false;
            }
            continue;
        };

        // ---- sample
        seq += 1;
        let snap = if visible {
            if !was_visible {
                // Fresh System has no CPU baseline: take one, wait the minimum interval, then measure.
                sys = System::new();
                refresh_all(&mut sys);
                std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL + Duration::from_millis(50));
            }
            full_sample(&mut sys, &mut sensors, reserve, seq)
        } else {
            if was_visible {
                sys = System::new(); // free process tables while hidden
            }
            light_sample(&mut sensors, include_gpu, seq)
        };
        was_visible = visible;
        next = Instant::now() + interval;

        *shared.snap.lock().unwrap() = Arc::new(snap);
        if let Some(wake) = shared.wake_ui.lock().unwrap().as_ref() {
            wake();
        }
    }
}

fn refresh_all(sys: &mut System) {
    sys.refresh_memory();
    sys.refresh_cpu_usage();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::new().with_cpu().with_memory());
}

fn full_sample(sys: &mut System, sensors: &mut Sensors, reserve: f32, seq: u64) -> Snapshot {
    refresh_all(sys);
    let power = sensors.read(true, true);
    let cores = sys.cpus().len().max(1) as f32;

    let mut procs: Vec<ProcRow> = sys
        .processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none())
        .map(|(pid, p)| ProcRow {
            pid: pid.as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            cpu: (p.cpu_usage() / cores).clamp(0.0, 100.0),
            ram_mb: p.memory() as f32 / 1_048_576.0,
            watts: None,
            runtime_secs: p.run_time(),
            status: format!("{:?}", p.status()),
        })
        .collect();

    let measured = if power.discharging { power.battery_w } else { None };
    allocate_watts(&mut procs, measured, reserve);

    let ram_used_mb = sys.used_memory() as f32 / 1_048_576.0;
    let ram_total_mb = sys.total_memory() as f32 / 1_048_576.0;
    let components = build_components(&power, ram_used_mb, ram_total_mb, reserve);
    let tw = tray_watts(&power);
    Snapshot {
        seq,
        procs,
        components,
        cpu_total: sys.global_cpu_usage(),
        ram_used_mb,
        ram_total_mb,
        tray_watts: tw.map(|t| t.0),
        tray_source: tw.map_or("", |t| t.1),
        power,
    }
}

fn light_sample(sensors: &mut Sensors, include_gpu: bool, seq: u64) -> Snapshot {
    let power = sensors.read(false, include_gpu);
    let tw = tray_watts(&power);
    Snapshot {
        seq,
        tray_watts: tw.map(|t| t.0),
        tray_source: tw.map_or("", |t| t.1),
        power,
        ..Default::default()
    }
}

fn handle_kills(sys: &mut System, cmds: Vec<Cmd>, shared: &Shared) {
    let me = std::process::id();
    let (mut ok, mut failed) = (0usize, Vec::new());
    for cmd in cmds {
        let Cmd::Kill(pids) = cmd;
        for pid in pids {
            if pid == me || pid == 0 {
                continue;
            }
            let p = Pid::from_u32(pid);
            sys.refresh_processes(ProcessesToUpdate::Some(&[p]), true);
            if let Some(proc_) = sys.process(p) {
                let name = proc_.name().to_string_lossy().into_owned();
                if proc_.kill() {
                    ok += 1;
                } else {
                    failed.push(name);
                }
            }
        }
    }
    let msg = if failed.is_empty() {
        format!("Killed {ok} process{}", if ok == 1 { "" } else { "es" })
    } else {
        failed.sort();
        failed.dedup();
        format!("Killed {ok}. Could not end: {} (needs administrator rights?)", failed.join(", "))
    };
    *shared.notice.lock().unwrap() = Some(msg);
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    // The tests share process-wide thread accounting, so run them one at a time.
    static SERIAL: StdMutex<()> = StdMutex::new(());

    fn quiet_settings() -> Settings {
        Settings { tray_enabled: false, ui_refresh_secs: 0.5, ..Default::default() }
    }

    fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> T {
        for _ in 0..100 {
            if let Some(v) = f() {
                return v;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("timed out");
    }

    /// CPU ticks (utime + stime) used so far by every sampler thread.
    fn sampler_cpu_ticks() -> u64 {
        let mut total = 0;
        for t in std::fs::read_dir("/proc/self/task").unwrap().flatten() {
            let comm = std::fs::read_to_string(t.path().join("comm")).unwrap_or_default();
            if !comm.starts_with("powerwatch-samp") {
                continue;
            }
            let stat = std::fs::read_to_string(t.path().join("stat")).unwrap_or_default();
            let after = stat.rsplit(')').next().unwrap_or("");
            let f: Vec<&str> = after.split_whitespace().collect();
            total += f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) + f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        }
        total
    }

    #[test]
    fn visible_sampling_lists_processes_and_memory() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let shared = Shared::new(&quiet_settings());
        spawn(shared.clone());
        shared.set_ui_visible(true);
        let snap = wait_for(|| Some(shared.snapshot()).filter(|s| !s.procs.is_empty()));
        assert!(snap.procs.iter().any(|p| p.pid == std::process::id()), "own pid should be listed");
        assert!(snap.ram_total_mb > 0.0);
        shared.shutdown();
    }

    #[test]
    fn kill_program_ends_the_process() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let mut child = std::process::Command::new("sleep").arg("120").spawn().unwrap();
        let shared = Shared::new(&quiet_settings());
        spawn(shared.clone());
        shared.set_ui_visible(true);
        wait_for(|| (!shared.snapshot().procs.is_empty()).then_some(()));
        shared.kill(vec![child.id()]);
        let status = wait_for(|| child.try_wait().unwrap());
        assert!(!status.success(), "child should have been killed, got {status:?}");
        let notice = wait_for(|| shared.take_notice());
        assert!(notice.starts_with("Killed 1"), "{notice}");
        shared.shutdown();
    }

    #[test]
    fn idle_with_tray_off_uses_no_cpu() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let shared = Shared::new(&quiet_settings());
        spawn(shared.clone());
        shared.set_ui_visible(true);
        wait_for(|| (shared.snapshot().seq > 0).then_some(()));
        shared.set_ui_visible(false); // window closed, tray wattage disabled
        std::thread::sleep(Duration::from_millis(600)); // let it settle into the blocked wait
        let before = sampler_cpu_ticks();
        let seq = shared.snapshot().seq;
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(sampler_cpu_ticks(), before, "sampler burned CPU while idle");
        assert_eq!(shared.snapshot().seq, seq, "sampler should not have sampled");
        shared.shutdown();
    }

    #[test]
    fn tray_only_mode_takes_light_samples() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let s = Settings { tray_enabled: true, tray_refresh_secs: 0.5, ..Default::default() };
        let shared = Shared::new(&s);
        spawn(shared.clone());
        let snap = wait_for(|| Some(shared.snapshot()).filter(|s| s.seq > 0));
        assert!(snap.procs.is_empty(), "hidden samples must not scan processes");
        let first = snap.seq;
        wait_for(|| (shared.snapshot().seq > first).then_some(()));
        shared.shutdown();
    }
}
