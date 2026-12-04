// SPDX-License-Identifier: GPL-3.0-only
//! CLI entrypoint for `spectre-boot-rescue` (`watchdog`, `rescue`, `selftest`).

#[cfg(feature = "debug-hooks")]
mod cli {
    use std::collections::VecDeque;
    use std::io;
    use std::path::PathBuf;
    use std::process;

    use spectre_boot_rescue::fat32_rescue::{Fat32RescueDisk, RescueAction, RescueFiles};
    use spectre_boot_rescue::gadget::{
        build_ffs_descriptors_v2, build_ffs_strings, FUNCTIONFS_DESCRIPTORS_MAGIC_V2,
        FUNCTIONFS_STRINGS_MAGIC,
    };
    use spectre_boot_rescue::logs::RescueContext;
    use spectre_boot_rescue::ums_protocol::{
        scsi_op, BotEngine, CommandBlockWrapper, CommandStatusWrapper, CswStatus, UmsTransport,
        CBW_FLAG_DATA_IN, CSW_LEN,
    };
    use spectre_boot_rescue::watchdog::{run_logstream, run_rescue, run_watchdog, WatchdogConfig};

    pub fn run() -> i32 {
        let mut args: Vec<String> = std::env::args().skip(1).collect();
        if args.is_empty() {
            print_usage();
            return 2;
        }
        let sub = args.remove(0);
        match sub.as_str() {
            "watchdog" => cmd_watchdog(&args),
            "rescue" => cmd_rescue(&args),
            "logstream" => cmd_logstream(&args),
            "selftest" => cmd_selftest(),
            "-h" | "--help" | "help" => {
                print_usage();
                0
            }
            other => {
                eprintln!("spectre-boot-rescue: unknown subcommand `{}`", other);
                print_usage();
                2
            }
        }
    }

    fn cmd_watchdog(args: &[String]) -> i32 {
        let mut stage = None;
        let mut timeout = None;
        let mut sentinel = None;
        let mut log_file = None;

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--stage" => {
                    i += 1;
                    stage = args.get(i).cloned();
                }
                "--timeout" => {
                    i += 1;
                    timeout = args.get(i).and_then(|v| v.parse::<u64>().ok());
                }
                "--sentinel" => {
                    i += 1;
                    sentinel = args.get(i).map(PathBuf::from);
                }
                "--log-file" => {
                    i += 1;
                    log_file = args.get(i).map(PathBuf::from);
                }
                other => {
                    eprintln!("spectre-boot-rescue watchdog: unexpected arg `{}`", other);
                    return 2;
                }
            }
            i += 1;
        }

        let (Some(stage), Some(timeout_secs), Some(sentinel)) = (stage, timeout, sentinel) else {
            eprintln!(
                "Usage: spectre-boot-rescue watchdog --stage <stage1|stage2> --timeout <secs> --sentinel <path> [--log-file <path>]"
            );
            return 2;
        };

        run_watchdog(WatchdogConfig {
            stage,
            timeout_secs,
            sentinel,
            log_file,
        })
    }

    fn cmd_rescue(args: &[String]) -> i32 {
        let mut stage = None;
        let mut code = String::from("BOOT_FAILED");
        let mut title = String::from("SpectreOS Boot Failure");
        let mut reason = String::from("Boot failure triggered rescue mode");
        let mut whole_disk = false;

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--stage" => {
                    i += 1;
                    stage = args.get(i).cloned();
                }
                "--code" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        code = v.clone();
                    }
                }
                "--title" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        title = v.clone();
                    }
                }
                "--reason" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        reason = v.clone();
                    }
                }
                "--whole-disk" => {
                    whole_disk = true;
                }
                other => {
                    eprintln!("spectre-boot-rescue rescue: unexpected arg `{}`", other);
                    return 2;
                }
            }
            i += 1;
        }

        let Some(stage) = stage else {
            eprintln!(
                "Usage: spectre-boot-rescue rescue --stage <stage1|stage2> [--code <CODE>] [--title <TITLE>] [--reason <REASON>] [--whole-disk]"
            );
            return 2;
        };

        run_rescue(RescueContext {
            stage,
            code,
            title,
            reason,
            whole_disk,
        })
    }

    fn cmd_logstream(args: &[String]) -> i32 {
        let mut bind_addr = String::from("0.0.0.0:5555");
        let mut udp_targets: Vec<String> = Vec::new();
        let mut stop_paths: Vec<PathBuf> = Vec::new();

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--bind" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        bind_addr = v.clone();
                    }
                }
                "--udp" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        udp_targets.push(v.clone());
                    }
                }
                "--stop-file" => {
                    i += 1;
                    if let Some(v) = args.get(i) {
                        stop_paths.push(PathBuf::from(v));
                    }
                }
                other => {
                    eprintln!("spectre-boot-rescue logstream: unexpected arg `{}`", other);
                    return 2;
                }
            }
            i += 1;
        }

        if udp_targets.is_empty() {
            udp_targets.push("172.16.42.2:5555".to_string());
            udp_targets.push("172.16.42.255:5555".to_string());
        }
        run_logstream(&bind_addr, &udp_targets, &stop_paths)
    }

    fn cmd_selftest() -> i32 {
        #[derive(Default)]
        struct MemBus {
            out: VecDeque<u8>,
            in_buf: Vec<u8>,
        }
        impl UmsTransport for MemBus {
            fn read_out(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(self.out.len());
                for b in buf.iter_mut().take(n) {
                    *b = self.out.pop_front().unwrap();
                }
                Ok(n)
            }
            fn write_in(&mut self, data: &[u8]) -> io::Result<()> {
                self.in_buf.extend_from_slice(data);
                Ok(())
            }
            fn stall_in(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn stall_out(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let mut disk = Fat32RescueDisk::new(&RescueFiles {
            bootrpt: "selftest ok\n".to_string(),
            ..RescueFiles::default()
        });
        if disk.write_or_replace_file(&["CMD.TXT"], b"reboot-fastboot\n").is_err() {
            eprintln!("selftest FAIL: write CMD.TXT");
            return 1;
        }
        if disk.scan_pending_command() != Some(RescueAction::RebootFastboot) {
            eprintln!("selftest FAIL: scan_pending_command mismatch");
            return 1;
        }

        let mut bus = MemBus::default();
        let mut cdb = [0u8; 16];
        cdb[0] = scsi_op::INQUIRY;
        cdb[4] = 36;
        let cbw = CommandBlockWrapper {
            tag: 42,
            data_transfer_len: 36,
            flags: CBW_FLAG_DATA_IN,
            lun: 0,
            cb_len: 6,
            cdb,
        };
        bus.out.extend(cbw.encode());
        let mut engine = BotEngine::new(vec![Box::new(disk)]);
        if engine.run_until_eof(&mut bus).unwrap_or(0) != 1 {
            eprintln!("selftest FAIL: BOT engine execution");
            return 1;
        }
        let csw = CommandStatusWrapper::parse(&bus.in_buf[bus.in_buf.len() - CSW_LEN..]);
        if !matches!(csw, Ok(CommandStatusWrapper { status: CswStatus::Pass, tag: 42, .. })) {
            eprintln!("selftest FAIL: bad CSW {:?}", csw);
            return 1;
        }

        let desc = build_ffs_descriptors_v2();
        let strs = build_ffs_strings();
        if u32::from_le_bytes(desc[0..4].try_into().unwrap()) != FUNCTIONFS_DESCRIPTORS_MAGIC_V2
            || u32::from_le_bytes(strs[0..4].try_into().unwrap()) != FUNCTIONFS_STRINGS_MAGIC
        {
            eprintln!("selftest FAIL: FunctionFS magic mismatch");
            return 1;
        }

        println!("spectre-boot-rescue selftest: PASS (pid={})", process::id());
        0
    }

    fn print_usage() {
        eprintln!(
            "spectre-boot-rescue commands:\n\
             \x20 watchdog  --stage <stage1|stage2> --timeout <secs> --sentinel <path> [--log-file <path>]\n\
             \x20 rescue    --stage <stage1|stage2> [--code <CODE>] [--title <TITLE>] [--reason <REASON>] [--whole-disk]\n\
             \x20 logstream [--bind <ip:port>] [--udp <ip:port>] [--stop-file <path>]\n\
             \x20 selftest"
        );
    }
}

#[cfg(feature = "debug-hooks")]
fn main() {
    std::process::exit(cli::run());
}

#[cfg(not(feature = "debug-hooks"))]
fn main() {
    eprintln!("spectre-boot-rescue: debug-hooks feature disabled; rescue mode disabled.");
}
