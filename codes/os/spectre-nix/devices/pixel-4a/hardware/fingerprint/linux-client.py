#!/usr/bin/env python3
"""Root-only Pixel 4a FPC enrollment/matching lab client.

This is a command interface, not a PAM authentication provider. Templates are
not yet persisted; successful capture alone never means identity matched.
Authorization tokens are read as binary from stdin, never as command arguments.
"""
import argparse
import fcntl
import json
import os
from pathlib import Path
import sys
import time
import errno
import syslog
import select

CONTROL = Path('/sys/bus/platform/devices/sunfish-fpc/control')
COMMANDS = ('status', 'load', 'init', 'capture', 'challenge', 'authorize', 'auth-init',
            'fingers', 'enroll-begin', 'enroll-sample', 'enroll-end', 'match', 'unload',
            'nav-start', 'nav-poll', 'nav-stop')


def status():
    fields = dict(item.split('=', 1) for item in CONTROL.read_text().split())
    return {key: ([int(i) for i in value.split(',')] if key == 'ids' else int(value))
            for key, value in fields.items()}


def execute(command, token=None):
    if command not in COMMANDS:
        raise ValueError('Unsupported command')
    if command == 'status':
        return status()
    if command == 'authorize':
        if token is None or len(token) != 69:
            raise ValueError('Authorization requires one 69-byte hardware auth token on stdin')
        request = 'authorize ' + token.hex()
    else:
        request = command
    try:
        # A failed sysfs write must never be replayed by a buffered close/flush.
        payload = (request + '\n').encode('ascii')
        with CONTROL.open('wb', buffering=0) as stream:
            written = stream.write(payload)
            if written is None:
                raise BlockingIOError(errno.EAGAIN, 'Fingerprint IRQ not ready')
            if written != len(payload):
                raise OSError(errno.EIO, 'Incomplete fingerprint command')
    except OSError as error:
        result = status()
        result.update(ok=False, operation=command, errno=error.errno)
        if not result.get('result'):
            result['result'] = -(error.errno or errno.EIO)
        if command == 'match':
            result['matched'] = False
        if command == 'enroll-end':
            result['enrolled'] = False
            result['persisted'] = False
        return result
    result = status()
    result.update(ok=True, operation=command)
    if command == 'match':
        result['matched'] = result['sensor'] == 0 and result['finger_id'] != 0
    if command == 'enroll-end':
        result['enrolled'] = result['sensor'] == 0 and result['finger_id'] != 0
        result['persisted'] = False
    return result


UI_ACTIONS = ('refresh', 'capture', 'enroll', 'sample', 'cancel', 'match')


def audit_ui(action, result):
    """Operation outcomes only: never log input, tokens, IDs or template data."""
    if action not in UI_ACTIONS:
        return
    stage = result.get('stage', 'failed')
    if stage not in ('needs_pin', 'pin_rejected', 'authorization_unavailable',
                     'ready', 'enrolling', 'sampled', 'captured', 'enrolled_volatile',
                     'matched', 'not_matched', 'empty', 'cancelled', 'cancel_blocked',
                     'not_saved', 'full', 'unavailable', 'failed', 'retry', 'timed_out'):
        stage = 'failed'
    syslog.openlog('sunfish-fpc', syslog.LOG_PID, syslog.LOG_AUTHPRIV)
    syslog.syslog(syslog.LOG_NOTICE,
                  f'ui action={action} stage={stage} sensor={int(result.get("sensor", 0))}'
                  f' error={int(result.get("error", 0))} remaining={int(result.get("remaining", 0))}')


def ui(action, pin=b''):
    """Fixed, argument-free operations permitted by the mamal sudo rule."""
    def response(stage, current=None):
        current = status() if current is None else current
        return dict(stage=stage, remaining=current.get('remaining', 0),
                    finger_id=current.get('finger_id', 0), count=current.get('count', 0),
                    sensor=current.get('sensor', 0), error=current.get('result', 0),
                    pin_setup=not Path('/var/lib/mamal-fingerprint/gatekeeper.handle').exists(),
                    enrolling=bool(current.get('enrolling', 0)), persisted=False)

    def ensure():
        current = status()
        if current['poisoned']:
            return False
        for key, operation in (('app_id', 'load'), ('initialized', 'init')):
            if not current[key]:
                current = execute(operation)
                if not current.get('ok', False):
                    return False
        return True

    if action not in UI_ACTIONS:
        raise ValueError('Unsupported UI action')
    if action == 'refresh':
        current = status()
        if current['app_id'] and not current['poisoned']:
            current = execute('fingers')
        return response('unavailable' if current.get('poisoned') else ('enrolling' if current.get('enrolling') else 'ready'), current)
    if not ensure():
        return response('unavailable')
    if action == 'capture':
        current = execute('capture')
        return response('captured' if current.get('ok') else 'failed', current)
    if action == 'enroll':
        current = status()
        if current['enrolling']:
            return response('enrolling', current)
        current = execute('fingers')
        if not current.get('ok'):
            return response('failed', current)
        if current.get('count', 0) >= 5:
            return response('full', current)
        if not pin:
            return response('needs_pin', current)
        if not 4 <= len(pin) <= 12 or not pin.isdigit():
            return response('pin_rejected', current)
        current = execute('auth-init')
        if not current.get('ok'):
            return response('authorization_unavailable', current)
        current = execute('challenge')
        if not current.get('ok'):
            return response('authorization_unavailable', current)
        try:
            import gatekeeper
            token = gatekeeper.authorize_pin(pin, current['challenge'])
        except gatekeeper.FirmwareError as error:
            result = response('authorization_unavailable', current)
            result['error'] = error.status
            return result
        except (OSError, RuntimeError, ValueError) as error:
            gatekeeper.audit('authorize', 'local', getattr(error, 'errno', 0) or 0)
            result = response('authorization_unavailable', current)
            result['error'] = getattr(error, 'errno', 0) or -1
            return result
        current = execute('authorize', token)
        if not current.get('ok'):
            return response('authorization_unavailable', current)
        current = execute('enroll-begin')
        return response('enrolling' if current.get('ok') else 'failed', current)
    if action == 'sample':
        current = execute('enroll-sample')
        if not current.get('ok'):
            return response('failed', current)
        if current['remaining'] == 0 and current['sensor'] == 0:
            current = execute('enroll-end')
            if not current.get('enrolled', False):
                return response('not_saved', current)
            finger_id = current['finger_id']
            execute('fingers')
            current = status()
            current['finger_id'] = finger_id
            return response('enrolled_volatile', current)
        return response('sampled', current)
    if action == 'cancel':
        current = execute('fingers')
        # Resetting the TA cancels enrollment, but would lose existing volatile templates.
        if not current.get('ok') or current.get('count'):
            return response('cancel_blocked', current)
        current = execute('unload')
        return response('cancelled' if current.get('ok') else 'failed', current)
    if action == 'match':
        current = execute('fingers')
        if not current.get('ok'):
            return response('failed', current)
        if not current.get('count'):
            return response('empty', current)
        current = execute('match')
        # Stock TA 0xcec..0x12d4 maps extraction failure to -6 and cleans up
        # the algorithm. Allow exactly one intentional fresh capture for it.
        if not current.get('ok') and current.get('result') == -6 and not current.get('poisoned'):
            audit_ui('match', dict(stage='retry', error=-6))
            time.sleep(0.15)
            current = execute('match')
        if not current.get('ok') and current.get('result') == -6:
            return response('retry', current)
        if not current.get('ok') and current.get('errno') == errno.ETIMEDOUT:
            return response('timed_out', current)
        stage = ('matched' if current.get('matched', False) else 'not_matched') if current.get('ok') else 'failed'
        return response(stage, current)


def nav_watch():
    """Bounded diagnostic session. Caller holds the shared fingerprint lock."""
    before = status()
    if before.get('navigating') or before.get('enrolling'):
        return dict(ok=False, error='Fingerprint operation already active')
    result = execute('nav-start')
    cleanup = None
    try:
        if not result.get('ok'):
            return result
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            result = execute('nav-poll')
            if not result.get('ok') and result.get('errno') != errno.EAGAIN:
                break
            code = result.get('nav_code', 0) if result.get('ok') else 0
            if code:
                print(json.dumps(dict(navigation_code=code,
                                      direction={3: 'up', 4: 'down'}.get(code, 'other'))), flush=True)
            time.sleep(0.007)
    finally:
        if status().get('navigating'):
            cleanup = execute('nav-stop')
    return dict(ok=bool(cleanup and cleanup.get('ok')) and
                (result.get('ok', False) or result.get('errno') == errno.EAGAIN),
                operation='nav-watch', last=result, cleanup=cleanup)


def swipes():
    """UI stream, bounded to 60 seconds; stdin closure cancels safely."""
    before = status()
    if before.get('navigating') or before.get('enrolling'):
        return dict(ok=False, error='Fingerprint operation already active')
    for key, command in (('app_id', 'load'), ('initialized', 'init')):
        if not before.get(key):
            before = execute(command)
            if not before.get('ok'):
                return dict(ok=False, error='Sensor initialization failed')
    result = execute('nav-start')
    try:
        if not result.get('ok'):
            return dict(ok=False, error='Cannot start swipe test')
        deadline = time.monotonic() + 60
        heartbeat = 0
        while time.monotonic() < deadline:
            if select.select([sys.stdin], [], [], 0)[0]:
                break  # EOF or any byte is a cancellation request.
            result = execute('nav-poll')
            if not result.get('ok') and result.get('errno') != errno.EAGAIN:
                return dict(ok=False, error='Swipe sensor operation failed')
            code = result.get('nav_code', 0) if result.get('ok') else 0
            now = time.monotonic()
            if code or now >= heartbeat:
                print(json.dumps(dict(ok=True, active=True, code=code)), flush=True)
                heartbeat = now + .2
            time.sleep(.007)
    finally:
        if status().get('navigating'):
            cleanup = execute('nav-stop')
            if not cleanup.get('ok'):
                raise OSError(errno.EIO, 'Swipe cleanup failed')
    return dict(ok=True, active=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=COMMANDS + ('ui', 'nav-watch', 'swipes'))
    parser.add_argument('action', nargs='?', choices=UI_ACTIONS)
    args = parser.parse_args()
    if os.geteuid() != 0:
        parser.error('Run as root; biometric operations are not granted to ordinary users')
    if (args.command == 'ui') != (args.action is not None):
        parser.error('ui requires exactly one action; other commands accept none')
    token = sys.stdin.buffer.read(70) if args.command == 'authorize' else None
    pin = sys.stdin.buffer.read(16).rstrip(b'\n') if args.command == 'ui' and args.action == 'enroll' else b''
    try:
        with open('/run/lock/sunfish-fpc.lock', 'a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | (fcntl.LOCK_NB if args.command == 'swipes' else 0))
            if args.command == 'swipes':
                result = swipes()
            elif args.command == 'nav-watch':
                result = nav_watch()
            else:
                result = ui(args.action, pin) if args.command == 'ui' else execute(args.command, token)
                if args.command == 'ui':
                    audit_ui(args.action, result)
    except (OSError, ValueError) as error:
        print(json.dumps({'ok': False, 'error': str(error)}))
        return 1
    print(json.dumps(result))
    return 0 if result.get('ok', True) else 1


if __name__ == '__main__':
    sys.exit(main())
