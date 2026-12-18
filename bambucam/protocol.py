"""Bambu Lab P1S/P1P/A1/A1 mini TLS (port 6000) kamera protokolu."""

from __future__ import annotations

import socket
import ssl
import struct

CAMERA_PORT = 6000
AUTH_MAGIC = 0x40
AUTH_CMD = 0x3000
JPEG_SOI = b"\xff\xd8"
MAX_FRAME_SIZE = 10_000_000


def build_auth_payload(access_code: str) -> bytes:
    """P1/P1P/A1/A1 mini 'chamber image' 80 baytlik kimlik dogrulama paketi."""
    return struct.pack(
        "<II8s32s32s",
        AUTH_MAGIC,
        AUTH_CMD,
        b"\x00" * 8,
        b"bblp".ljust(32, b"\x00"),
        access_code.encode("utf-8").ljust(32, b"\x00"),
    )


def recv_exactly(sock: socket.socket, size: int) -> bytes:
    chunks: list[bytes] = []
    remaining = size
    while remaining > 0:
        chunk = sock.recv(min(65536, remaining))
        if not chunk:
            raise ConnectionError("yazici baglantiyi kapatti")
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def open_camera_socket(ip: str, port: int, access_code: str, timeout: float = 10.0) -> socket.socket:
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    raw = socket.create_connection((ip, port), timeout=timeout)
    try:
        sock = ctx.wrap_socket(raw, server_hostname=ip)
    except Exception:
        raw.close()
        raise
    sock.settimeout(timeout)
    sock.sendall(build_auth_payload(access_code))
    return sock


def read_frame(sock: socket.socket) -> bytes:
    """Tek bir JPEG karesi okur: 16 bayt baslik + payload_size kadar JPEG."""
    header = recv_exactly(sock, 16)
    (payload_size,) = struct.unpack("<I", header[:4])
    if payload_size == 0 or payload_size > MAX_FRAME_SIZE:
        raise ValueError(f"gecersiz kare boyutu: {payload_size}")
    payload = recv_exactly(sock, payload_size)
    if not payload.startswith(JPEG_SOI):
        raise ValueError("gelen veri JPEG degil (erisim kodu yanlis olabilir)")
    return payload
