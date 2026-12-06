"""Cross-platform microphone audio capture with live RMS level telemetry."""

from __future__ import annotations

import io
import threading
import wave
from dataclasses import dataclass
from typing import Callable

import numpy as np
import sounddevice as sd


@dataclass(frozen=True)
class AudioDeviceInfo:
    index: int
    name: str
    channels: int
    default_samplerate: float


def list_input_devices() -> list[AudioDeviceInfo]:
    """Return available audio input (microphone) devices."""
    devices: list[AudioDeviceInfo] = []
    try:
        raw_devices = sd.query_devices()
    except Exception:
        return devices

    for idx, dev in enumerate(raw_devices):
        max_in = int(dev.get("max_input_channels", 0))
        if max_in > 0:
            devices.append(
                AudioDeviceInfo(
                    index=idx,
                    name=str(dev.get("name", f"Input {idx}")),
                    channels=max_in,
                    default_samplerate=float(dev.get("default_samplerate", 16000.0)),
                )
            )
    return devices


class AudioRecorder:
    """Captures 16 kHz mono 16-bit PCM WAV audio with real-time RMS level callbacks."""

    SAMPLE_RATE = 16000
    CHANNELS = 1
    BLOCK_SIZE = 1024  # ~64 ms per callback for smooth waveform animation

    def __init__(self) -> None:
        self._stream: sd.InputStream | None = None
        self._frames: list[np.ndarray] = []
        self._lock = threading.Lock()
        self._is_recording = False
        self._level_callback: Callable[[float], None] | None = None

    @property
    def is_recording(self) -> bool:
        return self._is_recording

    def start(
        self,
        device_index: int | None = None,
        on_level: Callable[[float], None] | None = None,
    ) -> None:
        """Start capturing microphone audio."""
        with self._lock:
            if self._is_recording:
                return
            self._frames = []
            self._level_callback = on_level

            def _audio_callback(
                indata: np.ndarray,
                frames: int,
                time_info: object,
                status: sd.CallbackFlags,
            ) -> None:
                # Copy chunk to buffer
                chunk = indata.copy()
                self._frames.append(chunk)

                # Compute normalized RMS amplitude (0.0 -> 1.0) for waveform UI
                if self._level_callback is not None:
                    float_samples = chunk.astype(np.float32) / 32768.0
                    rms = float(np.sqrt(np.mean(float_samples * float_samples)))
                    # Apply mild perceptual boost so normal speaking fills the waveform nicely
                    normalized = min(1.0, (rms * 7.5) ** 0.75)
                    try:
                        self._level_callback(normalized)
                    except Exception:
                        pass

            self._stream = sd.InputStream(
                samplerate=self.SAMPLE_RATE,
                channels=self.CHANNELS,
                dtype="int16",
                blocksize=self.BLOCK_SIZE,
                device=device_index,
                callback=_audio_callback,
            )
            self._stream.start()
            self._is_recording = True

    def stop(self) -> tuple[bytes, float]:
        """Stop recording and return (wav_bytes, duration_seconds)."""
        with self._lock:
            if not self._is_recording:
                return b"", 0.0

            self._is_recording = False
            stream = self._stream
            self._stream = None
            self._level_callback = None

        if stream is not None:
            try:
                stream.stop()
                stream.close()
            except Exception:
                pass

        if not self._frames:
            return b"", 0.0

        audio_data = np.concatenate(self._frames, axis=0)
        self._frames = []

        duration = len(audio_data) / float(self.SAMPLE_RATE)
        if duration < 0.15:
            return b"", duration

        buf = io.BytesIO()
        with wave.open(buf, "wb") as wf:
            wf.setnchannels(self.CHANNELS)
            wf.setsampwidth(2)  # 16-bit PCM
            wf.setframerate(self.SAMPLE_RATE)
            wf.writeframes(audio_data.tobytes())

        return buf.getvalue(), duration

    def cancel(self) -> None:
        """Abort an in-progress recording and discard audio."""
        self.stop()
