#!/usr/bin/env python3
"""End-to-end smoke: the REAL app (a test copy with its own folder and its own memory, started
by scripts/bench/smoke.sh) is sent real messages through its test link, and each reply is
checked. Only instant features (no model, no cost): the week in review, focus sessions,
routines, snooze, what it knows. It proves the path a person's message takes (window link ->
turn -> instant lane -> the memory node, in the keeper's own sub-graph -> the record), which
unit tests and the node-only proof cannot.

    python3 scripts/bench/smoke.py <test home>

Exit 1 on the first reply that is not what the feature should say.
"""
import json, re, subprocess, sys, time, urllib.parse, urllib.request
from pathlib import Path

from load import note

HOME = Path(sys.argv[1])
# What must never appear in a reply: an error shown as an answer.
BROKEN = ('memory node', "couldn't read", 'did not answer', 'something went wrong', 'not answering')

# (what is said, words the reply must hold (any of), what it proves)
STEPS = [
    ('Week in review', ('This week', 'quiet week'), 'the week is read from memory'),
    ('Focus for 25 minutes', ('Focus session started: 25 minutes',), 'a focus session starts'),
    ('Stop the focus session', ('ended early',), 'and stops, releasing reminders'),
    ('What routines do I have?', ('no routines yet', 'routine'), 'routines are read from the keeper\'s own place'),
    ('Save that as my smoke test routine', ('do this again: Stop the focus session',), 'a routine is written there, from the request just before'),
    ('What routines do I have?', ('smoke test',), 'and read back'),
    ('Forget my smoke test routine', ('forgotten the smoke test routine',), 'and erased'),
    ('What routines do I have?', ('no routines yet', 'routine'), 'the list still reads after erasing'),
    ('Tidy my memory', ('looks tidy', 'something newer has replaced'), 'memory is read and checked for replaced facts'),
    ('Snooze', ('no reminder to snooze',), 'snooze says so when nothing has gone off'),
    ('Start a focus session for 500 minutes', ('between 5 and 120',), 'an out-of-range request is said, not started'),
]


# With a model (`smoke.sh model`): memory through a real mind. Each step: what is said, words the
# reply must hold (any of), words it must NOT hold, what it proves. Run by the release gate when
# Claude Code is signed in on the build Mac (`scripts/release.sh`), and by hand after changes to
# memory, the prompt or how replies are spoken.
MODEL_STEPS = [
    ('Please remember that my sister is called Maya Comet.', ('maya', 'remember', 'got it', 'noted'), (), 'a fact is learned'),
    ('Who should I call for family news?', ('maya',), (), 'it is recalled by meaning, with no word in common'),
    ('Please remember that I live in Arima.', ('arima', 'remember', 'got it', 'noted'), (), 'a single-valued fact is learned'),
    ('I moved to Boston last week.', ('boston',), (), 'a newer fact arrives'),
    # The move itself may be mentioned ("you moved there from Arima"); living there may not.
    ('Where do I live now?', ('boston',), ('live in arima', 'lives in arima', 'still in arima'), 'the old address is no longer what it knows'),
    ('Tidy my memory', ('looks tidy',), (), 'and nothing out of date is left behind'),
]


# With a model, also what a person HEARS (`smoke.sh model`): each message is typed into the
# window (the test link's /api/window-turn), which sends it and speaks the reply exactly as for a
# person; the silenced voice writes each spoken line to spoken.jsonl. No sentence may be said
# twice in one answer, and "Switching to … mode" at most once (FIX-0065: a mode switch said its
# whole answer twice and only the founder's ears caught it).
SPEECH_STEPS = [
    # (what is typed, needs a mind, words what is heard must hold (any of; none: anything), what it proves)
    ("What's 17 times 23?", False, ('391',), 'an instant answer (a sum said in words) is said once'),
    ('Explain how a rainbow forms, in four or five sentences.', True, ('light', 'rain', 'sun'), 'a long answer is said once: early reply, then only the rest'),
    ('Teach me what a fraction is, with a short quiz.', True, ('fraction',), 'a lesson (a mode switch when the mind moves it to the Tutor) is said once'),
]


def sentences(text):
    """The sentences of what was said, compared without case or punctuation (3 words or more)."""
    out = []
    for part in re.split(r'(?<=[.!?])\s+', text):
        words = re.sub(r"[^a-z0-9' ]", ' ', part.lower()).split()
        if len(words) >= 3:
            out.append(' '.join(words))
    return out


def spoken_since(path, count):
    lines = path.read_text().splitlines() if path.exists() else []
    return [json.loads(l)['text'] for l in lines[count:]]


def hear(base, token, text, path):
    """Types `text` into the window and waits until the keeper has finished speaking (nothing new
    for SETTLE seconds after the first line, at most 150 s). Returns the lines spoken."""
    before = len(path.read_text().splitlines()) if path.exists() else 0
    req = urllib.request.Request(f'{base}/api/window-turn', data=json.dumps({'text': text}).encode(), headers={'content-type': 'application/json', 'authorization': f'Bearer {token}'})
    # The send itself is instant (the app answers 202); a slow answer means the app was busy, so
    # it gets time, and a lost send is reported as a failed step, never a traceback (FIX-0075).
    try:
        urllib.request.urlopen(req, timeout=WINDOW_SEND_SECONDS)
    except OSError as e:
        print(f'      the window did not take {text!r} in {WINDOW_SEND_SECONDS} s ({e}){note()}')
        return []
    started, last_change, seen = time.time(), time.time(), 0
    while time.time() - started < 150:
        said = spoken_since(path, before)
        if len(said) != seen:
            seen, last_change = len(said), time.time()
        if seen and time.time() - last_change > SETTLE:
            return said
        time.sleep(0.5)
    return spoken_since(path, before)


SETTLE = 8
WINDOW_SEND_SECONDS = 45


def speech(base, token, with_mind):
    path, failed = HOME / 'spoken.jsonl', 0
    steps = [(s, w, p) for s, needs, w, p in SPEECH_STEPS if with_mind or not needs]
    for said, want, proves in steps:
        lines = hear(base, token, said, path)
        all_said = ' '.join(lines)
        heard = sentences(all_said)
        twice = sorted({s for s in heard if heard.count(s) > 1})
        switching = all_said.lower().count('switching to')
        ok = bool(lines) and not twice and switching <= 1 and (not want or any(w in all_said.lower() for w in want))
        print(f"{'ok  ' if ok else 'FAIL'}  heard {len(lines)} line(s) for {said!r}: {all_said[:120]!r}  ({proves})")
        for s in twice:
            print(f'      said twice: {s!r}')
        if not lines:
            print(f'      nothing was said{note()}')
        failed += 0 if ok else 1
    return failed, len(steps)


def link_parts(url):
    """(address, token) of a test copy's link "http://…/#k=…&t=…" (the token is test-only)."""
    base, fragment = url.split('/#', 1)
    return base, urllib.parse.parse_qs(fragment)['t'][0]


def turn(base, token, text, chat):
    body = json.dumps({'text': text, 'chat': chat, 'mode': 'assistant'}).encode()
    req = urllib.request.Request(f'{base}/api/turn', data=body, headers={'content-type': 'application/json', 'authorization': f'Bearer {token}'})
    return json.load(urllib.request.urlopen(req, timeout=120))


def main():
    link = (HOME / 'test-link.txt').read_text().strip()
    base, token = link_parts(link)
    chat, failed = '', 0
    # The phone link sealed end to end, with the page's own seal (scripts/bench/sealed.mjs).
    # sealed.mjs bounds and names each of its own steps; this limit only catches a stuck node process.
    sealed = subprocess.run(['node', str(Path(__file__).with_name('sealed.mjs')), link], capture_output=True, text=True, timeout=300)
    print(sealed.stdout.rstrip() or sealed.stderr.rstrip())
    if sealed.returncode:
        print(f'      (the sealed link failed{note()})')
    failed += 1 if sealed.returncode else 0
    steps = [(s, w, (), p) for s, w, p in STEPS] if sys.argv[2:3] != ['model'] else MODEL_STEPS
    for said, want, never, proves in steps:
        started = time.time()
        try:
            r = turn(base, token, said, chat)
        except Exception as e:  # the app refused or died: that is a failure, not a skip
            print(f'FAIL  {said!r}: no reply ({e}){note()}')
            failed += 1
            break
        chat = r.get('chat') or chat
        reply = r.get('reply', '')
        ok = any(w.lower() in reply.lower() for w in want) and not any(b in reply.lower() for b in BROKEN + tuple(never))
        print(f"{'ok  ' if ok else 'FAIL'}  {round(time.time() - started, 1):>5}s  {said!r} -> {reply[:110]!r}  ({proves})")
        failed += 0 if ok else 1
        # With a model, the turn's records are written after the reply: give them a moment.
        time.sleep(3 if never or sys.argv[2:3] == ['model'] else 0.5)
    total = len(steps)
    if not failed:
        heard_failed, heard_total = speech(base, token, sys.argv[2:3] == ['model'])
        failed, total = failed + heard_failed, total + heard_total
    print(f'\nsmoke: {total - failed}/{total} steps as expected')
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main()
