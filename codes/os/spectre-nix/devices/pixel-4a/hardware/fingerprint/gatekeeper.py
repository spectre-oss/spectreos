#!/usr/bin/env python3
"""Bounded legacy QTI Gatekeeper codec; no PIN or token logging.

Transport is the root-only Linux keymaster binary attribute. Commands/layout
come from this device's factory Gatekeeper HAL. Callers must hold the FPC lock.
"""
from pathlib import Path
import struct
import syslog

NODE = Path('/sys/bus/platform/devices/sunfish-fpc/keymaster')


class FirmwareError(RuntimeError):
    def __init__(self, operation, status):
        self.operation = operation
        self.status = status
        super().__init__(f'{operation}: firmware status {status}')


def audit(operation, outcome, code=0):
    """Only fixed operation names and numeric codes; never credential contents."""
    if operation not in ('version', 'enroll', 'verify', 'authorize'):
        operation = 'authorize'
    if outcome not in ('ok', 'firmware', 'transport', 'protocol', 'local'):
        outcome = 'local'
    syslog.openlog('sunfish-fpc', syslog.LOG_PID, syslog.LOG_AUTHPRIV)
    syslog.syslog(syslog.LOG_NOTICE,
                  f'gatekeeper operation={operation} outcome={outcome} code={int(code)}')


def transfer(request):
    if not 4 <= len(request) <= 4096:
        raise ValueError('Gatekeeper request length')
    operation = {0x200: 'version', 0x1001: 'enroll', 0x1002: 'verify'}.get(
        struct.unpack_from('<I', request)[0], 'authorize')
    try:
        with NODE.open('wb', buffering=0) as stream:
            if stream.write(request) != len(request):
                raise OSError('Incomplete Gatekeeper request')
        reply = NODE.read_bytes()
    except OSError as error:
        audit(operation, 'transport', error.errno or 0)
        raise
    if len(reply) != 4096:
        audit(operation, 'protocol')
        raise ValueError('Incomplete Gatekeeper response')
    result = struct.unpack_from('<i', reply)[0]
    if result:
        audit(operation, 'firmware', result)
        raise FirmwareError(operation, result)
    audit(operation, 'ok')
    return reply


def version():
    reply = transfer(struct.pack('<I', 0x200))
    return struct.unpack_from('<4I', reply, 4)


def blob(reply):
    offset, size = struct.unpack_from('<II', reply, 4)
    if offset < 12 or not size or offset > len(reply) or size > len(reply) - offset:
        raise ValueError('Gatekeeper response bounds')
    return reply[offset:offset + size]


def enroll(uid, pin, old_handle=b'', old_pin=b''):
    if not 4 <= len(pin) <= 64 or len(old_handle) > 512 or len(old_pin) > 64:
        raise ValueError('Credential input length')
    request = bytearray(32)
    struct.pack_into('<II', request, 0, 0x1001, uid)
    for field, value in ((8, old_handle), (16, old_pin), (24, pin)):
        struct.pack_into('<II', request, field, len(request) if value else 0, len(value))
        request.extend(value)
    return blob(transfer(request))


def verify(uid, challenge, handle, pin):
    if not handle or len(handle) > 512 or not 4 <= len(pin) <= 64:
        raise ValueError('Credential input length')
    request = bytearray(32)
    struct.pack_into('<IIQ', request, 0, 0x1002, uid, challenge)
    for field, value in ((16, handle), (24, pin)):
        struct.pack_into('<II', request, field, len(request), len(value))
        request.extend(value)
    token = blob(transfer(request))
    if len(token) != 69:
        raise ValueError('Unexpected hardware authentication token length')
    return token


def authorize_pin(pin, challenge):
    """Create/verify a dedicated Linux credential, without storing the PIN."""
    import os
    import stat
    import tempfile
    major, minor, _, _ = version()
    if major > 4 or minor != 0:
        raise RuntimeError('Gatekeeper CBOR protocol is not implemented')
    directory = Path('/var/lib/mamal-fingerprint')
    directory.mkdir(mode=0o700, exist_ok=True)
    info = directory.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o077:
        raise RuntimeError('Unsafe credential directory permissions')
    path = directory / 'gatekeeper.handle'
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except FileNotFoundError:
        handle = enroll(10000, pin)
        fd, temporary = tempfile.mkstemp(prefix='.handle-', dir=directory)
        try:
            with os.fdopen(fd, 'wb') as stream:
                stream.write(handle)
                stream.flush()
                os.fsync(stream.fileno())
            os.replace(temporary, path)
            directory_fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(directory_fd)
            finally:
                os.close(directory_fd)
        finally:
            if os.path.exists(temporary):
                os.unlink(temporary)
    else:
        with os.fdopen(fd, 'rb') as stream:
            info = os.fstat(stream.fileno())
            if not stat.S_ISREG(info.st_mode) or info.st_uid != 0 or info.st_mode & 0o077:
                raise RuntimeError('Unsafe credential handle permissions')
            handle = stream.read(513)
        if len(handle) > 512:
            raise ValueError('Credential handle too large')
    return verify(10000, challenge, handle, pin)
