"""Compile the CUDA source to an embedded SM 120 module, without a runtime compiler."""
import ctypes as ct
import os
from pathlib import Path
import sys

src = Path(__file__).with_name("bokeh.cu")
lib = Path(os.environ["CUDA_PATH"]) / "bin/x64"
with os.add_dll_directory(str(lib)):
    rtc = ct.WinDLL(str(lib / "nvrtc64_130_0.dll"))
    program = ct.c_void_p()
    def require(code):
        if code:
            raise RuntimeError(f"NVRTC error {code}")
    require(rtc.nvrtcCreateProgram(ct.byref(program), src.read_bytes(), b"bokeh.cu", 0, None, None))
    try:
        opts = (ct.c_char_p * 2)(b"--gpu-architecture=sm_120", b"--std=c++17")
        status = rtc.nvrtcCompileProgram(program, len(opts), opts)
        size = ct.c_size_t()
        require(rtc.nvrtcGetProgramLogSize(program, ct.byref(size)))
        log = ct.create_string_buffer(size.value)
        require(rtc.nvrtcGetProgramLog(program, log))
        if log.value:
            print(log.value.decode("utf-8", "replace"))
        require(status)
        require(rtc.nvrtcGetCUBINSize(program, ct.byref(size)))
        data = ct.create_string_buffer(size.value)
        require(rtc.nvrtcGetCUBIN(program, data))
        assert data.raw.startswith(b"\x7fELF")
        Path(sys.argv[1]).write_bytes(data.raw)
        print("Compiled", len(data.raw), "bytes")
    finally:
        require(rtc.nvrtcDestroyProgram(ct.byref(program)))
