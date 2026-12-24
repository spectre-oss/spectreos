# SPDX-License-Identifier: GPL-3.0-only
from verify_contacts import trace

fixture = ''.join(f';slider-contacts second={i} mask={i%8}\n'
                  f';slider-irq second={i} profile=1 silent={i} vibrate=1 ring=0 hall=0\n'
                  for i in range(28)) + ';slider-event profile=0\n'
samples, events = trace(fixture)
assert [s[0] for s in samples] == [i%8 for i in range(28)]
assert events == [(28, 'profile=0')]
for old,new in [('mask=1','mask=-1'), ('second=2 ','second=1 '),
                ('silent=9 ', 'silent=0 '), ('profile=1','profile=-1'),
                ('slider-irq second=27','lost'), ('slider-contacts second=0','lost')]:
    try:
        trace(fixture.replace(old,new,1))
    except ValueError:
        continue
    raise AssertionError(old)
print('PASS complete trace and six negative controls')
