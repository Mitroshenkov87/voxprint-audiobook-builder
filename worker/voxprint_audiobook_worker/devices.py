"""Hardware inventory for the `devices` op and the hello line."""

from __future__ import annotations

import importlib.util
import logging
import os
import shutil
import subprocess
from pathlib import Path
from typing import Any

logger = logging.getLogger(__name__)


def collect_devices() -> list[dict[str, Any]]:
    return [_cpu(), _cuda(), _vulkan(), _nvidia_smi()]


def _cpu() -> dict[str, Any]:
    return {
        "type": "cpu",
        "name": "CPU",
        "cores": os.cpu_count() or 0,
        "ram_gb": round(_total_ram_bytes() / 2**30, 1),
    }


def _total_ram_bytes() -> int:
    try:
        for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) * 1024
    except OSError:
        pass
    try:
        return os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    except (AttributeError, OSError, ValueError):
        return 0


def _cuda() -> dict[str, Any]:
    available = False
    if importlib.util.find_spec("torch") is not None:
        try:
            import torch  # lazy: only probed when installed

            available = bool(torch.cuda.is_available())
        except Exception:
            logger.exception("torch.cuda probe failed")
    return {"type": "cuda", "name": "CUDA GPU", "available": available}


def _vulkan() -> dict[str, Any]:
    available = False
    vulkaninfo = shutil.which("vulkaninfo")
    if vulkaninfo:
        try:
            probe = subprocess.run([vulkaninfo, "--summary"], capture_output=True, timeout=15, check=False)
            available = probe.returncode == 0
        except (OSError, subprocess.TimeoutExpired):
            logger.exception("vulkaninfo probe failed")
    if not available:
        icd_dir = Path("/usr/share/vulkan/icd.d")
        available = icd_dir.is_dir() and any(icd_dir.iterdir())
    return {"type": "vulkan", "name": "Vulkan", "available": available}


def _nvidia_smi() -> dict[str, Any]:
    return {"type": "nvidia-smi", "name": "nvidia-smi", "available": shutil.which("nvidia-smi") is not None}
