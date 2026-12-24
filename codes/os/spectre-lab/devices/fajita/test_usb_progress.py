"""Replay private captures without outputting identifiers or raw logs."""
import contextlib
import io
from pathlib import Path
import statistics
import sys
import tempfile
from usb_progress import Progress
from verify_export import audit

private = Path(sys.argv[1])
trials = ('GDAGnx3W', 'VOKwRIxl', 'N57S6ORU', 'utJi0cIO', 'UEzCMbvH',
          'Vl987m2K', 'kfkQBeet', 'yN7gZuzv')
timings = []
for name in trials:
    folder = private / ('uboot.' + name)
    with contextlib.redirect_stdout(io.StringIO()):
        audit(folder, False)
    marks = {}
    progress = Progress(folder, lambda msg: marks.setdefault(msg, latest))
    latest = 0
    events = (folder / 'events').read_text().splitlines()
    for row in events:
        if row.startswith('report '):
            latest = float(row.split()[1])
        progress.event(row)
    if progress.stopped or progress.count != len(list(folder.glob('snapshot-*.kmsg'))):
        raise ValueError('incomplete replay')
    timings.append([marks['first matched USB payload and kernel log'], marks['second inventory marker'],
                    marks['32 matched transfers, recovery still pending'], float(events[-1].split()[0])])
    if 'PCM completion marker' in marks and name not in ('Vl987m2K', 'kfkQBeet'):
        raise ValueError('unexpected PCM marker')

print('Verified captures',len(timings))
print('Median associated report times and Fastboot appearance',
      [round(statistics.median(col),2) for col in zip(*timings)])

folder = private / 'uboot.GDAGnx3W'
events = [s for s in (folder/'events').read_text().splitlines() if s.startswith('snapshot ')]
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for n in ('001','002'):
        for filename in (f'manifest-{n}.txt', f'snapshot-{n}.kmsg'):
            (root/filename).write_bytes((folder/filename).read_bytes())
    for fault in ('digest','missing','reorder','coverage','partial','payload'):
        messages = []
        progress = Progress(root, messages.append)
        progress.event(events[0])
        if progress.count != 1:
            raise ValueError('initial pair')
        path = root/'manifest-002.txt'
        if fault == 'digest':
            path.write_bytes(path.read_bytes().replace(b'log=',b'log=0'))
        elif fault == 'missing':
            path.unlink()
        elif fault == 'partial':
            (root/'snapshot-002.kmsg').write_bytes(b'KMSG_BEGIN\n')
        elif fault == 'payload':
            path.write_bytes(path.read_bytes().replace(b'payload=',b'payload=0'))
        row = events[1]
        if fault == 'reorder':
            row = events[0]
        if fault == 'coverage':
            row = row[:-1] + '1'
        progress.event(row)
        if not progress.stopped or progress.count != 1:
            raise ValueError(fault)
        for file in ('manifest-002.txt','snapshot-002.kmsg'):
            (root/file).write_bytes((folder/file).read_bytes())
print('PASS replay and six corrupt transfer cases')

# Exercise the real polling loop with a live writer and split event line.
import subprocess
import select
import time
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for file in ('manifest-001.txt','snapshot-001.kmsg'):
        (root/file).write_bytes((folder/file).read_bytes())
    with subprocess.Popen([sys.executable,'-c','import sys; sys.stdin.read()'],
                          stdin=subprocess.PIPE) as writer:
        with subprocess.Popen([sys.executable,'-B',Path(__file__).with_name('usb_progress.py'),
                               root,str(writer.pid)], stdout=subprocess.PIPE) as observer:
            try:
                with (root/'events').open('wb',buffering=0) as stream:
                    stream.write(b'ACM open\n')
                    if not select.select([observer.stdout],[],[],2)[0] or b'ACM open' not in observer.stdout.readline():
                        raise ValueError('monitor startup')
                    stream.write(events[0].encode())
                    if select.select([observer.stdout],[],[],.32)[0]:
                        raise ValueError('consumed incomplete event')
                    start=time.monotonic()
                    stream.write(b'\n')
                    if not select.select([observer.stdout],[],[],2)[0]:
                        raise ValueError('no live feedback')
                    if b'first matched USB payload' not in observer.stdout.readline():
                        raise ValueError('wrong milestone')
                    delay=time.monotonic()-start
                    writer.stdin.close()
                    writer.wait(timeout=2)
                    if observer.wait(timeout=2):
                        raise ValueError('monitor exit')
            finally:
                if writer.poll() is None:
                    writer.terminate()
                if observer.poll() is None:
                    observer.terminate()
print(f'PASS split line, live notification in {delay:.3f}s and automatic observer exit')
