use std::collections::HashMap;

use bhoo::{Color, Frame, Rect, Role, SelectionDismiss, SystemIcon};

use crate::{Palette, emphasized_decelerate, paint_radio, text_style};

const ROW_HEIGHT: f32 = 54.0;
const APP_COLOR: Color = Color(64, 163, 114, 255);
const SYSTEM_COLOR: Color = Color(216, 106, 102, 255);
const CACHE_COLOR: Color = Color(210, 160, 69, 255);

#[cfg(target_os = "linux")]
const SAMPLE_INTERVAL_SECS: f64 = 1.0;
#[cfg(target_os = "linux")]
const FIRST_DELTA_SECS: f64 = 0.25;
#[cfg(target_os = "linux")]
const MAX_VISIBLE_PROCS: usize = 12;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SortBy {
    Cpu,
    #[default]
    Memory,
    Both,
}

impl SortBy {
    fn score(self, ram_mib: u32, cpu_pct: u32, total_ram_mib: u32) -> u64 {
        match self {
            Self::Cpu => (cpu_pct as u64) * 1_000_000 + ram_mib as u64,
            Self::Memory => (ram_mib as u64) * 1_000 + cpu_pct as u64,
            Self::Both => {
                (cpu_pct as u64) * (total_ram_mib.max(1) as u64) + (ram_mib as u64) * 100
            }
        }
    }
}

#[derive(Clone, Copy)]
struct RowMotion {
    from: f32,
    to: f32,
    started: f64,
}

impl RowMotion {
    fn position(self, now: f64) -> f32 {
        let progress = emphasized_decelerate(((now - self.started) / 0.2) as f32);
        self.from + (self.to - self.from) * progress
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct CoreUsage {
    user_pct: u32,
    sys_pct: u32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct MemSnapshot {
    total_kib: u64,
    used_kib: u64,
    cache_kib: u64,
}

impl MemSnapshot {
    fn total_mib(self) -> u32 {
        (self.total_kib / 1024).max(1) as u32
    }

    fn total_gib(self) -> f32 {
        self.total_kib as f32 / 1_048_576.0
    }

    fn used_gib(self) -> f32 {
        self.used_kib as f32 / 1_048_576.0
    }
}

#[derive(Clone, Debug)]
struct ProcEntry {
    pid: u32,
    name: String,
    icon: SystemIcon,
    ram_mib: u32,
    cpu_pct: u32,
    stoppable: bool,
}

// ---------------------------------------------------------------------------
// Linux /proc collector (formulas informed by aristocratos/btop
// src/linux/btop_collect.cpp — pure /proc reads, zero subprocesses)
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct CpuTimes {
    user: u64,
    nice: u64,
    system: u64,
    idle: u64,
    iowait: u64,
    irq: u64,
    softirq: u64,
    steal: u64,
}

#[cfg(any(target_os = "linux", test))]
impl CpuTimes {
    fn total(self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle)
            .saturating_add(self.iowait)
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    fn user_ticks(self) -> u64 {
        self.user.saturating_add(self.nice)
    }

    fn sys_ticks(self) -> u64 {
        self.system
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    fn delta_usage(prev: Self, cur: Self) -> CoreUsage {
        let dt = cur.total().saturating_sub(prev.total());
        if dt == 0 {
            return CoreUsage::default();
        }
        let du = cur.user_ticks().saturating_sub(prev.user_ticks());
        let ds = cur.sys_ticks().saturating_sub(prev.sys_ticks());
        let user_pct = ((du * 100 + dt / 2) / dt).min(100) as u32;
        let sys_pct = ((ds * 100 + dt / 2) / dt).min(100_u64.saturating_sub(user_pct as u64)) as u32;
        CoreUsage { user_pct, sys_pct }
    }
}

#[cfg(any(target_os = "linux", test))]
fn parse_cpu_line(rest: &str) -> Option<CpuTimes> {
    let mut it = rest.split_ascii_whitespace().map(|s| s.parse::<u64>().ok());
    Some(CpuTimes {
        user: it.next()??,
        nice: it.next()??,
        system: it.next()??,
        idle: it.next()??,
        iowait: it.next().flatten().unwrap_or(0),
        irq: it.next().flatten().unwrap_or(0),
        softirq: it.next().flatten().unwrap_or(0),
        steal: it.next().flatten().unwrap_or(0),
    })
}

#[cfg(any(target_os = "linux", test))]
fn parse_proc_stat(content: &str) -> (CpuTimes, Vec<CpuTimes>) {
    let mut total = CpuTimes::default();
    let mut cores = Vec::new();
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("cpu ") {
            if let Some(t) = parse_cpu_line(rest) {
                total = t;
            }
        } else if let Some(rest) = line.strip_prefix("cpu") {
            let mut parts = rest.splitn(2, char::is_whitespace);
            let idx_str = parts.next().unwrap_or("");
            if !idx_str.is_empty()
                && idx_str.bytes().all(|b| b.is_ascii_digit())
                && let Some(fields) = parts.next()
                && let Some(t) = parse_cpu_line(fields)
            {
                cores.push(t);
            }
        } else if !cores.is_empty() {
            break;
        }
    }
    (total, cores)
}

#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(content: &str) -> MemSnapshot {
    let mut mem_total = 0_u64;
    let mut mem_free = 0_u64;
    let mut mem_available = None;
    let mut buffers = 0_u64;
    let mut cached = 0_u64;
    let mut sreclaimable = 0_u64;
    let mut shmem = 0_u64;

    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let val = rest
            .split_ascii_whitespace()
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        match key {
            "MemTotal" => mem_total = val,
            "MemFree" => mem_free = val,
            "MemAvailable" => mem_available = Some(val),
            "Buffers" => buffers = val,
            "Cached" => cached = val,
            "SReclaimable" => sreclaimable = val,
            "Shmem" => shmem = val,
            _ => {}
        }
    }

    // Follows btop's Linux memory accounting (`src/linux/btop_collect.cpp`):
    // used = MemTotal - MemAvailable; cache = Buffers + Cached + SReclaimable - Shmem.
    let cache_kib = buffers
        .saturating_add(cached)
        .saturating_add(sreclaimable)
        .saturating_sub(shmem);
    let avail = mem_available.unwrap_or_else(|| mem_free.saturating_add(cache_kib));
    let used_kib = mem_total.saturating_sub(avail);

    MemSnapshot {
        total_kib: mem_total,
        used_kib,
        cache_kib,
    }
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, PartialEq, Eq)]
struct ParsedPidStat<'a> {
    comm: &'a str,
    cpu_ticks: u64,
    rss_pages: u64,
}

#[cfg(any(target_os = "linux", test))]
fn parse_proc_pid_stat(content: &str) -> Option<ParsedPidStat<'_>> {
    let open = content.find('(')?;
    let close = content.rfind(')')?;
    if close <= open {
        return None;
    }
    let comm = &content[open + 1..close];
    let after = content.get(close + 2..)?;
    let mut fields = after.split_ascii_whitespace();
    // After ") ": field 0 = state (3), ..., field 11 = utime (14), field 12 = stime (15), ..., field 21 = rss (24)
    let utime = fields.nth(11)?.parse::<u64>().ok()?;
    let stime = fields.next()?.parse::<u64>().ok()?;
    let rss_pages = fields.nth(8)?.parse::<u64>().ok()?;
    Some(ParsedPidStat {
        comm,
        cpu_ticks: utime.saturating_add(stime),
        rss_pages,
    })
}

#[cfg(any(target_os = "linux", test))]
fn parse_proc_status(content: &str) -> (Option<u32>, u64) {
    let mut uid = None;
    let mut vm_rss_kib = 0_u64;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            uid = rest
                .split_ascii_whitespace()
                .next()
                .and_then(|v| v.parse::<u32>().ok());
        } else if let Some(rest) = line.strip_prefix("VmRSS:") {
            vm_rss_kib = rest
                .split_ascii_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
        if uid.is_some() && vm_rss_kib > 0 {
            break;
        }
    }
    (uid, vm_rss_kib)
}

#[cfg(target_os = "linux")]
fn current_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    parse_proc_status(&status).0
}

#[cfg(target_os = "linux")]
fn classify_process(comm: &str) -> (String, SystemIcon, bool) {
    match comm {
        "wisp" => ("Wisp Shell".into(), SystemIcon::Widgets, true),
        "spectre-settings" => ("Settings".into(), SystemIcon::Settings, true),
        "spectre-files" | "nautilus" => ("Files".into(), SystemIcon::Storage, false),
        "epiphany" | "WebKitWebProces" | "WebKitNetworkPr" | "firefox" | "chromium" => {
            ("Browser".into(), SystemIcon::Language, false)
        }
        "gnome-console" | "kgx" => ("Console".into(), SystemIcon::Widgets, false),
        "gnome-calls" | "calls" => ("Phone".into(), SystemIcon::Ring, false),
        "pipewire" | "pipewire-pulse" | "wireplumber" => ("Audio".into(), SystemIcon::MusicNote, true),
        "NetworkManager" | "wpa_supplicant" | "iwd" => ("Network".into(), SystemIcon::Wifi, true),
        "bluetoothd" => ("Bluetooth".into(), SystemIcon::Bluetooth, true),
        "systemd" | "dbus-daemon" | "dbus-broker" | "systemd-journal" | "systemd-logind" => {
            (comm.into(), SystemIcon::System, true)
        }
        other => (other.into(), SystemIcon::Widgets, false),
    }
}

#[cfg(target_os = "linux")]
#[derive(Default)]
struct LinuxCollector {
    prev_total: Option<CpuTimes>,
    prev_cores: Vec<CpuTimes>,
    prev_procs: HashMap<u32, u64>,
    my_uid: Option<u32>,
    my_pid: u32,
    sample_count: u32,
}

#[cfg(target_os = "linux")]
impl LinuxCollector {
    fn sample(&mut self) -> (Vec<CoreUsage>, MemSnapshot, Vec<ProcEntry>) {
        if self.my_pid == 0 {
            self.my_pid = std::process::id();
            self.my_uid = current_uid();
        }

        // 1. /proc/stat -> per-core user & system %
        let (cur_total, cur_cores) = std::fs::read_to_string("/proc/stat")
            .map(|s| parse_proc_stat(&s))
            .unwrap_or_default();

        let total_delta = self
            .prev_total
            .map(|p| cur_total.total().saturating_sub(p.total()))
            .unwrap_or(0);

        let core_usages: Vec<CoreUsage> = cur_cores
            .iter()
            .enumerate()
            .map(|(i, &cur)| {
                self.prev_cores
                    .get(i)
                    .copied()
                    .map(|prev| CpuTimes::delta_usage(prev, cur))
                    .unwrap_or_default()
            })
            .collect();

        // 2. /proc/meminfo -> total / used / cache
        let mem = std::fs::read_to_string("/proc/meminfo")
            .map(|s| parse_meminfo(&s))
            .unwrap_or_default();

        // 3. /proc/<pid>/{stat,status} -> running non-kernel processes
        let mut next_procs = HashMap::new();
        let mut entries = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir("/proc") {
            for entry in read_dir.flatten() {
                let fname = entry.file_name();
                let Some(name_str) = fname.to_str() else {
                    continue;
                };
                if !name_str.bytes().all(|b| b.is_ascii_digit()) {
                    continue;
                }
                let Ok(pid) = name_str.parse::<u32>() else {
                    continue;
                };
                let proc_path = entry.path();
                let Ok(stat_raw) = std::fs::read_to_string(proc_path.join("stat")) else {
                    continue;
                };
                let Some(parsed) = parse_proc_pid_stat(&stat_raw) else {
                    continue;
                };
                // Skip kernel threads (no user-space resident pages)
                if parsed.rss_pages == 0 {
                    continue;
                }
                next_procs.insert(pid, parsed.cpu_ticks);

                let (uid, vm_rss_kib) = std::fs::read_to_string(proc_path.join("status"))
                    .map(|s| parse_proc_status(&s))
                    .unwrap_or((None, parsed.rss_pages * 4));
                let ram_mib = (vm_rss_kib / 1024) as u32;
                if ram_mib == 0 {
                    continue;
                }

                let cpu_pct = if total_delta > 0
                    && let Some(&prev_ticks) = self.prev_procs.get(&pid)
                {
                    let dt = parsed.cpu_ticks.saturating_sub(prev_ticks);
                    ((dt * 100 + total_delta / 2) / total_delta).min(100) as u32
                } else {
                    0
                };

                let (label, icon, protected) = classify_process(parsed.comm);
                let owned_by_user = self.my_uid.is_some() && uid == self.my_uid;
                let stoppable = owned_by_user && !protected && pid > 1 && pid != self.my_pid;

                entries.push(ProcEntry {
                    pid,
                    name: label,
                    icon,
                    ram_mib,
                    cpu_pct,
                    stoppable,
                });
            }
        }

        self.prev_total = Some(cur_total);
        self.prev_cores = cur_cores;
        self.prev_procs = next_procs;
        self.sample_count = self.sample_count.saturating_add(1);

        (core_usages, mem, entries)
    }

    fn reset(&mut self) {
        self.prev_total = None;
        self.prev_cores.clear();
        self.prev_procs.clear();
        self.sample_count = 0;
    }
}

// ---------------------------------------------------------------------------
// Non-Linux (WASM / preview) deterministic fallback
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "linux"))]
struct DemoApp {
    pid: u32,
    name: &'static str,
    icon: SystemIcon,
    ram: u32,
    cpu: u32,
}

#[cfg(not(target_os = "linux"))]
const DEMO_APPS: [DemoApp; 5] = [
    DemoApp { pid: 101, name: "Browser", icon: SystemIcon::Language, ram: 684, cpu: 12 },
    DemoApp { pid: 102, name: "Files", icon: SystemIcon::Storage, ram: 146, cpu: 5 },
    DemoApp { pid: 103, name: "Settings", icon: SystemIcon::Settings, ram: 112, cpu: 4 },
    DemoApp { pid: 104, name: "Calendar", icon: SystemIcon::History, ram: 84, cpu: 3 },
    DemoApp { pid: 105, name: "Keyboard", icon: SystemIcon::Widgets, ram: 48, cpu: 2 },
];

// ---------------------------------------------------------------------------
// Monitor widget state
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(crate) struct Monitor {
    sort_by: SortBy,
    rows: HashMap<u32, RowMotion>,
    stopped_pids: Vec<u32>,
    cores: Vec<CoreUsage>,
    mem: MemSnapshot,
    procs: Vec<ProcEntry>,
    last_sample_at: Option<f64>,
    #[cfg(target_os = "linux")]
    collector: LinuxCollector,
}

impl Monitor {
    /// Drop cached `/proc` snapshots when leaving the System Monitor page so
    /// no stale delta or process list stays resident in memory.
    pub(crate) fn reset_live(&mut self) {
        self.last_sample_at = None;
        self.stopped_pids.clear();
        self.rows.clear();
        #[cfg(target_os = "linux")]
        self.collector.reset();
    }

    fn panel_height(&self) -> f32 {
        let core_count = self.cores.len().max(1);
        let core_rows = core_count.div_ceil(2);
        // Header (34) + core rows (25 each) + memory block (86)
        34.0 + core_rows as f32 * 25.0 + 86.0
    }

    pub(crate) fn content_height(&self) -> f32 {
        let running = self
            .procs
            .iter()
            .filter(|p| !self.stopped_pids.contains(&p.pid))
            .count();
        self.panel_height() + 77.0 + running.max(1) as f32 * ROW_HEIGHT
    }

    #[cfg(target_os = "linux")]
    fn maybe_sample(&mut self, f: &mut Frame<'_>, now: f64, active: bool) {
        if !active {
            return;
        }
        let interval = if self.collector.sample_count <= 1 {
            FIRST_DELTA_SECS
        } else {
            SAMPLE_INTERVAL_SECS
        };
        let due = match self.last_sample_at {
            None => true,
            Some(prev) => now - prev >= interval || now < prev,
        };
        if due {
            let (cores, mem, procs) = self.collector.sample();
            self.cores = cores;
            self.mem = mem;
            self.procs = procs;
            self.stopped_pids
                .retain(|pid| self.procs.iter().any(|p| p.pid == *pid));
            self.last_sample_at = Some(now);
            let next_interval = if self.collector.sample_count <= 1 {
                FIRST_DELTA_SECS
            } else {
                SAMPLE_INTERVAL_SECS
            };
            f.wake_at(now + next_interval);
        } else if let Some(prev) = self.last_sample_at {
            f.wake_at(prev + interval);
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn maybe_sample(&mut self, f: &mut Frame<'_>, now: f64, active: bool) {
        if !active && !self.cores.is_empty() {
            return;
        }
        let tick = if !active || f.reduced_motion() {
            0.0
        } else {
            let tick = (now * 2.0).floor();
            f.wake_at((tick + 1.0) / 2.0);
            tick as f32
        };
        let mut app_ram = 0_u32;
        let mut app_cpu = 0_u32;
        let mut procs = Vec::with_capacity(DEMO_APPS.len());
        for app in &DEMO_APPS {
            let phase = tick * 0.49 + app.cpu as f32;
            let ram = app
                .ram
                .saturating_add_signed((phase.sin() * 12.0).round() as i32);
            let cpu = app
                .cpu
                .saturating_add_signed((phase.cos() * 3.0).round() as i32);
            if !self.stopped_pids.contains(&app.pid) {
                app_ram += ram;
                app_cpu += cpu;
            }
            procs.push(ProcEntry {
                pid: app.pid,
                name: app.name.into(),
                icon: app.icon,
                ram_mib: ram,
                cpu_pct: cpu,
                stoppable: true,
            });
        }
        self.cores = (0..8)
            .map(|core| {
                let activity = (tick * 0.42 + core as f32 * 1.17).sin();
                let user_pct = (app_cpu as f32 * (0.52 + activity * 0.40)).round().clamp(0.0, 96.0) as u32;
                let sys_pct = 4 + (core as u32 % 4);
                CoreUsage { user_pct, sys_pct }
            })
            .collect();
        let used_mib = (app_ram + 1_248) as u64;
        let cache_mib = (760 + ((tick * 0.28).sin() * 120.0) as i32).max(0) as u64;
        self.mem = MemSnapshot {
            total_kib: 6_144 * 1024,
            used_kib: used_mib * 1024,
            cache_kib: cache_mib * 1024,
        };
        self.procs = procs;
        self.last_sample_at = Some(now);
    }

    pub(crate) fn paint(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        id: u64,
        p: &Palette,
        now: f64,
        active: bool,
    ) -> bool {
        self.maybe_sample(f, now, active);

        let Rect { x, y, width, .. } = bounds;
        let panel_h = self.panel_height();
        let panel = Rect { x, y, width, height: panel_h };
        f.paint_rect(panel, 18.0, p.card_elevated);

        let core_count = self.cores.len();
        let cpu_title = if core_count == 1 {
            "CPU · 1 core".to_string()
        } else {
            format!("CPU · {core_count} cores")
        };
        label(
            f,
            Rect { x: x + 12.0, y: y + 8.0, width: width - 24.0, height: 23.0 },
            &cpu_title,
            p.on_surface,
            16.0,
            0,
        );

        let column = (width - 34.0) / 2.0;
        for (core, usage) in self.cores.iter().enumerate() {
            let left = x + 12.0 + (core % 2) as f32 * (column + 10.0);
            let top = y + 34.0 + (core / 2) as f32 * 25.0;
            let total_pct = (usage.user_pct + usage.sys_pct).min(100);
            let rect = Rect { x: left, y: top, width: column, height: 22.0 };
            label(f, Rect { width: 18.0, ..rect }, &(core + 1).to_string(), p.on_surface_variant, 12.0, 0);
            label(f, Rect { x: left + column - 34.0, width: 34.0, ..rect }, &format!("{total_pct}%"), p.on_surface, 12.0, 2);
            meter(
                f,
                Rect { x: left + 18.0, y: top + 6.0, width: (column - 56.0).max(20.0), height: 10.0 },
                p.surface_container,
                &[
                    (usage.user_pct as f32 / 100.0, APP_COLOR),
                    (usage.sys_pct as f32 / 100.0, SYSTEM_COLOR),
                ],
            );
        }

        let mem_y = y + panel_h - 73.0;
        let memory = Rect { x: x + 12.0, y: mem_y, width: width - 24.0, height: 24.0 };
        label(f, Rect { width: 56.0, ..memory }, "Memory", p.on_surface, 13.0, 0);
        let mem_label = if self.mem.total_kib > 0 {
            format!("{:.2} / {:.1} GiB", self.mem.used_gib(), self.mem.total_gib())
        } else {
            "Reading…".to_string()
        };
        label(f, memory, &mem_label, p.on_surface, 13.0, 2);

        let total_f = self.mem.total_kib.max(1) as f32;
        let used_frac = (self.mem.used_kib as f32 / total_f).clamp(0.0, 1.0);
        let cache_frac = (self.mem.cache_kib as f32 / total_f).clamp(0.0, 1.0 - used_frac);
        meter(
            f,
            Rect { y: mem_y + 28.0, height: 10.0, ..memory },
            p.surface_container,
            &[(used_frac, APP_COLOR), (cache_frac, CACHE_COLOR)],
        );
        label(
            f,
            Rect { y: mem_y + 41.0, height: 20.0, ..memory },
            "Memory: used / cache",
            p.on_surface_variant,
            11.0,
            0,
        );

        let header_y = y + panel_h + 16.0;
        label(f, Rect { x, y: header_y, width, height: 28.0 }, "Running apps", p.on_surface, 19.0, 0);
        let button = Rect { x: x + width - 44.0, y: header_y - 8.0, width: 44.0, height: 44.0 };
        let sort = f.target(id + 539, button, "Sort running apps", true, Role::Button);
        f.state_layer(sort, 22.0, p.on_surface);
        f.paint_system_icon(button.inset(11.0), SystemIcon::Tune, p.on_surface);

        let total_ram_mib = self.mem.total_mib();
        let mut order: Vec<usize> = (0..self.procs.len())
            .filter(|&i| !self.stopped_pids.contains(&self.procs[i].pid))
            .collect();
        order.sort_by_key(|&i| {
            let proc = &self.procs[i];
            std::cmp::Reverse(self.sort_by.score(proc.ram_mib, proc.cpu_pct, total_ram_mib))
        });
        #[cfg(target_os = "linux")]
        order.truncate(MAX_VISIBLE_PROCS);

        let active_pids: Vec<u32> = order.iter().map(|&i| self.procs[i].pid).collect();
        self.rows.retain(|pid, _| active_pids.contains(pid));

        let list_top = y + panel_h + 54.0;
        for (rank, &index) in order.iter().enumerate() {
            let proc = self.procs[index].clone();
            let to = rank as f32 * ROW_HEIGHT;
            let motion = self.rows.entry(proc.pid).or_insert(RowMotion {
                from: to,
                to,
                started: now,
            });
            if f.reduced_motion() || !active {
                *motion = RowMotion { from: to, to, started: now };
            } else if (motion.to - to).abs() > 0.5 {
                *motion = RowMotion { from: motion.position(now), to, started: now };
            }
            let offset = motion.position(now);
            if active && (offset - to).abs() > 0.01 {
                f.continuous(bounds);
            }
            let row_y = list_top + offset;
            let row = Rect { x, y: row_y, width, height: ROW_HEIGHT };
            f.paint_rect(Rect { height: ROW_HEIGHT - 4.0, ..row }, 13.0, p.card_elevated);
            let icon = Rect { x: x + 9.0, y: row_y + 9.0, width: 32.0, height: 32.0 };
            f.paint_rect(icon, 10.0, p.primary_container);
            f.paint_system_icon(icon.inset(7.0), proc.icon, p.on_primary_container);
            let info = Rect { x: x + 50.0, y: row_y + 4.0, width: width - 124.0, height: 23.0 };
            label(f, info, &proc.name, p.on_surface, 15.0, 0);
            label(
                f,
                Rect { y: row_y + 25.0, height: 19.0, ..info },
                &format!("{} MiB · {}% CPU", proc.ram_mib, proc.cpu_pct),
                p.on_surface_variant,
                12.0,
                0,
            );
            let stop = Rect { x: x + width - 66.0, y: row_y + 3.0, width: 58.0, height: 44.0 };
            if proc.stoppable {
                let target = f.target(
                    id + 540 + (proc.pid as u64 % 4096),
                    stop,
                    &format!("Stop {}", proc.name),
                    true,
                    Role::Button,
                );
                f.paint_rect(stop.inset(4.0), 16.0, p.primary_container);
                f.state_layer(target, 16.0, p.on_primary_container);
                label(f, stop, "Stop", p.on_primary_container, 13.0, 1);
                if target.clicked {
                    #[cfg(target_os = "linux")]
                    {
                        let _ = std::process::Command::new("kill")
                            .args(["-TERM", &proc.pid.to_string()])
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status();
                    }
                    self.stopped_pids.push(proc.pid);
                    f.wake_at(now + 0.15);
                }
            } else {
                f.paint_rect(stop.inset(6.0), 14.0, p.surface_container);
                label(f, stop, "Sys", p.on_surface_variant, 11.0, 1);
            }
        }
        if order.is_empty() {
            label(
                f,
                Rect { x, y: list_top, width, height: 32.0 },
                "No running apps",
                p.on_surface_variant,
                14.0,
                0,
            );
        }
        sort.clicked
    }

    pub(crate) fn paint_sort_sheet(
        &mut self,
        f: &mut Frame<'_>,
        bounds: Rect,
        id: u64,
        p: &Palette,
        progress: f32,
        feedback: Option<SelectionDismiss>,
        now: f64,
    ) -> (Option<u64>, bool) {
        let height = bounds.height.min(228.0);
        let width = bounds.width.min(560.0);
        let sheet = Rect {
            x: bounds.x + (bounds.width - width) / 2.0,
            y: bounds.y + bounds.height - height * progress,
            width,
            height: height + 24.0,
        };
        let over_sheet = f.pointer_in(sheet);
        let dismiss = f.without_pointer_input(over_sheet, |f| {
            f.target(id, bounds, "Dismiss sort options", true, Role::Button)
        });
        f.paint_rect(sheet, 24.0, p.card_elevated);
        f.paint_rect(
            Rect { x: sheet.x + (width - 32.0) / 2.0, y: sheet.y + 9.0, width: 32.0, height: 4.0 },
            2.0,
            p.outline,
        );
        label(
            f,
            Rect { x: sheet.x + 20.0, y: sheet.y + 22.0, width: width - 40.0, height: 35.0 },
            "Sort running apps",
            p.on_surface,
            19.0,
            0,
        );
        let options = [(SortBy::Cpu, "CPU"), (SortBy::Memory, "Memory"), (SortBy::Both, "Both")];
        let row_height = ((height - 64.0) / 3.0).clamp(20.0, 51.0);
        for (index, (mode, name)) in options.into_iter().enumerate() {
            let row = Rect {
                x: sheet.x + 12.0,
                y: sheet.y + 60.0 + index as f32 * row_height,
                width: width - 24.0,
                height: row_height,
            };
            let choice = id + 1 + index as u64;
            if let Some(feedback) = feedback {
                feedback.paint_feedback(f, choice, row, p.primary, now);
            }
            let response = f.preference_row_at(choice, row, name, Role::Radio, p.on_surface, |f, _| {
                paint_radio(
                    f,
                    Rect { x: row.x + 10.0, y: row.y + (row_height - 24.0) / 2.0, width: 24.0, height: 24.0 },
                    self.sort_by == mode,
                    p,
                );
                label(f, Rect { x: row.x + 48.0, width: row.width - 48.0, ..row }, name, p.on_surface, 16.0, 0);
            });
            if response.clicked {
                self.sort_by = mode;
                return (Some(choice), false);
            }
        }
        (None, dismiss.clicked)
    }
}

fn label(f: &mut Frame<'_>, bounds: Rect, title: &str, color: Color, size: f32, align: u8) {
    f.styled_text(bounds, title, color, text_style(size, 500, align));
}

fn meter(f: &mut Frame<'_>, bounds: Rect, track: Color, levels: &[(f32, Color)]) {
    const BARS: usize = 14;
    let slot = bounds.width / BARS as f32;
    let mut end = 0;
    for &(fraction, color) in levels {
        let next = (end + (fraction * BARS as f32).round() as usize).min(BARS);
        for bar in end..next {
            f.paint_rect(
                Rect { x: bounds.x + bar as f32 * slot, width: (slot - 1.0).max(1.0), ..bounds },
                1.0,
                color,
            );
        }
        end = next;
    }
    for bar in end..BARS {
        f.paint_rect(
            Rect { x: bounds.x + bar as f32 * slot, width: (slot - 1.0).max(1.0), ..bounds },
            1.0,
            track,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat_and_computes_delta() {
        let s1 = "\
cpu  100 20 30 800 10 5 5 0 0 0
cpu0 50 10 15 400 5 2 3 0 0 0
cpu1 50 10 15 400 5 3 2 0 0 0
intr 12345
";
        let s2 = "\
cpu  150 20 50 820 10 5 15 0 0 0
cpu0 80 10 25 410 5 2 8 0 0 0
cpu1 70 10 25 410 5 3 7 0 0 0
";
        let (_, c1) = parse_proc_stat(s1);
        let (_, c2) = parse_proc_stat(s2);
        assert_eq!(c1.len(), 2);
        assert_eq!(c2.len(), 2);
        // cpu0: du=30, ds=10+5=15, idle=10 -> dt=55 -> user=55%, sys=27%
        let u0 = CpuTimes::delta_usage(c1[0], c2[0]);
        assert_eq!(u0.user_pct, 55);
        assert_eq!(u0.sys_pct, 27);
    }

    #[test]
    fn parses_meminfo_btop_formula() {
        let raw = "\
MemTotal:        5842000 kB
MemFree:          400000 kB
MemAvailable:    3200000 kB
Buffers:          150000 kB
Cached:          2100000 kB
Shmem:            200000 kB
SReclaimable:     250000 kB
";
        let m = parse_meminfo(raw);
        assert_eq!(m.total_kib, 5_842_000);
        assert_eq!(m.used_kib, 2_642_000);
        assert_eq!(m.cache_kib, 2_300_000);
    }

    #[test]
    fn parses_proc_pid_stat_with_parens_and_spaces() {
        let line = "4210 (Web (Content) 1) S 1 4210 4210 0 -1 4194304 100 0 0 0 250 75 0 0 20 0 12 0 1000 50000000 4096 18446744073709551615";
        let p = parse_proc_pid_stat(line).expect("valid stat line");
        assert_eq!(p.comm, "Web (Content) 1");
        assert_eq!(p.cpu_ticks, 325);
        assert_eq!(p.rss_pages, 4096);
    }

    #[test]
    fn parses_proc_status_uid_and_rss() {
        let raw = "Name:\twisp\nUid:\t1000\t1000\t1000\t1000\nVmSize:\t900000 kB\nVmRSS:\t131072 kB\n";
        assert_eq!(parse_proc_status(raw), (Some(1000), 131_072));
    }
}
