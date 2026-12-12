"""The MQT NAViz Python bindings."""

from typing import SupportsIndex, final

__all__ = ["Repository", "export_video"]

@final
class Repository:
    def get(self, /, identifier: str) -> str | None:
        """Get a config entry by ``identifier`` from this repository."""
    @staticmethod
    def machines() -> Repository:
        """Get the machines repository."""
    @staticmethod
    def styles() -> Repository:
        """Get the styles repository."""

def export_video(
    input_data: str,
    output: str,
    resolution: tuple[SupportsIndex, SupportsIndex],
    fps: SupportsIndex,
    machine: str,
    style: str,
) -> None:
    """Export a video from the ``input_data`` to the ``output`` location.

    The video is exported at the specified ``resolution`` with the specified framerate (``fps``).
    It uses the ``machine`` and ``style`` configs (use the ``Repository`` to get configs by identifier).
    """
