// SPDX-License-Identifier: GPL-3.0-only
//! Minimal Linux C ABI and syscall wrappers using only Rust `std` (zero external crates).

use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CString};
use std::io;
use std::os::fd::RawFd;
use std::ptr;

pub const O_NONBLOCK: c_int = 0o4000;

pub const PROT_READ: c_int = 0x1;
pub const PROT_WRITE: c_int = 0x2;
pub const MAP_SHARED: c_int = 0x1;

pub const MS_RDONLY: c_ulong = 1;
pub const MS_REMOUNT: c_ulong = 32;

pub const POLLIN: i16 = 0x0001;

// Linux ioctl request constants (identical on x86_64 and aarch64).
pub const BLKFLSBUF: c_ulong = 0x1261;
pub const BLKSSZGET: c_ulong = 0x1268;
pub const BLKGETSIZE64: c_ulong = 0x8008_1272;

pub const FBIOGET_VSCREENINFO: c_ulong = 0x4600;
pub const FBIOGET_FSCREENINFO: c_ulong = 0x4602;

pub const FUNCTIONFS_FIFO_FLUSH: c_ulong = 0x6702;
pub const FUNCTIONFS_CLEAR_HALT: c_ulong = 0x6703;

pub const SYSLOG_ACTION_READ_ALL: c_int = 3;
pub const SYSLOG_ACTION_SIZE_BUFFER: c_int = 10;

pub const LINUX_REBOOT_MAGIC1: c_uint = 0xfee1_dead;
pub const LINUX_REBOOT_MAGIC2: c_uint = 672_274_793;
pub const LINUX_REBOOT_CMD_RESTART: c_uint = 0x0123_4567;
pub const LINUX_REBOOT_CMD_POWER_OFF: c_uint = 0x4321_fedc;
pub const LINUX_REBOOT_CMD_RESTART2: c_uint = 0xa1b2_c3d4;

#[cfg(target_arch = "x86_64")]
const SYS_REBOOT: c_long = 169;
#[cfg(target_arch = "aarch64")]
const SYS_REBOOT: c_long = 142;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PollFd {
    pub fd: c_int,
    pub events: i16,
    pub revents: i16,
}

extern "C" {
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn mount(
        source: *const c_char,
        target: *const c_char,
        filesystemtype: *const c_char,
        mountflags: c_ulong,
        data: *const c_void,
    ) -> c_int;
    fn umount2(target: *const c_char, flags: c_int) -> c_int;
    fn sync();
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> c_int;
    fn klogctl(type_: c_int, bufp: *mut c_char, len: c_int) -> c_int;
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn syscall(number: c_long, ...) -> c_long;
}

pub fn ioctl_arg<T>(fd: RawFd, request: c_ulong, arg: &mut T) -> io::Result<()> {
    let rc = unsafe { ioctl(fd, request, arg as *mut T) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn ioctl_val(fd: RawFd, request: c_ulong, val: c_ulong) -> io::Result<()> {
    let rc = unsafe { ioctl(fd, request, val) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn linux_mount(
    source: Option<&str>,
    target: &str,
    fstype: Option<&str>,
    flags: c_ulong,
) -> io::Result<()> {
    let src_c = source
        .map(CString::new)
        .transpose()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in source"))?;
    let tgt_c = CString::new(target)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in target"))?;
    let fs_c = fstype
        .map(CString::new)
        .transpose()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in fstype"))?;

    let rc = unsafe {
        mount(
            src_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            tgt_c.as_ptr(),
            fs_c.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            flags,
            ptr::null(),
        )
    };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn linux_umount2(target: &str, flags: c_int) -> io::Result<()> {
    let tgt_c = CString::new(target)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in target"))?;
    let rc = unsafe { umount2(tgt_c.as_ptr(), flags) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub fn linux_sync() {
    unsafe { sync() };
}

pub fn linux_mmap_rw(fd: RawFd, len: usize) -> io::Result<*mut u8> {
    let ptr = unsafe { mmap(ptr::null_mut(), len, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0) };
    if ptr == (!0usize as *mut c_void) {
        Err(io::Error::last_os_error())
    } else {
        Ok(ptr.cast::<u8>())
    }
}

pub fn linux_munmap(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            let _ = munmap(ptr.cast::<c_void>(), len);
        }
    }
}

pub fn read_klog_ring() -> io::Result<String> {
    let sz = unsafe { klogctl(SYSLOG_ACTION_SIZE_BUFFER, ptr::null_mut(), 0) };
    let cap = if sz > 0 {
        (sz as usize).clamp(4096, 4 * 1024 * 1024)
    } else {
        512 * 1024
    };
    let mut buf = vec![0u8; cap];
    let n = unsafe { klogctl(SYSLOG_ACTION_READ_ALL, buf.as_mut_ptr().cast::<c_char>(), cap as c_int) };
    if n < 0 {
        return Err(io::Error::last_os_error());
    }
    buf.truncate(n as usize);
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub fn linux_poll(fds: &mut [PollFd], timeout_ms: i32) -> io::Result<usize> {
    let rc = unsafe { poll(fds.as_mut_ptr(), fds.len() as c_ulong, timeout_ms) };
    if rc < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(rc as usize)
    }
}

pub fn raw_read(fd: RawFd, buf: &mut [u8]) -> io::Result<usize> {
    let n = unsafe { read(fd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}

pub fn raw_write(fd: RawFd, buf: &[u8]) -> io::Result<usize> {
    let n = unsafe { write(fd, buf.as_ptr().cast::<c_void>(), buf.len()) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}

pub fn linux_reboot(cmd: c_uint, arg: Option<&[u8]>) -> io::Result<()> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        let arg_ptr: *const c_char = match arg {
            Some(bytes) => {
                if !bytes.ends_with(&[0]) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "reboot arg must be NUL-terminated",
                    ));
                }
                bytes.as_ptr().cast::<c_char>()
            }
            None => ptr::null(),
        };
        let rc = unsafe {
            syscall(
                SYS_REBOOT,
                (LINUX_REBOOT_MAGIC1 as i32) as c_long,
                LINUX_REBOOT_MAGIC2 as c_long,
                cmd as c_ulong,
                arg_ptr,
            )
        };
        if rc < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        let _ = (cmd, arg);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "SYS_reboot not defined for target architecture",
        ))
    }
}
