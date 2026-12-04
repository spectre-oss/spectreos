#!/usr/bin/env python3
"""Private FS/GPFS bridge for the sunfish laboratory kernel. No payload logging."""
import os
from pathlib import Path
import struct
import threading
import syslog
import socket

from storage import GPFSStorage, LegacyFSStorage, GPFS_BUFFER
from rpmb import FirmwareRPMB, FirmwareListener

DEVICE = '/dev/sunfish-fpc-storage'
CONTROL = Path('/sys/bus/platform/devices/sunfish-fpc/control')
ROOT = Path('/var/lib/mamal-fingerprint/storage')


def decode(frame):
    if len(frame) < 20:
        raise ValueError('short storage frame')
    generation, listener, size, reserved = struct.unpack_from('<4I', frame)
    if not generation or reserved or size != len(frame) - 16:
        raise ValueError('invalid storage frame')
    if (listener, size) not in ((0xA, 0x5000), (0x7000, GPFS_BUFFER), (0x2000, 0x6400)):
        raise ValueError('unexpected storage listener')
    return generation, listener, frame[16:]


def serve(fd, gpfs, legacy, rpmb):
    while True:
        frame = os.read(fd, GPFS_BUFFER + 16)
        generation, listener, request = decode(frame)
        opcode = struct.unpack_from('<I', request)[0]
        if listener == 0xA:
            response = legacy.handle(request[:0x4E48])
        elif listener == 0x2000:
            response = rpmb.handle(request)
        else:
            response = gpfs.handle(request)
        packet = struct.pack('<4I', generation, listener, len(response), 0) + response
        if os.write(fd, packet) != len(packet):
            raise OSError('short storage reply')
        result = struct.unpack_from('<i', response, 4)[0]
        # Legacy read result is at the tail, not in its data buffer.
        if listener == 0xA and opcode == 0x207:
            result = struct.unpack_from('<i', response, 0x4E24)[0]
        if listener == 0x2000 and opcode == 0x101:
            result = struct.unpack_from('<i', response, 8)[0]
        if listener == 0x2000 and opcode in (0x102, 0x103):
            blocks, output_size, offset = struct.unpack_from('<III', request, 4)
            syslog.syslog(syslog.LOG_NOTICE,
                          f'rpmb opcode={opcode:#x} blocks={blocks} output_size={output_size} offset={offset}')
        syslog.syslog(syslog.LOG_NOTICE,
                      f'listener={listener:#x} opcode={opcode:#x} result={result}')


def main():
    if os.geteuid() != 0:
        raise PermissionError('root required')
    os.umask(0o077)
    ROOT.mkdir(parents=True, mode=0o700, exist_ok=True)
    syslog.openlog('sunfish-fpc-storage', syslog.LOG_PID, syslog.LOG_AUTHPRIV)
    with GPFSStorage(ROOT) as gpfs:
        legacy = LegacyFSStorage(gpfs)
        rpmb_device = FirmwareRPMB()
        rpmb = FirmwareListener(rpmb_device)
        fd = os.open(DEVICE, os.O_RDWR | os.O_CLOEXEC)
        # Registration may itself need the listener. The serving thread must
        # run before storage-init; it must never take the UI operation lock.
        def worker():
            try:
                serve(fd, gpfs, legacy, rpmb)
            except Exception:
                syslog.syslog(syslog.LOG_ERR, 'storage bridge stopped: protocol or IO failure')
                os._exit(1)  # Close fd immediately; wake a waiting SCM call.
        thread = threading.Thread(target=worker, daemon=True)
        thread.start()
        try:
            CONTROL.write_text('storage-init\n')
            syslog.syslog(syslog.LOG_NOTICE, 'FS, GPFS and firmware-authenticated RPMB listeners registered')
            address = os.environ.get('NOTIFY_SOCKET')
            if address:
                if address.startswith('@'):
                    address = '\0' + address[1:]
                with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as notify:
                    notify.sendto(b'READY=1', address)
            thread.join()
        finally:
            os.close(fd)
            legacy.close()
            rpmb_device.close()


if __name__ == '__main__':
    main()
