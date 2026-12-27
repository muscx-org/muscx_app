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
finished = threading.Event()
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
                data = tls.recv(4096)
                if not data:
                    errors.append("TLS peer closed before sending application data")
                    continue
                requests.append(data)
                tls.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        except ssl.SSLError as error:
            # Windows TLS backends can abort without an OpenSSL reason name.
            errors.append(str(error))
        except OSError as error:
            errors.append(str(error))
        finally:
            stream.close()
            finished.set()


thread = threading.Thread(target=serve, daemon=True)
thread.start()
env = os.environ.copy()
env["MUSCX_TEST_LIBMPV"] = str(runtime)
env["MUSCX_TEST_INVALID_TLS_URL"] = f"https://127.0.0.1:{port}/synthetic.wav"
try:
    # Prove the fixture can complete TLS and serve HTTP when its certificate is
    # explicitly trusted. A broken server must not make the rejection test pass.
    trusted = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    trusted.load_verify_locations(cafile=fixture / "cert.pem")
    with socket.create_connection(("127.0.0.1", port), timeout=5) as stream:
        with trusted.wrap_socket(stream, server_hostname="127.0.0.1") as tls:
            tls.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
            assert tls.recv(4096).startswith(b"HTTP/1.1 404"), "TLS fixture is unhealthy"
    assert finished.wait(5), "Trusted control request did not finish"
    assert len(requests) == 1 and not errors
    requests.clear()
    finished.clear()

    # Exercise the EOF behavior seen on hosted Windows: a completed TLS session
    # closed without bytes is not an HTTP request. Synchronize before resetting
    # the observations so neither control can contaminate the libmpv check.
    with socket.create_connection(("127.0.0.1", port), timeout=5) as stream:
        with trusted.wrap_socket(stream, server_hostname="127.0.0.1"):
            pass
    assert finished.wait(5), "Empty TLS control did not finish"
    assert errors and not requests, "Empty TLS close was classified as HTTP"
    errors.clear()
    finished.clear()

    result = subprocess.run(
        ["cargo", "test", "--workspace", "--all-features", "--locked", "--offline",
         "libmpv_rejects_untrusted_tls", "--", "--ignored", "--test-threads=1"], cwd=root, env=env)
    assert result.returncode == 0
    stop.set()
    listener.close()
    thread.join(timeout=6)
    assert not thread.is_alive(), "TLS fixture did not finish"
    assert errors, "No handshake attempted; a native error alone is insufficient"
    # TLS 1.3 can complete the server side before the client's certificate
    # validation alert arrives. Require the observed SSL abort before HTTP,
    # rather than a backend-specific alert name or server handshake state.
    assert not requests, f"Untrusted TLS peer sent application data: {requests!r}"
    print("Verified: untrusted certificate rejected before any HTTP request.")
finally:
    stop.set()
    listener.close()
    thread.join(timeout=6)
