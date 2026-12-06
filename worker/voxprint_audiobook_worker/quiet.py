"""Keep the worker quiet inside a windowed app.

The app starts the worker without a console window (Windows CREATE_NO_WINDOW). A console program the worker
or a library starts (ffmpeg, vulkaninfo, the `sox -h` probe some audio packages run at import) would then open
a console window of its own, flashing over the app. `install()` makes every child process of this worker
windowless by default and silences the harmless "SoX could not be found" warning (the app never needs SoX).
"""

from __future__ import annotations

import logging
import subprocess
import sys

_installed = False


def install() -> None:
    global _installed
    if _installed:
        return
    _installed = True
    for name in ("sox", "sox.core"):
        logging.getLogger(name).setLevel(logging.ERROR)
    if sys.platform != "win32":
        return
    flag = getattr(subprocess, "CREATE_NO_WINDOW", 0x08000000)
    original = subprocess.Popen.__init__

    def init(self, *args, **kwargs):  # type: ignore[no-untyped-def]
        if not kwargs.get("creationflags"):
            kwargs["creationflags"] = flag
        original(self, *args, **kwargs)

    subprocess.Popen.__init__ = init  # type: ignore[method-assign]
