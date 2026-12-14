#!/usr/bin/env python3
"""Creates a virtual jog dial through /dev/uinput and replays scripted events on it.

Used by the nightly test of the connector's input hook (specs/3q0n slice 6, ADR 2sak): the
standard library only (fcntl, struct), no package, no Rust `unsafe`.

    uinput_replay.py <ready-file> <script-file>

It prints the device's /dev/input path into <ready-file> once the device exists, then plays
<script-file>, one event per line: `rel <code> <value>`, `key <code> <value>`, `abs <code> <value>`
`wait-file <path>` (waits until the file exists), `repeat-until <path> <kind> <code> <value>` (plays
that event every 50 ms until the file exists) or `end`. The device is destroyed when this
program ends, which is the unplug.
Exit 0 when played, 2 for a bad argument, 3 when /dev/uinput cannot be used.
"""
import fcntl
import os
import struct
import sys
import time

EV_SYN, EV_KEY, EV_REL, EV_ABS = 0, 1, 2, 3
REL_DIAL, BTN_SOUTH, BTN_EAST = 7, 0x130, 0x131
ABS_HAT0X, ABS_HAT0Y = 0x10, 0x11
UI_SET_EVBIT, UI_SET_KEYBIT, UI_SET_RELBIT, UI_SET_ABSBIT = 0x40045564, 0x40045565, 0x40045566, 0x40045567
UI_DEV_SETUP, UI_ABS_SETUP, UI_DEV_CREATE, UI_DEV_DESTROY = 0x405C5503, 0x401C5504, 0x5501, 0x5502
UI_GET_SYSNAME = 0x8040552C
KINDS = {"rel": EV_REL, "key": EV_KEY, "abs": EV_ABS}


def event(fd, kind, code, value):
    """One input_event record in the layout of this machine (timeval of two longs)."""
    os.write(fd, struct.pack("llHHi", 0, 0, kind, code, value))


def play(fd, kind, code, value):
    event(fd, KINDS[kind], int(code, 0), int(value))
    event(fd, EV_SYN, 0, 0)


def create(fd):
    for ev in (EV_KEY, EV_REL, EV_ABS, EV_SYN):
        fcntl.ioctl(fd, UI_SET_EVBIT, ev)
    for key in (BTN_SOUTH, BTN_EAST):
        fcntl.ioctl(fd, UI_SET_KEYBIT, key)
    fcntl.ioctl(fd, UI_SET_RELBIT, REL_DIAL)
    for axis in (ABS_HAT0X, ABS_HAT0Y):
        fcntl.ioctl(fd, UI_SET_ABSBIT, axis)
        # struct uinput_abs_setup: u16 code, then input_absinfo (value, min, max, fuzz, flat, res)
        fcntl.ioctl(fd, UI_ABS_SETUP, struct.pack("Hxxiiiiii", axis, 0, -1, 1, 0, 0, 0))
    # struct uinput_setup: input_id (bustype, vendor, product, version), name[80], ff_effects_max
    setup = struct.pack("HHHH80sI", 0x03, 0x1209, 0x0001, 1, b"curvyo-test-dial", 0)
    fcntl.ioctl(fd, UI_DEV_SETUP, setup)
    fcntl.ioctl(fd, UI_DEV_CREATE)
    sysname = fcntl.ioctl(fd, UI_GET_SYSNAME, bytes(64)).split(b"\0", 1)[0].decode()
    return sysname


def event_node(sysname):
    """The /dev/input/eventN of the virtual device, once udev or the kernel made it."""
    base = f"/sys/devices/virtual/input/{sysname}"
    for _ in range(200):
        for name in sorted(os.listdir(base)) if os.path.isdir(base) else []:
            if name.startswith("event"):
                return f"/dev/input/{name}"
        time.sleep(0.05)
    return None


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    ready, script = argv[1], argv[2]
    try:
        fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
    except OSError as error:
        print(f"uinput_replay: cannot open /dev/uinput: {error}", file=sys.stderr)
        return 3
    try:
        node = event_node(create(fd))
        if node is None:
            print("uinput_replay: the device has no event node", file=sys.stderr)
            return 3
        with open(ready + ".tmp", "w") as out:
            out.write(node + "\n")
        os.replace(ready + ".tmp", ready)
        with open(script) as lines:
            for line in lines:
                words = line.split()
                if not words:
                    continue
                if words[0] == "end":
                    break
                if words[0] == "wait-file":
                    while not os.path.exists(words[1]):
                        time.sleep(0.02)
                    continue
                if words[0] == "repeat-until":
                    while not os.path.exists(words[1]):
                        play(fd, words[2], words[3], words[4])
                        time.sleep(0.05)
                    continue
                play(fd, words[0], words[1], words[2])
                time.sleep(0.02)
        return 0
    finally:
        try:
            fcntl.ioctl(fd, UI_DEV_DESTROY)
        except OSError:
            pass
        os.close(fd)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
