// SPDX-License-Identifier: GPL-3.0-only
//! Linux `SYS_reboot` wrapper supporting normal restart, bootloader/fastboot, recovery, and power-off.

use std::io;
use std::thread;
use std::time::Duration;

use crate::os_ffi;

/// Target system reboot or shutdown mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebootMode {
    Normal,
    Fastboot,
    Recovery,
    PowerOff,
}

/// Returns `(cmd, optional_nul_terminated_arg)` passed to Linux `SYS_reboot`.
pub fn reboot_syscall_params(mode: RebootMode) -> (u32, Option<&'static [u8]>) {
    match mode {
        RebootMode::Normal => (os_ffi::LINUX_REBOOT_CMD_RESTART, None),
        RebootMode::Fastboot => (os_ffi::LINUX_REBOOT_CMD_RESTART2, Some(b"bootloader\0")),
        RebootMode::Recovery => (os_ffi::LINUX_REBOOT_CMD_RESTART2, Some(b"recovery\0")),
        RebootMode::PowerOff => (os_ffi::LINUX_REBOOT_CMD_POWER_OFF, None),
    }
}

/// Flushes filesystems and invokes the Linux `reboot(2)` syscall directly.
pub fn reboot(mode: RebootMode) -> io::Result<()> {
    os_ffi::linux_sync();
    thread::sleep(Duration::from_millis(150));
    let (cmd, arg) = reboot_syscall_params(mode);
    os_ffi::linux_reboot(cmd, arg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reboot_params_match_linux_abi() {
        assert_eq!(
            reboot_syscall_params(RebootMode::Normal),
            (0x0123_4567, None)
        );
        assert_eq!(
            reboot_syscall_params(RebootMode::PowerOff),
            (0x4321_fedc, None)
        );
        assert_eq!(
            reboot_syscall_params(RebootMode::Fastboot),
            (0xa1b2_c3d4, Some(b"bootloader\0".as_slice()))
        );
        assert_eq!(
            reboot_syscall_params(RebootMode::Recovery),
            (0xa1b2_c3d4, Some(b"recovery\0".as_slice()))
        );
    }
}
