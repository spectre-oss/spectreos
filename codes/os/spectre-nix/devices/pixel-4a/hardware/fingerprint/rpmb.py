#!/usr/bin/env python3
"""Bounded sunfish UFS RPMB transport. Never programs keys or erases storage.

Wire reference: local librpmb.so (UFS CDBs at 0x7914/0x7a24) and
codes/linux/drivers/ufs/core/ufs-rpmb.c. BSG ABI: include/uapi/linux/bsg.h.
Only the unauthenticated counter query is exposed by the CLI; no frame dumps.
The listener can route existing secure-firmware authenticated data-write frames.
"""
import ctypes as C
import fcntl
import os
from pathlib import Path
import struct


class ScsiError(OSError):
    def __init__(self, request, detail):
        self.unit_attention = (detail[0] == 6 and request.device_status == 2
                               and not request.transport_status)
        super().__init__('RPMB SCSI status driver=%d transport=%d device=%d resid=%d/%d sense=%d/%d/%d' %
                         (request.driver_status, request.transport_status,
                          request.device_status, request.din_resid, request.dout_resid, *detail))


class SgIoV4(C.Structure):
    _fields_ = [
        ('guard', C.c_int32), ('protocol', C.c_uint32),
        ('subprotocol', C.c_uint32), ('request_len', C.c_uint32),
        ('request', C.c_uint64), ('request_tag', C.c_uint64),
        ('request_attr', C.c_uint32), ('request_priority', C.c_uint32),
        ('request_extra', C.c_uint32), ('max_response_len', C.c_uint32),
        ('response', C.c_uint64), ('dout_iovec_count', C.c_uint32),
        ('dout_xfer_len', C.c_uint32), ('din_iovec_count', C.c_uint32),
        ('din_xfer_len', C.c_uint32), ('dout_xferp', C.c_uint64),
        ('din_xferp', C.c_uint64), ('timeout', C.c_uint32),
        ('flags', C.c_uint32), ('usr_ptr', C.c_uint64),
        ('spare_in', C.c_uint32), ('driver_status', C.c_uint32),
        ('transport_status', C.c_uint32), ('device_status', C.c_uint32),
        ('retry_delay', C.c_uint32), ('info', C.c_uint32),
        ('duration', C.c_uint32), ('response_len', C.c_uint32),
        ('din_resid', C.c_int32), ('dout_resid', C.c_int32),
        ('generated_tag', C.c_uint64), ('spare_out', C.c_uint32),
        ('padding', C.c_uint32),
    ]


def cdb(send, size):
    if not 512 <= size <= 48 * 512 or size % 512:
        raise ValueError('RPMB transfer bounds')
    result = bytearray(12)
    result[:4] = bytes((0xB5 if send else 0xA2, 0xEC, 0, 1))
    struct.pack_into('>I', result, 6, size)
    return bytes(result)


class ReadOnlyRPMB:
    DEVICE = '/dev/bsg/0:0:0:49476'

    def __init__(self):
        # Fixed RPMB WLUN, never a user-data block device.
        target = Path('/sys/class/bsg/0:0:0:49476/device').resolve(strict=True)
        if target.name != '0:0:0:49476' or '1d84000.ufshc' not in str(target):
            raise RuntimeError('Unexpected RPMB device')
        self.fd = os.open(self.DEVICE, os.O_RDWR | os.O_CLOEXEC | os.O_NOFOLLOW)

    def close(self):
        os.close(self.fd)

    def _transfer(self, payload=None, size=512):
        command = C.create_string_buffer(cdb(payload is not None, size))
        data = C.create_string_buffer(size)
        sense = C.create_string_buffer(96)
        if payload is not None:
            if len(payload) != size:
                raise ValueError('RPMB payload length')
            C.memmove(data, payload, size)
        request = SgIoV4(guard=ord('Q'), request_len=12,
                         request=C.addressof(command), max_response_len=96,
                         response=C.addressof(sense), timeout=5000)
        if payload is None:
            request.din_xfer_len, request.din_xferp = size, C.addressof(data)
        else:
            request.dout_xfer_len, request.dout_xferp = size, C.addressof(data)
        fcntl.ioctl(self.fd, 0x2285, request)
        if (request.driver_status or request.transport_status or
                request.device_status or request.din_resid or request.dout_resid):
            raw = sense.raw[:request.response_len]
            if len(raw) >= 14 and raw[0] & 0x7f in (0x70, 0x71):
                detail = (raw[2] & 15, raw[12], raw[13])
            elif len(raw) >= 4 and raw[0] & 0x7f in (0x72, 0x73):
                detail = (raw[1] & 15, raw[2], raw[3])
            else:
                detail = (-1, -1, -1)
            raise ScsiError(request, detail)
        return data.raw

    def read(self, frame, blocks=1):
        if len(frame) != 512 or not 1 <= blocks <= 48:
            raise ValueError('RPMB frame bounds')
        kind = struct.unpack_from('>H', frame, 510)[0]
        if kind not in (2, 4) or (kind == 2 and blocks != 1):
            raise ValueError('Only counter and data reads are supported')
        try:
            self._transfer(frame)
        except ScsiError as error:
            if not error.unit_attention:
                raise
            self._transfer(frame)  # One unit-attention retry, reads only.
        return self._transfer(size=blocks * 512)

    def counter_probe(self):
        frame = bytearray(512)
        nonce = os.urandom(16)
        frame[484:500] = nonce
        struct.pack_into('>H', frame, 510, 2)
        reply = self.read(bytes(frame))
        result, kind = struct.unpack_from('>HH', reply, 508)
        if kind != 0x200:
            raise ValueError('Unexpected RPMB response type')
        if result == 0 and reply[484:500] != nonce:
            raise ValueError('RPMB nonce mismatch')
        # This establishes transport only; no MAC verification or secret key.
        return {'response_type': kind, 'result': result,
                'nonce_matches': reply[484:500] == nonce,
                'mac_verified': False}


class ReadOnlyListener:
    """Decoded listener 0x2000, deliberately rejects writes/configuration.

    This is a diagnostic stage, not a complete enrollment storage backend.
    Stock read's input length is a block count; output length is bytes.
    """
    def __init__(self, device):
        self.device = device

    def info(self):
        base = Path('/sys/bus/platform/devices/1d84000.ufshc')
        unit = Path('/sys/class/scsi_device/0:0:0:49476/device/unit_descriptor')
        blocks = int((unit / 'logical_block_count').read_text().strip(), 0)
        bits = int((unit / 'logical_block_size').read_text().strip(), 0)
        reliable = int((base / 'geometry_descriptor/rpmb_rw_size').read_text().strip(), 0)
        if bits != 8 or not 1 <= reliable <= 255 or not 2 <= blocks <= 65536:
            raise ValueError('Unsupported RPMB geometry')
        return blocks // 2, reliable, 9

    def handle(self, request):
        if len(request) != 0x6400:
            raise ValueError('RPMB listener buffer size')
        op = struct.unpack_from('<I', request)[0]
        if op == 0x101:
            version = struct.unpack_from('<I', request, 4)[0]
            if version == 0:
                return struct.pack('<IIiII', op, 1, -1, 0, 0)
            try:
                capacity, reliable, kind = self.info()
                status = 0
            except (OSError, ValueError):
                capacity = reliable = kind = 0
                status = -1
            if version == 1:
                return struct.pack('<IIiII', op, 1, status, capacity, reliable)
            return struct.pack('<IIiIII', op, 2, status, capacity, reliable, kind) + bytes(16)
        if op == 0x104:
            return struct.pack('<IiII', op, -1, 0, 16)
        if op == 0x102:
            blocks, _output_size, offset = struct.unpack_from('<III', request, 4)
            if (not 1 <= blocks <= 48 or offset < 20 or offset > len(request) - 512):
                return struct.pack('<IiIII', op, -1, 0, 20, 0)
            try:
                data = self.device.read(request[offset:offset + 512], blocks)
            except (OSError, ValueError):
                return struct.pack('<IiIII', op, -1, 0, 20, 0)
            return struct.pack('<IiIII', op, 0, len(data), 20, 0) + data
        # Includes 0x103: never forward authenticated writes or key programming.
        return struct.pack('<IiIII', op, -1, 0, 20, 0)


class FirmwareRPMB(ReadOnlyRPMB):
    """Route only authenticated data-write frames supplied by secure firmware.

    Never generates a MAC/key, provisions a key, erases, or retries a write.
    One reliable batch only; larger/split transactions remain unsupported.
    """
    def write_authenticated(self, frames, batch):
        if not 1 <= batch <= 48 or len(frames) != batch * 512:
            raise ValueError('RPMB reliable batch bounds')
        # Validate the whole transaction before any IO. Program-key (1) and
        # every other frame type are rejected, including mixed batches.
        for offset in range(0, len(frames), 512):
            if struct.unpack_from('>H', frames, offset + 510)[0] != 3:
                raise ValueError('Only firmware authenticated data writes are supported')
        self._transfer(frames, size=len(frames))
        result_request = bytes(510) + b'\x00\x05'
        self._transfer(result_request)
        reply = self._transfer(size=512)
        if struct.unpack_from('>H', reply, 510)[0] != 0x300:
            raise ValueError('Unexpected RPMB write response')
        return reply  # Firmware verifies the device result and MAC.


class FirmwareListener(ReadOnlyListener):
    def handle(self, request):
        if len(request) != 0x6400:
            raise ValueError('RPMB listener buffer size')
        op = struct.unpack_from('<I', request)[0]
        if op != 0x103:
            return super().handle(request)
        blocks, _output_size, offset = struct.unpack_from('<III', request, 4)
        batch = struct.unpack_from('<I', request, 20)[0]
        failure = struct.pack('<IiIII', op, -1, 0, 20, 0)
        if (not 1 <= blocks <= 48 or batch != blocks or offset < 24 or
                offset > len(request) - blocks * 512):
            return failure
        try:
            _, reliable, _ = self.info()
            if batch > reliable:
                return failure
            data = self.device.write_authenticated(request[offset:offset + blocks * 512], batch)
        except (OSError, ValueError):
            return failure
        return struct.pack('<IiIII', op, 0, len(data), 20, 0) + data


if __name__ == '__main__':
    import json
    # Serialize with the existing fingerprint lab helper.
    with open('/run/lock/sunfish-fpc.lock', 'a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        device = ReadOnlyRPMB()
        try:
            print(json.dumps(device.counter_probe(), sort_keys=True))
        finally:
            device.close()
