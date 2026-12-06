"""`python -m voxprint_audiobook_worker` entry point."""

from .quiet import install

install()  # before anything imports an audio library

from .server import main  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(main())
