#!/usr/bin/env python3
"""Takes the LLVM bitcode out of a DXIL container (the `DXIL` part), for `llvm-dis` and `opt`.

    python3 tools/dxil-bitcode.py shader.dxbc shader.bc
    llvm-dis shader.bc -o -            # the code as text
    opt -passes=verify -disable-output shader.bc

DXIL is LLVM 3.7 bitcode: a newer `llvm-dis` reads most of it; what it cannot read (old metadata forms)
it says, and the translator's own tests and `dxil.dll` stay the judge.
"""

import struct
import sys


def bitcode(container: bytes) -> bytes:
    if container[:4] != b"DXBC":
        sys.exit("not a DXBC container")
    count = struct.unpack_from("<I", container, 28)[0]
    for k in range(count):
        at = struct.unpack_from("<I", container, 32 + 4 * k)[0]
        fourcc, size = container[at : at + 4], struct.unpack_from("<I", container, at + 4)[0]
        if fourcc != b"DXIL":
            continue
        part = container[at + 8 : at + 8 + size]
        # Program header (version, size in dwords), then the bitcode header:
        # magic, version, the bitcode's offset from the magic, its size.
        magic, _, offset, length = struct.unpack_from("<4sIII", part, 8)
        if magic != b"DXIL":
            sys.exit("no DXIL bitcode header")
        return part[8 + offset : 8 + offset + length]
    sys.exit("no DXIL part")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    with open(sys.argv[1], "rb") as f:
        data = f.read()
    with open(sys.argv[2], "wb") as f:
        f.write(bitcode(data))


if __name__ == "__main__":
    main()
