// SPDX-License-Identifier: GPL-3.0-only
//! Linux FunctionFS v2 + ConfigFS USB Mass Storage gadget driver with automatic ConfigFS fallback.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{symlink, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use crate::fat32_rescue::{Fat32RescueDisk, RescueAction, SharedFat32Lun};
use crate::os_ffi;
use crate::ums_protocol::{BotEngine, LunBackend, StepOutcome, UmsTransport};

pub const FUNCTIONFS_STRINGS_MAGIC: u32 = 2;
pub const FUNCTIONFS_DESCRIPTORS_MAGIC_V2: u32 = 3;

pub const FUNCTIONFS_HAS_FS_DESC: u32 = 1;
pub const FUNCTIONFS_HAS_HS_DESC: u32 = 2;
pub const FUNCTIONFS_HAS_SS_DESC: u32 = 4;
pub const FUNCTIONFS_ALL_CTRL_RECIP: u32 = 64;

pub const FFS_EVENT_BIND: u8 = 0;
pub const FFS_EVENT_UNBIND: u8 = 1;
pub const FFS_EVENT_ENABLE: u8 = 2;
pub const FFS_EVENT_DISABLE: u8 = 3;
pub const FFS_EVENT_SETUP: u8 = 4;

pub const USB_BULK_GET_MAX_LUN: u8 = 0xFE;
pub const USB_BULK_RESET: u8 = 0xFF;

const FFS_MOUNT_DIR: &str = "/dev/ffs-spectre-ums";
const CONFIGFS_ROOT: &str = "/sys/kernel/config";
const GADGET_NAME: &str = "spectre_rescue";
const FALLBACK_LUN0_PATH: &str = "/run/spectre-debug/rescue-lun0.img";

/// Parsed 12-byte Linux `struct usb_functionfs_event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FfsEvent {
    pub event_type: u8,
    pub bm_request_type: u8,
    pub b_request: u8,
    pub w_value: u16,
    pub w_index: u16,
    pub w_length: u16,
}

impl FfsEvent {
    pub fn parse(raw: &[u8]) -> Option<Self> {
        if raw.len() < 12 {
            return None;
        }
        Some(Self {
            bm_request_type: raw[0],
            b_request: raw[1],
            w_value: u16::from_le_bytes([raw[2], raw[3]]),
            w_index: u16::from_le_bytes([raw[4], raw[5]]),
            w_length: u16::from_le_bytes([raw[6], raw[7]]),
            event_type: raw[8],
        })
    }
}

/// Builds the exact Linux `FUNCTIONFS_DESCRIPTORS_MAGIC_V2` payload for USB Mass Storage BOT
/// across Full-Speed, High-Speed, and SuperSpeed (Interface + Bulk-IN + Bulk-OUT).
pub fn build_ffs_descriptors_v2() -> Vec<u8> {
    let flags = FUNCTIONFS_HAS_FS_DESC
        | FUNCTIONFS_HAS_HS_DESC
        | FUNCTIONFS_HAS_SS_DESC
        | FUNCTIONFS_ALL_CTRL_RECIP;

    let intf_desc: [u8; 9] = [
        9,    // bLength
        0x04, // USB_DT_INTERFACE
        0,    // bInterfaceNumber
        0,    // bAlternateSetting
        2,    // bNumEndpoints
        0x08, // Mass Storage
        0x06, // SCSI Transparent
        0x50, // Bulk-Only Transport
        1,    // iInterface (string index 1)
    ];

    let ep_desc = |addr: u8, max_pkt: u16| -> [u8; 7] {
        let m = max_pkt.to_le_bytes();
        [
            7,    // bLength (usb_endpoint_descriptor_no_audio)
            0x05, // USB_DT_ENDPOINT
            addr, // bEndpointAddress
            0x02, // USB_ENDPOINT_XFER_BULK
            m[0], m[1], // wMaxPacketSize LE
            0,    // bInterval
        ]
    };

    let ss_comp_desc: [u8; 6] = [
        6,    // bLength
        0x30, // USB_DT_SS_ENDPOINT_COMP
        15,   // bMaxBurst = 15 (16 packets)
        0,    // bmAttributes
        0, 0, // wBytesPerInterval
    ];

    // Header: magic (4) + length (4) + flags (4) + fs_count (4) + hs_count (4) + ss_count (4) = 24
    // FS: 9 + 7 + 7 = 23
    // HS: 9 + 7 + 7 = 23
    // SS: 9 + 7 + 6 + 7 + 6 = 35
    let total_len: u32 = 24 + 23 + 23 + 35;
    let mut buf = Vec::with_capacity(total_len as usize);

    buf.extend_from_slice(&FUNCTIONFS_DESCRIPTORS_MAGIC_V2.to_le_bytes());
    buf.extend_from_slice(&total_len.to_le_bytes());
    buf.extend_from_slice(&flags.to_le_bytes());
    buf.extend_from_slice(&3u32.to_le_bytes()); // fs_count
    buf.extend_from_slice(&3u32.to_le_bytes()); // hs_count
    buf.extend_from_slice(&5u32.to_le_bytes()); // ss_count

    // Full-Speed
    buf.extend_from_slice(&intf_desc);
    buf.extend_from_slice(&ep_desc(0x81, 64));
    buf.extend_from_slice(&ep_desc(0x02, 64));

    // High-Speed
    buf.extend_from_slice(&intf_desc);
    buf.extend_from_slice(&ep_desc(0x81, 512));
    buf.extend_from_slice(&ep_desc(0x02, 512));

    // SuperSpeed
    buf.extend_from_slice(&intf_desc);
    buf.extend_from_slice(&ep_desc(0x81, 1024));
    buf.extend_from_slice(&ss_comp_desc);
    buf.extend_from_slice(&ep_desc(0x02, 1024));
    buf.extend_from_slice(&ss_comp_desc);

    buf
}

/// Builds the Linux `FUNCTIONFS_STRINGS_MAGIC` payload (`en-US` 0x0409).
pub fn build_ffs_strings() -> Vec<u8> {
    let label = b"SpectreOS Rescue UMS\0";
    let total_len: u32 = (16 + 2 + label.len()) as u32;
    let mut buf = Vec::with_capacity(total_len as usize);
    buf.extend_from_slice(&FUNCTIONFS_STRINGS_MAGIC.to_le_bytes());
    buf.extend_from_slice(&total_len.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes()); // str_count
    buf.extend_from_slice(&1u32.to_le_bytes()); // lang_count
    buf.extend_from_slice(&0x0409u16.to_le_bytes());
    buf.extend_from_slice(label);
    buf
}

/// Active USB gadget backend mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetMode {
    FunctionFs,
    ConfigFsFallback,
}

impl GadgetMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::FunctionFs => "FunctionFS v2 (userspace BOT)",
            Self::ConfigFsFallback => "ConfigFS mass_storage.0 (kernel fallback)",
        }
    }
}

/// Descriptor for an additional block LUN to export alongside LUN 0.
pub struct ExtraLunSpec {
    pub path: PathBuf,
    pub read_only: bool,
    pub backend: Box<dyn LunBackend>,
}

/// Running USB Mass Storage rescue gadget handle.
pub struct RescueGadget {
    mode: GadgetMode,
    shared_lun0: Arc<Mutex<Fat32RescueDisk>>,
    stop_flag: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    fallback_img_path: Option<PathBuf>,
    fallback_last_mtime: Option<SystemTime>,
    last_cmd_snapshot: Option<RescueAction>,
}

impl RescueGadget {
    pub fn mode(&self) -> GadgetMode {
        self.mode
    }

    /// Starts the USB Mass Storage gadget, attempting FunctionFS first and falling back
    /// automatically to ConfigFS `mass_storage.0` on any setup failure.
    pub fn start(
        shared_lun0: Arc<Mutex<Fat32RescueDisk>>,
        extra_luns: Vec<ExtraLunSpec>,
    ) -> io::Result<Self> {
        match Self::start_functionfs(shared_lun0.clone(), extra_luns) {
            Ok(gadget) => Ok(gadget),
            Err((ffs_err, recovered_specs)) => {
                eprintln!(
                    "spectre-boot-rescue: FunctionFS init failed ({}); falling back to ConfigFS mass_storage.0",
                    ffs_err
                );
                Self::start_configfs_fallback(shared_lun0, recovered_specs)
            }
        }
    }

    fn start_functionfs(
        shared_lun0: Arc<Mutex<Fat32RescueDisk>>,
        extra_luns: Vec<ExtraLunSpec>,
    ) -> Result<Self, (io::Error, Vec<ExtraLunSpec>)> {
        if let Err(e) = ensure_configfs_mounted() {
            return Err((e, extra_luns));
        }
        teardown_existing_gadgets();

        let udc = match wait_for_udc(Duration::from_secs(3)) {
            Some(u) => u,
            None => {
                return Err((
                    io::Error::new(io::ErrorKind::NotFound, "no UDC found under /sys/class/udc"),
                    extra_luns,
                ));
            }
        };

        // Linux f_fs requires ConfigFS `functions/ffs.<name>` to exist BEFORE mounting
        // `mount -t functionfs <name> <mountpoint>` with matching instance name `"ums"`.
        if let Err(e) = prepare_configfs_gadget("ffs.ums", "0x0300", None, &[]) {
            teardown_existing_gadgets();
            return Err((e, extra_luns));
        }

        if let Err(e) = fs::create_dir_all(FFS_MOUNT_DIR) {
            teardown_existing_gadgets();
            return Err((e, extra_luns));
        }
        let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
        if let Err(e) = os_ffi::linux_mount(Some("ums"), FFS_MOUNT_DIR, Some("functionfs"), 0) {
            teardown_existing_gadgets();
            return Err((e, extra_luns));
        }

        let ep0_path = Path::new(FFS_MOUNT_DIR).join("ep0");
        let mut ep0 = match OpenOptions::new().read(true).write(true).open(&ep0_path) {
            Ok(f) => f,
            Err(e) => {
                let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
                teardown_existing_gadgets();
                return Err((e, extra_luns));
            }
        };

        if let Err(e) = ep0.write_all(&build_ffs_descriptors_v2()) {
            drop(ep0);
            let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
            teardown_existing_gadgets();
            return Err((e, extra_luns));
        }
        if let Err(e) = ep0.write_all(&build_ffs_strings()) {
            drop(ep0);
            let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
            teardown_existing_gadgets();
            return Err((e, extra_luns));
        }

        // Start ep0 handler BEFORE binding UDC so synchronous BIND/ENABLE/SETUP events
        // (such as GET_MAX_LUN) are answered immediately.
        let max_lun = extra_luns.len() as u8;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let usb_enabled = Arc::new(AtomicBool::new(false));
        let reset_pending = Arc::new(AtomicBool::new(false));

        let ep0_stop = stop_flag.clone();
        let ep0_enabled = usb_enabled.clone();
        let ep0_reset = reset_pending.clone();
        let ep0_thread = thread::spawn(move || {
            run_ep0_loop(ep0, max_lun, ep0_stop, ep0_enabled, ep0_reset);
        });

        if let Err(e) = bind_configfs_gadget(&udc) {
            stop_flag.store(true, Ordering::SeqCst);
            teardown_existing_gadgets();
            let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
            let _ = ep0_thread.join();
            return Err((e, extra_luns));
        }

        let mut all_luns: Vec<Box<dyn LunBackend>> = Vec::with_capacity(1 + extra_luns.len());
        all_luns.push(Box::new(SharedFat32Lun(shared_lun0.clone())));
        for spec in extra_luns {
            all_luns.push(spec.backend);
        }

        let bot_stop = stop_flag.clone();
        let bot_enabled = usb_enabled.clone();
        let bot_reset = reset_pending.clone();
        let bot_thread = thread::spawn(move || {
            run_ffs_bot_loop(all_luns, bot_stop, bot_enabled, bot_reset);
        });

        Ok(Self {
            mode: GadgetMode::FunctionFs,
            shared_lun0,
            stop_flag,
            threads: vec![ep0_thread, bot_thread],
            fallback_img_path: None,
            fallback_last_mtime: None,
            last_cmd_snapshot: None,
        })
    }

    fn start_configfs_fallback(
        shared_lun0: Arc<Mutex<Fat32RescueDisk>>,
        extra_luns: Vec<ExtraLunSpec>,
    ) -> io::Result<Self> {
        ensure_configfs_mounted()?;
        teardown_existing_gadgets();

        if let Some(parent) = Path::new(FALLBACK_LUN0_PATH).parent() {
            fs::create_dir_all(parent)?;
        }
        {
            let guard = shared_lun0.lock().unwrap_or_else(|e| e.into_inner());
            fs::write(FALLBACK_LUN0_PATH, guard.as_bytes())?;
        }

        let udc = wait_for_udc(Duration::from_secs(3)).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "no UDC found under /sys/class/udc")
        })?;
        let extra_paths: Vec<(PathBuf, bool)> = extra_luns
            .iter()
            .map(|e| (e.path.clone(), e.read_only))
            .collect();

        prepare_configfs_gadget(
            "mass_storage.0",
            "0x0200",
            Some(Path::new(FALLBACK_LUN0_PATH)),
            &extra_paths,
        )?;
        bind_configfs_gadget(&udc)?;

        let mtime = fs::metadata(FALLBACK_LUN0_PATH)
            .ok()
            .and_then(|m| m.modified().ok());
        Ok(Self {
            mode: GadgetMode::ConfigFsFallback,
            shared_lun0,
            stop_flag: Arc::new(AtomicBool::new(false)),
            threads: Vec::new(),
            fallback_img_path: Some(PathBuf::from(FALLBACK_LUN0_PATH)),
            fallback_last_mtime: mtime,
            last_cmd_snapshot: None,
        })
    }

    /// Checks LUN 0 for a newly written host rescue command (`CMD.TXT` or trigger file).
    pub fn poll_action(&mut self) -> Option<RescueAction> {
        if let Some(ref img_path) = self.fallback_img_path {
            let cur_mtime = fs::metadata(img_path).ok().and_then(|m| m.modified().ok());
            if cur_mtime != self.fallback_last_mtime {
                self.fallback_last_mtime = cur_mtime;
                if let Ok(bytes) = fs::read(img_path) {
                    let mut guard = self.shared_lun0.lock().unwrap_or_else(|e| e.into_inner());
                    *guard = Fat32RescueDisk::from_bytes(bytes);
                }
            }
        }
        let action = {
            let guard = self.shared_lun0.lock().unwrap_or_else(|e| e.into_inner());
            guard.scan_pending_command()
        };
        if action.is_some() && action != self.last_cmd_snapshot {
            self.last_cmd_snapshot = action;
            return action;
        }
        if action.is_none() {
            self.last_cmd_snapshot = None;
        }
        None
    }

    /// Tears down the active USB gadget and joins worker threads.
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        // Unbind UDC first so blocked FunctionFS ep_out/ep_in I/O wakes up with -ESHUTDOWN.
        teardown_existing_gadgets();
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
        if self.mode == GadgetMode::FunctionFs {
            let _ = os_ffi::linux_umount2(FFS_MOUNT_DIR, 0);
        }
    }
}

impl Drop for RescueGadget {
    fn drop(&mut self) {
        self.stop();
    }
}

fn ensure_configfs_mounted() -> io::Result<()> {
    let gadget_dir = Path::new(CONFIGFS_ROOT).join("usb_gadget");
    if gadget_dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(CONFIGFS_ROOT)?;
    os_ffi::linux_mount(Some("none"), CONFIGFS_ROOT, Some("configfs"), 0)
}

/// Unbinds any active gadgets under `/sys/kernel/config/usb_gadget` and cleans up our gadget.
pub fn teardown_existing_gadgets() {
    let gadget_root = Path::new(CONFIGFS_ROOT).join("usb_gadget");
    let Ok(entries) = fs::read_dir(&gadget_root) else {
        return;
    };
    let mut unbound_any = false;
    for entry in entries.flatten() {
        let gdir = entry.path();
        if !gdir.is_dir() {
            continue;
        }
        let udc_path = gdir.join("UDC");
        if let Ok(cur) = fs::read_to_string(&udc_path) {
            if !cur.trim().is_empty() {
                let _ = fs::write(&udc_path, "\n");
                unbound_any = true;
            }
        }
    }
    if unbound_any {
        thread::sleep(Duration::from_millis(150));
    }

    let ours = gadget_root.join(GADGET_NAME);
    if ours.exists() {
        for link in [
            ours.join("configs/c.1/ffs.ums"),
            ours.join("configs/c.1/mass_storage.0"),
        ] {
            let _ = fs::remove_file(link);
        }
        let _ = fs::remove_dir(ours.join("configs/c.1/strings/0x409"));
        let _ = fs::remove_dir(ours.join("configs/c.1"));
        if let Ok(funcs) = fs::read_dir(ours.join("functions")) {
            for f in funcs.flatten() {
                if let Ok(sub) = fs::read_dir(f.path()) {
                    for s in sub.flatten() {
                        let _ = fs::remove_dir(s.path());
                    }
                }
                let _ = fs::remove_dir(f.path());
            }
        }
        let _ = fs::remove_dir(ours.join("functions"));
        let _ = fs::remove_dir(ours.join("strings/0x409"));
        let _ = fs::remove_dir(&ours);
    }
}

fn find_first_udc() -> Option<String> {
    let entries = fs::read_dir("/sys/class/udc").ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names.into_iter().next()
}

fn wait_for_udc(max_wait: Duration) -> Option<String> {
    let start = std::time::Instant::now();
    loop {
        if let Some(u) = find_first_udc() {
            return Some(u);
        }
        if start.elapsed() >= max_wait {
            return None;
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn serial_from_cmdline() -> String {
    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    for tok in cmdline.split_whitespace() {
        if let Some(val) = tok.strip_prefix("androidboot.serialno=") {
            let clean = val.trim_matches('"');
            if !clean.is_empty() {
                return clean.to_string();
            }
        }
    }
    "spectre-rescue".to_string()
}

fn prepare_configfs_gadget(
    func_dir_name: &str,
    bcd_usb: &str,
    fallback_lun0: Option<&Path>,
    extra_luns: &[(PathBuf, bool)],
) -> io::Result<()> {
    let gdir = Path::new(CONFIGFS_ROOT).join("usb_gadget").join(GADGET_NAME);
    fs::create_dir_all(&gdir)?;
    fs::write(gdir.join("idVendor"), "0x18d1")?;
    fs::write(gdir.join("idProduct"), "0xd002")?;
    fs::write(gdir.join("bcdDevice"), "0x0100")?;
    fs::write(gdir.join("bcdUSB"), bcd_usb)?;

    let strings_dir = gdir.join("strings/0x409");
    fs::create_dir_all(&strings_dir)?;
    fs::write(strings_dir.join("manufacturer"), "SpectreOS")?;
    fs::write(strings_dir.join("product"), "SpectreOS Boot Rescue")?;
    fs::write(strings_dir.join("serialnumber"), serial_from_cmdline())?;

    let cfg_dir = gdir.join("configs/c.1");
    fs::create_dir_all(cfg_dir.join("strings/0x409"))?;
    fs::write(cfg_dir.join("MaxPower"), "500")?;
    fs::write(
        cfg_dir.join("strings/0x409/configuration"),
        "Mass Storage Rescue",
    )?;

    let func_dir = gdir.join("functions").join(func_dir_name);
    fs::create_dir_all(&func_dir)?;

    if let Some(lun0_file) = fallback_lun0 {
        let _ = fs::write(func_dir.join("stall"), "1");
        configure_configfs_lun(&func_dir.join("lun.0"), lun0_file, false)?;
        for (idx, (path, ro)) in extra_luns.iter().enumerate() {
            let ldir = func_dir.join(format!("lun.{}", idx + 1));
            fs::create_dir_all(&ldir)?;
            configure_configfs_lun(&ldir, path, *ro)?;
        }
    }

    symlink(&func_dir, cfg_dir.join(func_dir_name))?;
    Ok(())
}

fn bind_configfs_gadget(udc: &str) -> io::Result<()> {
    let gdir = Path::new(CONFIGFS_ROOT).join("usb_gadget").join(GADGET_NAME);
    fs::write(gdir.join("UDC"), udc)?;
    Ok(())
}

fn configure_configfs_lun(lun_dir: &Path, file: &Path, read_only: bool) -> io::Result<()> {
    fs::write(lun_dir.join("removable"), "1")?;
    fs::write(lun_dir.join("ro"), if read_only { "1" } else { "0" })?;
    fs::write(lun_dir.join("file"), file.to_string_lossy().as_bytes())?;
    Ok(())
}

fn run_ep0_loop(
    mut ep0: File,
    max_lun: u8,
    stop_flag: Arc<AtomicBool>,
    usb_enabled: Arc<AtomicBool>,
    reset_pending: Arc<AtomicBool>,
) {
    let raw_fd = ep0.as_raw_fd();
    let mut ev_buf = [0u8; 12 * 8];
    while !stop_flag.load(Ordering::Relaxed) {
        let mut pfd = [os_ffi::PollFd {
            fd: raw_fd,
            events: os_ffi::POLLIN,
            revents: 0,
        }];
        match os_ffi::linux_poll(&mut pfd, 250) {
            Ok(0) => continue,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        let n = match ep0.read(&mut ev_buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted || e.kind() == io::ErrorKind::WouldBlock => {
                continue;
            }
            Err(_) => break,
        };
        for chunk in ev_buf[..n].chunks_exact(12) {
            let Some(ev) = FfsEvent::parse(chunk) else {
                continue;
            };
            match ev.event_type {
                FFS_EVENT_BIND | FFS_EVENT_ENABLE => {
                    if ev.event_type == FFS_EVENT_ENABLE {
                        usb_enabled.store(true, Ordering::SeqCst);
                    }
                }
                FFS_EVENT_DISABLE | FFS_EVENT_UNBIND => {
                    usb_enabled.store(false, Ordering::SeqCst);
                }
                FFS_EVENT_SETUP => {
                    let dir_in = (ev.bm_request_type & 0x80) != 0;
                    match ev.b_request {
                        USB_BULK_GET_MAX_LUN if dir_in => {
                            let _ = ep0.write_all(&[max_lun]);
                        }
                        USB_BULK_RESET if !dir_in => {
                            reset_pending.store(true, Ordering::SeqCst);
                            // Acknowledge zero-length OUT status on ep0.
                            let mut empty = [0u8; 0];
                            let _ = os_ffi::raw_read(raw_fd, &mut empty);
                        }
                        _ => {
                            // Stall unsupported control requests according to setup direction.
                            if dir_in {
                                let mut empty = [0u8; 0];
                                let _ = os_ffi::raw_read(raw_fd, &mut empty);
                            } else {
                                let _ = os_ffi::raw_write(raw_fd, &[]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

struct FunctionFsTransport {
    ep_in: File,
    ep_out: File,
}

impl UmsTransport for FunctionFsTransport {
    fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ep_out.read(buf)
    }

    fn write_in(&mut self, data: &[u8]) -> io::Result<()> {
        self.ep_in.write_all(data)
    }

    fn stall_in(&mut self) -> io::Result<()> {
        // In FunctionFS (f_fs.c), issuing read() on an IN endpoint halts it (returns EBADMSG).
        let mut dummy = [0u8; 1];
        match os_ffi::raw_read(self.ep_in.as_raw_fd(), &mut dummy) {
            Ok(_) => Ok(()),
            Err(e) if e.raw_os_error() == Some(74) => Ok(()), // EBADMSG = halted cleanly
            Err(_) => {
                // Fallback ZLP if controller rejects halt
                let _ = os_ffi::raw_write(self.ep_in.as_raw_fd(), &[]);
                Ok(())
            }
        }
    }

    fn stall_out(&mut self) -> io::Result<()> {
        // In FunctionFS (f_fs.c), issuing write() on an OUT endpoint halts it (returns EBADMSG).
        match os_ffi::raw_write(self.ep_out.as_raw_fd(), &[0]) {
            Ok(_) => Ok(()),
            Err(e) if e.raw_os_error() == Some(74) => Ok(()), // EBADMSG = halted cleanly
            Err(_) => Ok(()),
        }
    }
}

fn run_ffs_bot_loop(
    luns: Vec<Box<dyn LunBackend>>,
    stop_flag: Arc<AtomicBool>,
    usb_enabled: Arc<AtomicBool>,
    reset_pending: Arc<AtomicBool>,
) {
    let mut engine = BotEngine::new(luns);
    let ep1_path = Path::new(FFS_MOUNT_DIR).join("ep1");
    let ep2_path = Path::new(FFS_MOUNT_DIR).join("ep2");

    while !stop_flag.load(Ordering::Relaxed) {
        if !usb_enabled.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(50));
            continue;
        }

        // Open both endpoints O_RDWR because FunctionFS halts IN via read() and OUT via write().
        let ep_in = match OpenOptions::new().read(true).write(true).open(&ep1_path) {
            Ok(f) => f,
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        let ep_out = match OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(0)
            .open(&ep2_path)
        {
            Ok(f) => f,
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
                continue;
            }
        };

        let mut tr = FunctionFsTransport { ep_in, ep_out };
        while !stop_flag.load(Ordering::Relaxed) && usb_enabled.load(Ordering::Acquire) {
            if reset_pending.swap(false, Ordering::SeqCst) {
                engine.bulk_only_reset();
                let _ = os_ffi::ioctl_val(tr.ep_in.as_raw_fd(), os_ffi::FUNCTIONFS_CLEAR_HALT, 0);
                let _ = os_ffi::ioctl_val(tr.ep_out.as_raw_fd(), os_ffi::FUNCTIONFS_CLEAR_HALT, 0);
                let _ = os_ffi::ioctl_val(tr.ep_in.as_raw_fd(), os_ffi::FUNCTIONFS_FIFO_FLUSH, 0);
                let _ = os_ffi::ioctl_val(tr.ep_out.as_raw_fd(), os_ffi::FUNCTIONFS_FIFO_FLUSH, 0);
            }

            match engine.step(&mut tr) {
                Ok(StepOutcome::Processed { .. }) => {}
                Ok(StepOutcome::Idle) => thread::sleep(Duration::from_millis(5)),
                Ok(StepOutcome::Wedged) => thread::sleep(Duration::from_millis(10)),
                Ok(StepOutcome::Eof) | Err(_) => break,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffs_descriptors_v2_and_strings_layout_exact() {
        let desc = build_ffs_descriptors_v2();
        // 24-byte v2 header + 23B FS + 23B HS + 35B SS = 105 bytes
        assert_eq!(desc.len(), 105);
        assert_eq!(
            u32::from_le_bytes(desc[0..4].try_into().unwrap()),
            FUNCTIONFS_DESCRIPTORS_MAGIC_V2
        );
        assert_eq!(u32::from_le_bytes(desc[4..8].try_into().unwrap()), 105);
        assert_eq!(
            u32::from_le_bytes(desc[8..12].try_into().unwrap()),
            FUNCTIONFS_HAS_FS_DESC
                | FUNCTIONFS_HAS_HS_DESC
                | FUNCTIONFS_HAS_SS_DESC
                | FUNCTIONFS_ALL_CTRL_RECIP
        );
        assert_eq!(u32::from_le_bytes(desc[12..16].try_into().unwrap()), 3); // fs_count
        assert_eq!(u32::from_le_bytes(desc[16..20].try_into().unwrap()), 3); // hs_count
        assert_eq!(u32::from_le_bytes(desc[20..24].try_into().unwrap()), 5); // ss_count

        // Verify FS interface class/subclass/protocol (0x08 / 0x06 / 0x50) and ep sizes
        assert_eq!(&desc[24..33], &[9, 4, 0, 0, 2, 0x08, 0x06, 0x50, 1]);
        assert_eq!(u16::from_le_bytes([desc[37], desc[38]]), 64); // FS IN
        assert_eq!(u16::from_le_bytes([desc[44], desc[45]]), 64); // FS OUT
        // HS
        assert_eq!(u16::from_le_bytes([desc[60], desc[61]]), 512);
        assert_eq!(u16::from_le_bytes([desc[67], desc[68]]), 512);
        // SS + companion descriptors (bMaxBurst = 15)
        assert_eq!(u16::from_le_bytes([desc[83], desc[84]]), 1024);
        assert_eq!(&desc[86..92], &[6, 0x30, 15, 0, 0, 0]);
        assert_eq!(u16::from_le_bytes([desc[96], desc[97]]), 1024);
        assert_eq!(&desc[99..105], &[6, 0x30, 15, 0, 0, 0]);

        let strs = build_ffs_strings();
        assert_eq!(strs.len(), 39);
        assert_eq!(
            u32::from_le_bytes(strs[0..4].try_into().unwrap()),
            FUNCTIONFS_STRINGS_MAGIC
        );
        assert_eq!(u32::from_le_bytes(strs[4..8].try_into().unwrap()), 39);
        assert_eq!(u32::from_le_bytes(strs[8..12].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(strs[12..16].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes([strs[16], strs[17]]), 0x0409);
        assert_eq!(&strs[18..], b"SpectreOS Rescue UMS\0");

        let ev_raw = [0xA1, 0xFE, 0, 0, 0, 0, 1, 0, FFS_EVENT_SETUP, 0, 0, 0];
        let ev = FfsEvent::parse(&ev_raw).unwrap();
        assert_eq!(ev.event_type, FFS_EVENT_SETUP);
        assert_eq!(ev.b_request, USB_BULK_GET_MAX_LUN);
        assert_eq!(ev.w_length, 1);
    }
}
