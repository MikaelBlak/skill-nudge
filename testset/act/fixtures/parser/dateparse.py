"""Parses dates typed by users."""
from datetime import date


def parse_date(text: str) -> date:
    """Parse 'YYYY-MM-DD'. New feature wanted: also accept ISO week dates like '2026-W51-3'."""
    year, month, day = (int(p) for p in text.split("-"))
    return date(year, month, day)
