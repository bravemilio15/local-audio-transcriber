"""Un mouse virtual para Wayland, con el protocolo wlr-virtual-pointer. Sin dependencias."""

import os
import socket
import struct
import time


class Mouse:
    def __init__(self):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self._send(1, 1, struct.pack("<I", 2))  # wl_display.get_registry
        self._send(1, 0, struct.pack("<I", 3))  # wl_display.sync
        manager = None
        data = b""
        while manager is None:
            data += self.socket.recv(65536)
            while len(data) >= 8:
                target, head = struct.unpack("<II", data[:8])
                size = head >> 16
                if len(data) < size:
                    break
                body, data = data[8:size], data[size:]
                if target == 2 and head & 0xFFFF == 0:
                    name, length = struct.unpack("<II", body[:8])
                    if body[8 : 8 + length - 1] == b"zwlr_virtual_pointer_manager_v1":
                        manager = name
                elif target == 3 and manager is None:
                    raise SystemExit("el escritorio no acepta un mouse virtual")
        text = b"zwlr_virtual_pointer_manager_v1\0"
        self._send(2, 0, struct.pack("<II", manager, len(text)) + text.ljust(-(-len(text) // 4) * 4, b"\0") + struct.pack("<II", 1, 4))
        self._send(4, 0, struct.pack("<II", 0, 5))  # create_virtual_pointer
        self.at = (0, 0)

    def _send(self, target, opcode, body=b""):
        self.socket.sendall(struct.pack("<II", target, (len(body) + 8) << 16 | opcode) + body)

    @staticmethod
    def _now():
        return int(time.monotonic() * 1000) & 0xFFFFFFFF

    def move(self, x, y):
        step = [int((b - a) * 256) for a, b in zip(self.at, (round(x), round(y)))]
        self._send(5, 0, struct.pack("<Iii", self._now(), *step))
        self._send(5, 4)
        self.at = (round(x), round(y))

    def press(self, down, button=0x110):
        self._send(5, 2, struct.pack("<III", self._now(), button, int(down)))
        self._send(5, 4)
