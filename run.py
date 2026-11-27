"""Launcher used for development and as the PyInstaller entry point."""

from powerwatch.app import main

if __name__ == "__main__":
    raise SystemExit(main())
