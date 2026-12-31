#!/usr/bin/env python3
"""Motor de mentira: habla el mismo protocolo, sin modelos. Se cae una vez, a propósito."""

import json
import os
import struct
import sys
import time

CRASHED = os.environ["E2E_CRASHED"]
WORDS = "Hola, esta es una prueba real de la ventana. La segunda persona responde ahora mismo.".split()


def words(ms):
    n = max(1, min(len(WORDS), ms // 400))
    return [{"start_ms": i * ms // n, "end_ms": (i + 1) * ms // n - 20, "text": WORDS[i]} for i in range(n)]


def main():
    source, sink = sys.stdin.buffer, sys.stdout.buffer
    heard = pieces = 0
    while len(head := source.read(8)) == 8:
        json_len, audio_len = struct.unpack("<II", head)
        op = json.loads(source.read(json_len))["op"]
        ms = len(source.read(audio_len)) // 4 // 16
        answer = {"kind": "ok"}
        if op == "devices":
            gpu = {"name": "Tarjeta de prueba", "kind": "vulkan", "discrete": True, "memory_total": 8 << 30, "memory_free": 6 << 30}
            answer = {"kind": "devices", "devices": [gpu]}
        elif op == "transcribe":
            pieces += 1
            if pieces == 2 and not os.path.exists(CRASHED):
                open(CRASHED, "w").close()
                sys.exit(1)
            time.sleep(0.6)
            answer = {"kind": "words", "words": words(ms)}
        elif op == "load_speakers":
            heard = 0
        elif op == "feed_speakers":
            heard += ms
        elif op == "finish_speakers":
            half = heard // 2
            turns = [{"start_ms": 0, "end_ms": half, "speaker": 1}, {"start_ms": half, "end_ms": heard, "speaker": 2}]
            answer = {"kind": "turns", "turns": turns}
        elif op == "tag_sounds":
            answer = {"kind": "tags", "tags": [["Music", 0.9]]}
        data = json.dumps(answer).encode()
        sink.write(struct.pack("<II", len(data), 0) + data)
        sink.flush()


main()
