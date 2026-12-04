"""FS/GPFS listener backend for the experimental Linux SCM storage bridge.

Wire layout: matching sunfish libdrmfs.so dispatch at 0x5b80, helper at 0x7094.
This module handles opaque firmware files, never PINs or biometric interpretation.
Callers must serialize requests. No Android path is accessed on the host.
"""
import errno
import os
import stat
import struct
from contextlib import contextmanager

GPFS_LISTENER = 0x7000
GPFS_BUFFER = 0x7E000
MAX_DATA = 0x7D000
MAX_FILE = 16 * 1024 * 1024  # Explicit lab limit, not a discovered firmware limit.
FS_LISTENER = 0xA
FS_DATA = 20000


def invalid(code=errno.EINVAL):
    return OSError(code, "firmware storage request rejected")


def word(data, offset):
    if offset + 4 > len(data):
        raise invalid()
    return struct.unpack_from("<I", data, offset)[0]


def pathname(data, offset):
    field = bytes(data[offset:offset + 256])
    if len(field) != 256 or b"\0" not in field:
        raise invalid()
    name = field.split(b"\0", 1)[0]
    # Fixed stock roots from libdrmfs strings/configuration, relocated beneath
    # the private Linux store. Never access these Android host paths directly.
    roots = ((b'/mnt/vendor/persist/data/', b'persist/'),
             (b'/persist/data/', b'persist/'),
             (b'/data/vendor/tzstorage/', b'tzstorage/'),
             (b'/data/misc/qsee/', b'qsee/'))
    for prefix, local in roots:
        if name.startswith(prefix):
            name = local + name[len(prefix):]
            break
    parts = name.split(b"/")
    if not name or any(p in (b"", b".", b"..") for p in parts):
        raise invalid(errno.EACCES)
    return parts


class GPFSStorage:
    """Private root with three separate protocol namespaces (opcodes 0..11).

    Directory traversal uses openat + O_NOFOLLOW for every component. Firmware
    cannot choose host descriptors, reach other paths, or open special files.
    Unsupported backup writes return ENOTSUP before opening or modifying a file.
    """

    def __init__(self, root):
        self.root = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        info = os.fstat(self.root)
        if info.st_uid != os.geteuid() or stat.S_IMODE(info.st_mode) != 0o700:
            os.close(self.root)
            self.root = -1
            raise invalid(errno.EACCES)

    def close(self):
        if self.root >= 0:
            os.close(self.root)
            self.root = -1

    def __enter__(self):
        return self

    def __exit__(self, *unused):
        self.close()

    @contextmanager
    def parent(self, namespace, parts, create=False):
        if self.root < 0:
            raise invalid(errno.EBADF)
        current = os.dup(self.root)
        try:
            for part in [str(namespace).encode(), *parts[:-1]]:
                if create:
                    try:
                        os.mkdir(part, 0o700, dir_fd=current)
                        os.fsync(current)
                    except FileExistsError:
                        pass
                next_fd = os.open(part, os.O_RDONLY | os.O_DIRECTORY |
                                  os.O_NOFOLLOW, dir_fd=current)
                os.close(current)
                current = next_fd
            yield current, parts[-1]
        finally:
            os.close(current)

    @contextmanager
    def file(self, namespace, parts, write=False):
        with self.parent(namespace, parts, create=write) as (directory, name):
            flags = os.O_RDWR | os.O_CREAT if write else os.O_RDONLY
            fd = os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK,
                         0o600, dir_fd=directory)
            try:
                info = os.fstat(fd)
                if (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or
                        info.st_uid != os.geteuid() or
                        stat.S_IMODE(info.st_mode) != 0o600):
                    raise invalid(errno.EACCES)
                yield fd
                if write:
                    os.fsync(fd)
                    os.fsync(directory)
            finally:
                os.close(fd)

    def handle(self, request):
        """Return a zero-filled stock-shaped response; never log payloads."""
        opcode = word(request, 0)  # No response can be framed without an opcode.
        operation = opcode % 4
        size = MAX_DATA + 12 if operation == 0 else 12 if operation == 1 else 8
        response = bytearray(size)
        struct.pack_into("<I", response, 0, opcode)
        try:
            if len(request) > GPFS_BUFFER:
                raise invalid()
            if opcode > 11:
                raise invalid(errno.ENOSYS)
            namespace = opcode // 4
            parts = pathname(request, 4)
            if operation in (0, 1):
                offset = word(request, 0x104)
                count = min(word(request, 0x108), MAX_DATA)
                if offset > MAX_FILE or count > MAX_FILE - offset:
                    raise invalid(errno.EFBIG)
                if operation == 1:
                    if word(request, 0x10C):
                        raise invalid(errno.ENOTSUP)
                    if len(request) < 0x110 + count:
                        raise invalid()
                    with self.file(namespace, parts, write=True) as fd:
                        completed = 0
                        while completed < count:
                            n = os.pwrite(fd, request[0x110 + completed:0x110 + count],
                                          offset + completed)
                            if n <= 0:
                                raise invalid(errno.EIO)
                            completed += n
                else:
                    with self.file(namespace, parts) as fd:
                        data = os.pread(fd, count, offset)
                    completed = len(data)
                    response[12:12 + completed] = data
                struct.pack_into("<I", response, 8, completed)
            elif operation == 2:
                with self.parent(namespace, parts) as (directory, name):
                    os.unlink(name, dir_fd=directory)
                    os.fsync(directory)
            else:
                target = pathname(request, 0x104)
                with self.parent(namespace, parts) as (source_dir, source):
                    with self.parent(namespace, target) as (target_dir, dest):
                        os.rename(source, dest, src_dir_fd=source_dir,
                                  dst_dir_fd=target_dir)
                        os.fsync(source_dir)
                        os.fsync(target_dir)
        except OSError as error:
            # GPFS uses positive errno at +4, unlike legacy FS's -1 result.
            response[4:] = bytes(size - 4)
            struct.pack_into("<I", response, 4, error.errno or errno.EIO)
        return bytes(response)


class LegacyFSStorage:
    """Read-only legacy FS operations observed around GPFS database IO.

    Handles are virtual IDs, never arbitrary host descriptors. Writes and other
    unimplemented operations fail with ENOSYS. The stock dispatcher retains its
    response opcode across ordinary read/seek/close operations; open and errno
    explicitly update it. Keep this object for the full listener session.
    """

    def __init__(self, storage):
        self.storage = storage
        self.handles = {}
        self.next_handle = 1
        self.last_error = 0
        self.response_opcode = 0

    def close(self):
        for fd in self.handles.values():
            os.close(fd)
        self.handles.clear()

    def handle(self, request):
        opcode = word(request, 0)
        result = -1
        data = b""
        try:
            if len(request) > 0x4E48:
                raise invalid()
            if opcode == 0x202:
                self.response_opcode = opcode
                parts = pathname(request, 4)
                if word(request, 0x104) != os.O_RDONLY:
                    raise invalid(errno.ENOTSUP)
                if len(self.handles) >= 64 or self.next_handle > 0x7FFFFFFF:
                    raise invalid(errno.EMFILE)
                with self.storage.file(0, parts) as fd:
                    duplicate = os.dup(fd)
                result = self.next_handle
                self.next_handle += 1
                self.handles[result] = duplicate
            elif opcode == 0x21C:
                self.response_opcode = opcode
                result = self.last_error
            elif opcode in (0x207, 0x209, 0x20A):
                handle = word(request, 4)
                if handle not in self.handles:
                    raise invalid(errno.EBADF)
                fd = self.handles[handle]
                if opcode == 0x209:
                    os.close(fd)
                    del self.handles[handle]
                    result = 0
                elif opcode == 0x207:
                    data = os.read(fd, min(word(request, 8), FS_DATA))
                    result = len(data)
                else:
                    raw_offset = word(request, 8)
                    offset = raw_offset if raw_offset < 0x80000000 else raw_offset - 0x100000000
                    whence = word(request, 12)
                    if whence not in (os.SEEK_SET, os.SEEK_CUR, os.SEEK_END):
                        raise invalid()
                    result = os.lseek(fd, offset, whence)
                    if result > 0x7FFFFFFF:
                        raise invalid(errno.EOVERFLOW)
            else:
                raise invalid(errno.ENOSYS)
        except OSError as error:
            self.last_error = error.errno or errno.EIO
            result = -1
        if opcode == 0x207:
            return (struct.pack("<I", self.response_opcode) + data +
                    bytes(FS_DATA - len(data)) + struct.pack("<i", result))
        return struct.pack("<Ii", self.response_opcode, result)
