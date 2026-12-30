"""Prepare the layout repair without writing the live workspace."""
from pathlib import Path

from convert import convert

if __name__ == "__main__":
    convert(Path(__file__).parent, staged=True)
