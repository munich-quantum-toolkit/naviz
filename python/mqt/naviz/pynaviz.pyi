"""The MQT NAViz Python bindings."""

from typing import SupportsIndex, final

__all__ = ["Repository", "export_video"]

@final
class Repository:
    @staticmethod
    def architectures() -> Repository:
        """Get the architecture repository."""
    def get(self, /, identifier: str) -> str | None:
        """Get a config entry by ``identifier`` from this repository."""
    @staticmethod
    def styles() -> Repository:
        """Get the styles repository."""

def export_video(
    input_data: str,
    output: str,
    resolution: tuple[SupportsIndex, SupportsIndex],
    fps: SupportsIndex,
    architecture: str,
    style: str,
) -> None:
    """Export the program in ``input_data`` to ``output`` at the given resolution and frame rate.

    Pass the contents of the architecture file as ``architecture`` and the contents
    of the style file as ``style``. You can also get both from ``Repository`` by ID.
    """
