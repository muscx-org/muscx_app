"""Assert the real libmpv rejects an untrusted localhost cert before HTTP.

Called by test-desktop-audio.ps1; uses no audio media and changes no trust store.
"""
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import threading

root = Path(__file__).resolve().parents[2]
runtime, fixture = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(fixture / "cert.pem", fixture / "key.pem")
listener = socket.socket()
listener.bind(("127.0.0.1", 0))
listener.listen()
listener.settimeout(0.2)
port = listener.getsockname()[1]
stop = threading.Event()
errors, requests = [], []


def serve():
    while not stop.is_set():
        try:
            stream, _ = listener.accept()
        except socket.timeout:
            continue
        except OSError:
            break
        stream.settimeout(5)
        try:
            with context.wrap_socket(stream, server_side=True) as tls:
                requests.append(tls.recv(4096))
                tls.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        except ssl.SSLError as error:
            errors.append(error.reason)
        except OSError:
            pass
        finally:
            stream.close()


thread = threading.Thread(target=serve, daemon=True)
thread.start()
env = os.environ.copy()
env["MUSCX_TEST_LIBMPV"] = str(runtime)
env["MUSCX_TEST_INVALID_TLS_URL"] = f"https://127.0.0.1:{port}/synthetic.wav"
try:
    result = subprocess.run(
        ["cargo", "test", "--workspace", "--all-features", "--locked", "--offline",
         "libmpv_rejects_untrusted_tls", "--", "--ignored", "--test-threads=1"], cwd=root, env=env)
    assert result.returncode == 0
    assert errors, "No handshake attempted; a native error alone is insufficient"
    assert any("UNKNOWN_CA" in e or "CERTIFICATE" in e for e in errors), errors
    assert not requests, "Untrusted TLS certificate was accepted"
    print("Verified: untrusted certificate rejected before any HTTP request.")
finally:
    stop.set()
    listener.close()
    thread.join(timeout=6)
