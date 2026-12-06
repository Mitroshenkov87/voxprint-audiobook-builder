"""The Windows stdin detach: a private pipe copy for requests, NUL as the process stdin."""

import subprocess
import sys
import textwrap

import pytest

from voxprint_audiobook_worker import server


def test_detach_is_a_no_op_off_windows(monkeypatch):
    monkeypatch.setattr(server.sys, "platform", "linux")
    before = sys.stdin
    server._detach_stdin_on_windows()
    assert sys.stdin is before


@pytest.mark.skipif(sys.platform != "win32", reason="Windows-only behaviour")
def test_requests_still_arrive_after_detach_and_a_dll_import_does_not_hang():
    code = textwrap.dedent(
        """
        import sys, threading
        from voxprint_audiobook_worker import server
        server._detach_stdin_on_windows()
        done = []
        t = threading.Thread(target=lambda: (__import__("ctypes").CDLL("kernel32"), done.append(1)))
        line = sys.stdin.readline()
        t.start(); t.join(20)
        print(line.strip(), bool(done))
        """
    )
    out = subprocess.run([sys.executable, "-c", code], input="hello\n", capture_output=True, text=True, timeout=60)
    assert out.returncode == 0, out.stderr
    assert out.stdout.strip() == "hello True"
