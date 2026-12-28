"""The MQT NAViz Python bindings."""

from typing import SupportsIndex, final

__all__ = ["Repository", "export_video"]

@final
class Repository:
    @staticmethod
    def architectures() -> Repository:
        """Get the architecture repository."""
    def get(self, /, identifier: str) -> str | None:
        """Return the contents of the configuration file as a string.

        Return ``None`` if the repository has no entry for ``identifier``.
        """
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

    Pass the architecture as a JSON string and the style as a string.
    You can also retrieve both from ``Repository`` by ID.
    """
