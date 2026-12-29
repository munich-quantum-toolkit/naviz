"""The MQT NAViz Python bindings."""

from typing import SupportsIndex, final

__all__ = ["Repository", "export_video"]

@final
class Repository:
    """Provides access to architecture or style files by identifier."""
    @staticmethod
    def architectures() -> Repository:
        """Returns the repository of bundled and user-defined architectures."""
    def get(self, /, identifier: str) -> str | None:
        """Returns the configuration file contents as a string, or ``None`` if ``identifier`` is unknown."""
    @staticmethod
    def styles() -> Repository:
        """Returns the repository of bundled and user-defined styles."""

def export_video(
    input_data: str,
    output: str,
    resolution: tuple[SupportsIndex, SupportsIndex],
    fps: SupportsIndex,
    architecture: str,
    style: str,
) -> None:
    """Exports the program in ``input_data`` to ``output`` at the given resolution and frame rate.

    ``architecture`` is a JSON string and ``style`` is the text of a style file. You can retrieve both from ``Repository`` by identifier.
    """
