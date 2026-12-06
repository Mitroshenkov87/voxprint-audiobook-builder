"""link_blob: symlink first, then hard link, then copy (Windows without Developer Mode has no symlinks)."""

from pathlib import Path

import pytest

from voxprint_audiobook_worker import mdl_bridge


@pytest.fixture
def blob(tmp_path: Path) -> Path:
    path = tmp_path / "blob"
    path.write_bytes(b"model bytes")
    return path


def test_link_blob_prefers_a_symlink(tmp_path: Path, blob: Path) -> None:
    target = tmp_path / "tree-a"
    mdl_bridge.link_blob(target, blob)
    assert target.read_bytes() == b"model bytes"
    assert target.is_symlink()


def test_link_blob_falls_back_to_a_hard_link(tmp_path: Path, blob: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    def no_symlink(self: Path, *_args: object, **_kwargs: object) -> None:
        raise OSError("a required privilege is not held by the client")

    monkeypatch.setattr(Path, "symlink_to", no_symlink)
    target = tmp_path / "tree-b"
    mdl_bridge.link_blob(target, blob)
    assert target.read_bytes() == b"model bytes"
    assert not target.is_symlink()
    assert target.stat().st_ino == blob.stat().st_ino


def test_link_blob_copies_when_nothing_else_works(tmp_path: Path, blob: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    def no_symlink(self: Path, *_args: object, **_kwargs: object) -> None:
        raise OSError("no symlinks")

    def no_link(*_args: object, **_kwargs: object) -> None:
        raise OSError("different volume")

    monkeypatch.setattr(Path, "symlink_to", no_symlink)
    monkeypatch.setattr(mdl_bridge.os, "link", no_link)
    target = tmp_path / "tree-c"
    mdl_bridge.link_blob(target, blob)
    assert target.read_bytes() == b"model bytes"
    assert target.stat().st_ino != blob.stat().st_ino
