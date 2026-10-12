#!/usr/bin/env python3
"""Compile isolated ORIGINAL routines and regenerate source-derived test vectors.

Linux x86_64 only; does not build or claim to verify the stock Windows executable.
Generated build artifacts stay in target/reference; no game installation is modified.
"""
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).parent))
import basetype

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets/CnC_Generals_Zero_Hour/GeneralsMD/Code"
BUILD = ROOT / "target/reference"


def read(relative):
    return (SOURCE / relative).read_text(encoding="latin1")


def function(text, signature):
    start = text.index(signature)
    return text[start:text.index("\n}", start) + 2]


def main():
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        raise SystemExit("Reference generator requires Linux x86_64 (x87 precision oracle).")
    BUILD.mkdir(parents=True, exist_ok=True)
    random_path = "GameEngine/Source/Common/RandomValue.cpp"
    crc_path = "GameEngine/Source/Common/crc.cpp"
    xfer_path = "GameEngine/Source/Common/System/XferCRC.cpp"
    math_path = "Libraries/Source/WWVegas/WWMath/wwmath.h"
    ini_path = "GameEngine/Source/Common/INI/INI.cpp"
    random = read(random_path)
    crc = read(crc_path)
    xfer = read(xfer_path)
    math = read(math_path)
    ini = read(ini_path)
    prefix = r'''
#include <arpa/inet.h>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iostream>
#include <vector>
#include <bit>
#include <limits>
#include <iomanip>
using UnsignedInt = uint32_t;
using UnsignedByte = uint8_t;
using Int = int32_t;
using Real = float;
#define DEBUG_ASSERTCRASH(...)
#define WWINLINE inline
class CRC { uint32_t crc=0; void addCRC(UnsignedByte); public: void computeCRC(const void*,Int); UnsignedInt get(); };
class XferCRC { uint32_t m_crc=0; void addCRC(UnsignedInt); public: void xferImplementation(void*,Int); UnsignedInt getCRC(); };
class WWMath { public: static int Float_To_Int_Chop(const float&); static int Float_To_Int_Floor(const float&); };
class MemoryFile { std::string data; size_t position=0; public: MemoryFile(std::string s):data(s){} int read(char* out,int size) { auto n=std::min(size_t(size),data.size()-position); std::memcpy(out,data.data()+position,n);position+=n;return n;} };
constexpr int INI_MAX_CHARS_PER_LINE=1028,INI_READ_BUFFER=8192;
class DummyXfer { public: void xferUser(void*,int){} };
static DummyXfer* s_xfer=nullptr;
class INI { public: MemoryFile* m_file; bool m_endOfFile=false; int m_readBufferNext=0,m_readBufferUsed=0,m_lineNum=0; char m_buffer[1029],m_readBuffer[INI_READ_BUFFER]; INI(MemoryFile* f):m_file(f){} void readLine(); static Int scanInt(const char*); static UnsignedInt scanUnsignedInt(const char*); static Real scanReal(const char*); static Real scanPercentToReal(const char*); };
const int INI_INVALID_DATA=1;
'''
    snippets = [random[random.index("static const Real theMultFactor"):random.index("UnsignedInt GetGameLogicRandomSeed(")]]
    snippets += [function(random, s) for s in ("Int GetGameLogicRandomValue( int", "Real GetGameLogicRandomValueReal(")]
    snippets += [function(crc, s) for s in ("void CRC::addCRC(", "void CRC::computeCRC(", "UnsignedInt CRC::get(")]
    snippets += [function(xfer, s) for s in ("void XferCRC::addCRC(", "void XferCRC::xferImplementation(", "UnsignedInt XferCRC::getCRC(")]
    snippets += [function(math, s) for s in ("WWINLINE int WWMath::Float_To_Int_Chop(", "WWINLINE int WWMath::Float_To_Int_Floor (")]
    snippets += [function(ini, s) for s in ("Int INI::scanInt(", "UnsignedInt INI::scanUnsignedInt(", "Real INI::scanReal(", "Real INI::scanPercentToReal(")]
    snippets += [function(ini, "void INI::readLine(")]
    snippets += [basetype.code()]
    harness = (Path(__file__).parent / "harness.cpp").read_text()
    generated = BUILD / "oracle.cpp"
    generated.write_text(prefix + "\n".join(snippets) + harness)
    flags = ["-std=c++20", "-O0", "-fwrapv", "-fno-strict-aliasing", "-mfpmath=387", "-frounding-math", "-ffp-contract=off"]
    executable = BUILD / "oracle"
    subprocess.run(["c++", *flags, str(generated), "-o", str(executable)], check=True)
    vectors = json.loads(subprocess.check_output([str(executable)], text=True))
    vectors["metadata"] = {
        "evidence": "source_derived_linux_x86_64_x87_24bit_not_stock_executable",
        "compiler": subprocess.check_output(["c++", "--version"], text=True).splitlines()[0],
        "flags": flags,
        "sources": {p: hashlib.sha256((SOURCE / p).read_bytes()).hexdigest() for p in (random_path, crc_path, xfer_path, math_path, ini_path, "Libraries/Include/Lib/BaseType.h")},
    }
    output = Path(__file__).parent / "vectors.json"
    if "--check" in sys.argv:
        expected = json.loads(output.read_text())
        # Compiler identity is informative; semantics and source hashes must agree.
        expected["metadata"].pop("compiler", None)
        vectors["metadata"].pop("compiler", None)
        if expected != vectors:
            raise SystemExit("Reference vectors or source hashes changed; regenerate and review the difference.")
        print("Extracted original routines reproduce committed vectors.")
        return
    output.write_text(json.dumps(vectors, indent=2) + "\n")
    print(f"Wrote {output.relative_to(ROOT)}; original routines extracted without algorithm rewrites.")


if __name__ == "__main__":
    main()
