"""quiet.install: SoX warnings silenced; idempotent; children windowless on Windows only."""

import logging
import subprocess
import sys

from voxprint_audiobook_worker import quiet


def test_install_silences_sox_and_is_idempotent() -> None:
    before = subprocess.Popen.__init__
    quiet.install()
    quiet.install()
    assert logging.getLogger("sox").level == logging.ERROR
    if sys.platform != "win32":
        assert subprocess.Popen.__init__ is before
