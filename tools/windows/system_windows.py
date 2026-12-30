"""The windows of the system that BAE opens (Save As, Open, Import, Choose Folder …), while a plug-in that stays has a
window over BAE's and asks BAE for something all the time (Windows).

    python tools/windows/system_windows.py path/to/bae.exe out_folder project.aep --plugin path/to/stays.dll [--bare] [--only save]

Windows puts the keyboard and the mouse of BAE, of that plug-in and of the system's window into one queue: when one of
them does not look at it, nobody gets anything (#3269, #3219). The plug-in is one of BAE's own (`crates/bae-aex-runner/
examples/stays.rs`), `--bare`: without a window. Takes the keyboard: only for a computer nobody uses. Prints a RESULT
line for each window: whether it answers all the time, and is gone after Esc; ends with 1 where one does not.
"""

import argparse
import glob
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import C, Bae, Results, U, W, until  # noqa: E402
from plugin_menus import says_what_it_is  # noqa: E402
from press_keys import Desk, press  # noqa: E402

U.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.POINTER(C.c_size_t)]
SCENE = """var c = app.project.items.addComp("Windows", 320, 180, 1, 2, 25); c.layers.addSolid([1, 0, 0], "Red", 100, 80, 1); c.openInViewer(); c.name;"""


def answers(window):
    """Whether a window looks at its messages now."""
    got = C.c_size_t()
    return bool(U.SendMessageTimeoutW(window, 0, 0, 0, 2, 1000, C.byref(got)))


def stacks(out, name, pids):
    """What the threads of these processes are at, by the system's debugger."""
    for cdb in glob.glob("C:/Program Files (x86)/Windows Kits/10/Debuggers/x64/cdb.exe"):
        for pid in pids:
            with open(os.path.join(out, f"stacks-{name}-{pid}.txt"), "w") as file:
                symbols = "srv*C:\\\\symbols*https://msdl.microsoft.com/download/symbols"
                subprocess.run([cdb, "-p", str(pid), "-pv", "-y", symbols, "-c", "~*k 40; qd"], stdout=file, stderr=file)


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser()
    p.add_argument("exe")
    p.add_argument("out")
    p.add_argument("project")
    p.add_argument("--plugin", required=True)
    p.add_argument("--bare", action="store_true")
    p.add_argument("--only", default="")
    a = p.parse_args()
    out = os.path.abspath(a.out)
    plugins, log = os.path.join(out, "Plug-ins"), os.path.join(out, "plugin.txt")
    shutil.rmtree(plugins, ignore_errors=True)
    os.makedirs(plugins)
    installed = os.path.join(plugins, "stays.aex")
    shutil.copy(a.plugin, installed)
    says_what_it_is(installed)
    os.environ.update(BAE_AEX_PLUGIN_PATH=plugins, BAE_AEX_ONLY_PLUGIN_PATH="1", BAE_TEST_STAYS=log,
                      BAE_TEST_STAYS_ASKS="bare" if a.bare else "window")
    results = Results()
    bae = Bae(os.path.abspath(a.exe), out, {"previews.cache_frames_when_idle": False}, "info")
    until(bae.endpoint, 60, "endpoint")

    def asked():
        return open(log, encoding="utf-8").read().count("script 0") if os.path.exists(log) else 0

    bae.front()
    d = Desk(bae, "composition")
    print("comps:", d.open(os.path.abspath(a.project)))
    print("scene:", d.script(SCENE)[:200])
    results.add(until(lambda: asked() > 20, 90, None), f"the plug-in stays and asks: {asked()} times")
    time.sleep(3)
    for name, keys in (("save", "Ctrl+Shift+S"), ("open", "Ctrl+O"), ("import", "Ctrl+I")):
        if a.only and name not in a.only.split(","):
            continue
        bae.front()
        time.sleep(1)
        before = asked()
        press(keys)
        window = until(bae.dialog, 25, None)
        results.add(window, f"{name}: {keys} opens the system's window")
        if not window:
            bae.shot("no " + name)
            if bae.process.poll() is None and not answers(bae.window):
                stacks(out, name, [bae.process.pid])
            continue
        quick = 0
        for _ in range(12):
            began = time.time()
            quick += answers(window) and time.time() - began < 0.4
            time.sleep(0.4)
        bae.shot(name)
        results.add(quick >= 11, f"{name}: it answers: {quick} times of 12; the plug-in got {asked() - before} answers meanwhile")
        if quick < 11:
            children = subprocess.run(["powershell", "-c", "(Get-Process bae-aex-runner).Id"], capture_output=True, text=True).stdout.split()
            stacks(out, name, [bae.process.pid, *children])
        press("Esc")
        gone = until(lambda: not bae.dialog(), 8, None)
        results.add(gone, f"{name}: Esc closes it")
        if not gone:
            break
        now = asked()
        results.add(until(lambda: asked() > now + 5, 15, None), f"{name}: the plug-in gets its answers again")
        results.add(answers(bae.window), f"{name}: BAE goes on")
    results.end(bae)


if __name__ == "__main__":
    main()
