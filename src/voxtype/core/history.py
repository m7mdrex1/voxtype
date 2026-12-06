"""Local transcription & voice-edit history persistence."""

from __future__ import annotations

import json
import uuid
from dataclasses import asdict, dataclass
from datetime import datetime
from pathlib import Path
from typing import Literal

from voxtype.core.config import get_data_dir

EntryKind = Literal["dictate", "edit"]


@dataclass
class HistoryEntry:
    """A single dictation or speak-to-edit history record."""

    id: str
    timestamp: str
    kind: EntryKind
    tone: str
    text: str
    selected_source: str = ""


class HistoryStore:
    """Manages a local JSON log of recent transcriptions (kept outside the repo)."""

    MAX_ENTRIES = 500

    def __init__(self, history_path: Path | None = None) -> None:
        self.path: Path = history_path or (get_data_dir() / "history.json")
        self._entries: list[HistoryEntry] = []
        self.load()

    def load(self) -> list[HistoryEntry]:
        if not self.path.exists():
            self._entries = []
            return self._entries

        try:
            raw = json.loads(self.path.read_text(encoding="utf-8"))
            if not isinstance(raw, list):
                self._entries = []
                return self._entries
            entries: list[HistoryEntry] = []
            for item in raw:
                if isinstance(item, dict) and "text" in item:
                    entries.append(
                        HistoryEntry(
                            id=str(item.get("id", uuid.uuid4().hex)),
                            timestamp=str(item.get("timestamp", "")),
                            kind="edit" if item.get("kind") == "edit" else "dictate",
                            tone=str(item.get("tone", "natural")),
                            text=str(item.get("text", "")),
                            selected_source=str(item.get("selected_source", "")),
                        )
                    )
            self._entries = entries
        except (OSError, json.JSONDecodeError):
            self._entries = []
        return self._entries

    def _save(self) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        payload = json.dumps(
            [asdict(e) for e in self._entries], indent=2, ensure_ascii=False
        )
        self.path.write_text(payload, encoding="utf-8")

    def add(
        self,
        text: str,
        kind: EntryKind = "dictate",
        tone: str = "natural",
        selected_source: str = "",
    ) -> HistoryEntry:
        entry = HistoryEntry(
            id=uuid.uuid4().hex[:12],
            timestamp=datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
            kind=kind,
            tone=tone,
            text=text,
            selected_source=selected_source,
        )
        self._entries.insert(0, entry)
        if len(self._entries) > self.MAX_ENTRIES:
            self._entries = self._entries[: self.MAX_ENTRIES]
        self._save()
        return entry

    def list_entries(self, query: str = "") -> list[HistoryEntry]:
        q = query.strip().lower()
        if not q:
            return list(self._entries)
        return [
            e
            for e in self._entries
            if q in e.text.lower() or q in e.selected_source.lower()
        ]

    def delete(self, entry_id: str) -> bool:
        before = len(self._entries)
        self._entries = [e for e in self._entries if e.id != entry_id]
        if len(self._entries) != before:
            self._save()
            return True
        return False

    def clear(self) -> None:
        self._entries = []
        self._save()
