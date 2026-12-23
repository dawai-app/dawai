#!/usr/bin/env python3
"""Makes the files beside this one that need an encoder: python3 make.py <ffmpeg>

They hold a sound worked out from its place alone, so nobody owns a recording here. `level` in ../reading.rs is the same.
Made with ffmpeg 9.0.2.
"""
import struct, subprocess, sys
from pathlib import Path

here, ffmpeg = Path(__file__).parent, sys.argv[1]
FRAMES = 5_000


def level(i, channel):
    """A rising tone at 44,100, in 16 bits. Each channel rises differently."""
    turn = ((300 + 200 * channel) * i + i * i // (4 << channel)) % 65_536
    return min(turn, 65_536 - turn) - 16_384


def make(name, channels, bits, *options):
    raw = bytearray()
    for i in range(FRAMES):
        for channel in range(channels):
            if bits == 16:
                raw += struct.pack("<h", level(i, channel))
            else:
                raw += struct.pack("<i", (level(i, channel) * 256 + i % 251) << 8)
    source = ["-f", "s16le" if bits == 16 else "s32le", "-ar", "44100", "-ac", str(channels), "-i", "-"]
    command = [ffmpeg, "-y", "-loglevel", "error", *source, "-map_metadata", "-1", *options, str(here / name)]
    subprocess.run(command, input=bytes(raw), check=True)


make("stereo-16.flac", 2, 16, "-c:a", "flac")
make("mono-24.flac", 1, 24, "-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24")
make("six-16.flac", 6, 16, "-c:a", "flac")
make("stereo.mp3", 2, 16, "-c:a", "libmp3lame", "-b:a", "128k")
make("mono.mp3", 1, 16, "-c:a", "libmp3lame", "-b:a", "64k")
make("no-length.mp3", 2, 16, "-c:a", "libmp3lame", "-q:a", "4", "-write_xing", "0", "-id3v2_version", "0")
make("aac.m4a", 2, 16, "-c:a", "aac", "-b:a", "128k")
make("lossless.m4a", 2, 16, "-c:a", "alac")
