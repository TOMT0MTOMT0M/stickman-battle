"""Opens a Godot window on the secondary (Acer) screen without ever taking focus.

Entry point: capture-fenetre.sh. Why each setting exists, with engine references: CAPTURES.md.
"""

import argparse
import ctypes
import hashlib
import json
import msvcrt
import os
import re
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

ACER_MODEL = "KG241Q"
ACER_SIZE = (1920, 1080)
# Keeps the window frame and title bar off the screen on the left (the primary one).
FRAME_LEFT, FRAME_TOP = 8, 32
MARKER = "; written by capture-fenetre, removed after each capture"
USER_DIR = "StickmanCapture"  # followed by the slot number
SLOTS = 2  # capture windows at once on the whole PC
DEFAULT_STUDIO = Path("T:/stick/.studio")

EXIT_REFUSED, EXIT_DISTURBED, EXIT_TIMEOUT = 2, 3, 4

# Godot arguments a caller may pass before "--": name -> number of values. Anything else is refused.
ALLOWED = {"--write-movie": 1, "--fixed-fps": 1, "--quit-after": 1, "--scene": 1, "--script": 1,
           "--verbose": 0, "--print-fps": 0, "--disable-vsync": 0}


class Refused(Exception):
    pass


# --- Screens -----------------------------------------------------------------------------------

def _dpi_aware():
    # Physical pixels, the unit Godot uses. -4: per monitor aware v2.
    ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))


def _monitor_names():
    """GDI device name (\\\\.\\DISPLAYn) -> monitor model, as Windows reports it."""
    user32 = ctypes.windll.user32
    paths, modes = wintypes.UINT(), wintypes.UINT()
    active = 2  # QDC_ONLY_ACTIVE_PATHS
    if user32.GetDisplayConfigBufferSizes(active, ctypes.byref(paths), ctypes.byref(modes)):
        return {}
    path_buf = ctypes.create_string_buffer(72 * paths.value)
    mode_buf = ctypes.create_string_buffer(64 * modes.value)
    if user32.QueryDisplayConfig(active, ctypes.byref(paths), path_buf, ctypes.byref(modes),
                                 mode_buf, None):
        return {}

    def ask(kind, size, adapter, ident):
        buf = ctypes.create_string_buffer(size)
        buf[0:20] = (kind.to_bytes(4, "little") + size.to_bytes(4, "little") + adapter
                     + ident.to_bytes(4, "little"))
        return None if user32.DisplayConfigGetDeviceInfo(buf) else buf.raw

    names = {}
    for i in range(paths.value):
        path = path_buf.raw[72 * i:72 * (i + 1)]
        source = ask(1, 84, path[0:8], int.from_bytes(path[8:12], "little"))
        target = ask(2, 420, path[20:28], int.from_bytes(path[28:32], "little"))
        if source and target:
            gdi = source[20:84].decode("utf-16-le").split("\0")[0]
            names[gdi] = target[36:164].decode("utf-16-le").split("\0")[0]
    return names


class MonitorInfo(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT),
                ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD),
                ("szDevice", wintypes.WCHAR * 32)]


def real_screens():
    user32 = ctypes.windll.user32
    names, screens = _monitor_names(), []
    proc_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HMONITOR, wintypes.HDC,
                                   ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)

    def visit(handle, _dc, _rect, _data):
        info = MonitorInfo(cbSize=ctypes.sizeof(MonitorInfo))
        user32.GetMonitorInfoW(wintypes.HMONITOR(handle), ctypes.byref(info))
        r = info.rcMonitor
        screens.append({"device": info.szDevice, "model": names.get(info.szDevice, ""),
                        "primary": bool(info.dwFlags & 1), "x": r.left, "y": r.top,
                        "w": r.right - r.left, "h": r.bottom - r.top})
        return True

    user32.EnumDisplayMonitors(None, None, proc_type(visit), 0)
    return screens


def find_acer(screens):
    seen = ", ".join(f"{s['device']} {s['model'] or '?'} {s['w']}x{s['h']} à {s['x']},{s['y']}"
                     f"{' (principal)' if s['primary'] else ''}" for s in screens)
    primary = [s for s in screens if s["primary"]]
    found = [s for s in screens if ACER_MODEL.lower() in s["model"].lower()]
    if len(found) != 1 or len(primary) != 1:
        raise Refused(f"écran Acer {ACER_MODEL} introuvable ou en double. Écrans vus : {seen}")
    acer, main = found[0], primary[0]
    if acer["primary"]:
        raise Refused(f"l'Acer est devenu l'écran principal. Écrans vus : {seen}")
    if (acer["x"], acer["y"]) != (main["x"] + main["w"], main["y"]) \
            or (acer["w"], acer["h"]) != ACER_SIZE:
        raise Refused("l'Acer n'est pas à la place prévue (1920x1080, à droite de l'écran "
                      f"principal, même hauteur). Écrans vus : {seen}")
    return acer


# --- Command -----------------------------------------------------------------------------------

def parse_size(text, acer):
    match = re.fullmatch(r"([1-9]\d*)x([1-9]\d*)", text)
    if not match:
        raise Refused(f"taille illisible : {text} (attendu LxH)")
    w, h = int(match[1]), int(match[2])
    if w > acer["w"] or h > acer["h"]:
        raise Refused(f"la taille {text} déborde de l'Acer ({acer['w']}x{acer['h']})")
    return w, h


def check_godot_args(args, acer):
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--":
            user = args[i + 1:]
            for j, value in enumerate(user):
                if value.startswith("--size="):
                    parse_size(value[len("--size="):], acer)
                elif value == "--size" and j + 1 < len(user):
                    parse_size(user[j + 1], acer)
            return
        if arg in ALLOWED:
            if i + ALLOWED[arg] >= len(args):
                raise Refused(f"il manque la valeur de {arg}")
            if arg in ("--scene", "--script") and not args[i + 1].startswith("res://"):
                raise Refused(f"{arg} attend un chemin res://")
            i += 1 + ALLOWED[arg]
        elif arg.startswith("res://") and arg.endswith((".tscn", ".scn")):
            i += 1
        else:
            raise Refused(f"argument de Godot interdit : {arg}. Permis : une scène res://, "
                          f"{', '.join(ALLOWED)}, puis « -- » et les arguments de l'outil")


def godot_binary():
    path = os.environ.get("GODOT4_BIN", "")
    if not path:
        raise Refused("GODOT4_BIN n'est pas défini")
    # The _console wrapper opens a console and runs the engine as a child process.
    gui = Path(re.sub(r"_console(\.exe)$", r"\1", path))
    if not gui.is_file() or gui.stem.endswith("_console"):
        raise Refused(f"exécutable de Godot sans console introuvable : {gui}")
    return str(gui)


def override_text(x, y, w, h, slot=1):
    return f"""{MARKER}
[application]
config/use_custom_user_dir=true
config/custom_user_dir_name="{USER_DIR}-{slot}"
boot_splash/show_image=false

[display]
window/size/mode=0
window/size/no_focus=true
window/size/borderless=false
window/size/always_on_top=false
window/size/transparent=false
window/size/extend_to_title=false
window/size/resizable=true
window/size/minimize_disabled=false
window/size/maximize_disabled=false
window/size/initial_position_type=0
window/size/initial_position=Vector2i({x}, {y})
window/size/window_width_override={w}
window/size/window_height_override={h}
"""


# --- Watching the real window ------------------------------------------------------------------

def _pid_of(hwnd):
    pid = wintypes.DWORD()
    ctypes.windll.user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return pid.value


def _foreground():
    user32 = ctypes.windll.user32
    user32.GetForegroundWindow.restype = wintypes.HWND
    hwnd = user32.GetForegroundWindow()
    if not hwnd:
        return (0, 0, "aucune")
    title = ctypes.create_unicode_buffer(80)
    user32.GetWindowTextW(wintypes.HWND(hwnd), title, 80)
    return (hwnd, _pid_of(wintypes.HWND(hwnd)), title.value)


def _cursor_clip():
    r = wintypes.RECT()
    ctypes.windll.user32.GetClipCursor(ctypes.byref(r))
    return (r.left, r.top, r.right, r.bottom)


def _windows_of(pid):
    """Visible windows of the process: (visible frame rect, class name, extended style)."""
    user32, found = ctypes.windll.user32, []
    proc_type = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def visit(hwnd, _data):
        handle = wintypes.HWND(hwnd)
        if _pid_of(handle) != pid or not user32.IsWindowVisible(handle) or user32.IsIconic(handle):
            return True
        r = wintypes.RECT()
        # DWMWA_EXTENDED_FRAME_BOUNDS leaves out the invisible resize borders.
        if ctypes.windll.dwmapi.DwmGetWindowAttribute(handle, 9, ctypes.byref(r),
                                                      ctypes.sizeof(r)):
            user32.GetWindowRect(handle, ctypes.byref(r))
        name = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(handle, name, 64)
        if r.right > r.left and r.bottom > r.top:
            found.append(((r.left, r.top, r.right, r.bottom), name.value,
                          user32.GetWindowLongW(handle, -20)))
        return True

    user32.EnumWindows(proc_type(visit), 0)
    return found


def _overlaps(rect, screen):
    return (rect[0] < screen["x"] + screen["w"] and rect[2] > screen["x"]
            and rect[1] < screen["y"] + screen["h"] and rect[3] > screen["y"])


class ThreadEntry(ctypes.Structure):
    _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD),
                ("th32ThreadID", wintypes.DWORD), ("th32OwnerProcessID", wintypes.DWORD),
                ("tpBasePri", wintypes.LONG), ("tpDeltaPri", wintypes.LONG),
                ("dwFlags", wintypes.DWORD)]


def _lower_priority(process):
    """Godot raises itself to ABOVE_NORMAL and a time critical main thread: undo it."""
    kernel32 = ctypes.windll.kernel32
    kernel32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel32.OpenThread.restype = wintypes.HANDLE
    kernel32.SetPriorityClass(wintypes.HANDLE(int(process._handle)), 0x4000)
    snapshot = wintypes.HANDLE(kernel32.CreateToolhelp32Snapshot(4, 0))
    entry = ThreadEntry(dwSize=ctypes.sizeof(ThreadEntry))
    more = kernel32.Thread32First(snapshot, ctypes.byref(entry))
    while more:
        if entry.th32OwnerProcessID == process.pid:
            thread = kernel32.OpenThread(0x0020, False, entry.th32ThreadID)
            if thread:
                kernel32.SetThreadPriority(wintypes.HANDLE(thread), 0)
                kernel32.CloseHandle(wintypes.HANDLE(thread))
        more = kernel32.Thread32Next(snapshot, ctypes.byref(entry))
    kernel32.CloseHandle(snapshot)


def _kill_with_us(process):
    """Job object: Godot dies even if this script is killed outright."""
    class Limits(ctypes.Structure):
        _fields_ = [("times", ctypes.c_int64 * 2), ("LimitFlags", wintypes.DWORD),
                    ("sizes", ctypes.c_size_t * 2), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("classes", wintypes.DWORD * 2),
                    ("io", ctypes.c_uint64 * 6), ("memory", ctypes.c_size_t * 4)]

    kernel32 = ctypes.windll.kernel32
    kernel32.CreateJobObjectW.restype = wintypes.HANDLE
    job = wintypes.HANDLE(kernel32.CreateJobObjectW(None, None))
    limits = Limits(LimitFlags=0x2000)  # KILL_ON_JOB_CLOSE
    kernel32.SetInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits))
    if not kernel32.AssignProcessToJobObject(job, wintypes.HANDLE(int(process._handle))):
        raise Refused("impossible de lier Godot au script (job object)")
    return job  # kept open until this script exits


def watch(process, screens, acer, duration, allowed):
    """Returns (problem or None, timed out)."""
    cores = os.cpu_count() or 4
    mask = sum(1 << i for i in range(cores - max(2, cores // 4), cores))
    ctypes.windll.kernel32.SetProcessAffinityMask(
        wintypes.HANDLE(int(process._handle)), ctypes.c_size_t(mask))
    others = [s for s in screens if s is not acer]
    before, clip = _foreground(), _cursor_clip()
    print(f"focus avant : « {before[2]} » (pid {before[1]})")
    start, next_priority, seen, during = time.monotonic(), 0.0, set(), {before[2]}
    problem, timed_out = None, False
    while process.poll() is None and not problem:
        now = time.monotonic()
        front = _foreground()
        during.add(front[2])
        if front[1] == process.pid:
            problem = "la fenêtre de Godot a pris le focus"
        for rect, name, style in _windows_of(process.pid):
            seen.add(rect)
            if any(_overlaps(rect, s) for s in others):
                problem = f"une fenêtre de Godot touche un autre écran que l'Acer : {rect}"
            elif name == "Engine" and not style & 0x08000000:
                problem = "la fenêtre de Godot n'a pas le style WS_EX_NOACTIVATE"
            elif name == "#32770":
                problem = "Godot a ouvert une boîte de dialogue"
        # If Tom switched windows himself, the clip change is his.
        if _cursor_clip() != clip and front[0] == before[0]:
            problem = f"le confinement de la souris a changé : {clip} puis {_cursor_clip()}"
        if not allowed():
            problem = "CAPTURES-PERMISES a été retiré pendant la capture"
        if now - start > duration:
            timed_out = True
            break
        if now >= next_priority:
            _lower_priority(process)
            next_priority = now + 0.25
        time.sleep(0.02)
    if process.poll() is None:
        process.kill()
    process.wait()
    after = _foreground()
    print(f"focus pendant : {' ; '.join(f'« {t} »' for t in sorted(during))}")
    print(f"focus après : « {after[2]} » (pid {after[1]})")
    print(f"fenêtre de Godot (gauche, haut, droite, bas) : {sorted(seen) or 'jamais vue'}")
    return problem, timed_out


# --- Lock and run ------------------------------------------------------------------------------

# A place is a file whose lock byte Windows releases when its holder dies, however it dies. The file
# stays on disk: removing it would let two captures hold two different files of the same name.
LOCK_BYTE = 1 << 20  # far past the owner's name, which others must still be able to read


def _try_lock(path):
    """The open, locked file, or None if another capture holds it."""
    path.parent.mkdir(parents=True, exist_ok=True)
    handle = os.fdopen(os.open(path, os.O_RDWR | os.O_CREAT), "r+b", buffering=0)
    handle.seek(LOCK_BYTE)
    try:
        msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
    except OSError:
        handle.close()
        return None
    return handle


def release(handle):
    handle.seek(LOCK_BYTE)
    msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)
    handle.close()


def lock_owner(path):
    """None if the place is free. Creates nothing, for the dry run."""
    if not path.exists():
        return None
    handle = _try_lock(path)
    if handle:
        release(handle)
        return None
    return path.read_bytes().decode("utf-8", "replace") or "propriétaire inconnu"


def take_lock(path, label):
    handle = _try_lock(path)
    if handle:
        handle.seek(0)
        handle.truncate()
        handle.write(f"pid {os.getpid()}, {label}".encode("utf-8"))
    return handle


def tree_lock(locks, root):
    key = hashlib.sha1(os.path.normcase(root).encode("utf-8")).hexdigest()[:12]
    return locks / f"arbre-{key}.verrou"


def slot_locks(locks):
    return [locks / f"place-{n}.verrou" for n in range(1, SLOTS + 1)]


def tree_busy(lock):
    return Refused(f"une capture est déjà en cours dans cet arbre ({lock_owner(lock)}) : une seule "
                   f"à la fois par arbre, override.cfg est partagé. Verrou : {lock}")


def all_slots_busy(locks):
    owners = " ; ".join(str(lock_owner(s)) for s in slot_locks(locks))
    return Refused(f"{SLOTS} captures sont déjà en cours sur ce PC ({owners}). Réessaie plus tard. "
                   f"Verrous : {locks}")


def check_free(locks, root):
    tree = tree_lock(locks, root)
    if lock_owner(tree):
        raise tree_busy(tree)
    if all(lock_owner(s) for s in slot_locks(locks)):
        raise all_slots_busy(locks)


def is_ours(override):
    """True if this script wrote it: a leftover of a killed run once the tree lock is free."""
    return override.exists() and override.read_text("utf-8", "replace").startswith(MARKER)


def take_locks(locks, root):
    """Tree first, then a window slot. Returns (held files, slot number)."""
    path = tree_lock(locks, root)
    tree = take_lock(path, str(root))
    if not tree:
        raise tree_busy(path)
    # We own the tree: a marked override.cfg is nobody's, remove it even if no slot is left.
    override = root / "godot" / "override.cfg"
    if is_ours(override):
        override.unlink()
    for number, slot in enumerate(slot_locks(locks), 1):
        held = take_lock(slot, str(root))
        if held:
            return [held, tree], number
    release(tree)
    raise all_slots_busy(locks)


def tree_root(given):
    if given:
        root = Path(given)
    else:
        git = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True,
                             text=True)
        root = Path(git.stdout.strip() or ".")
    root = root.resolve()
    if not (root / "godot" / "project.godot").is_file():
        raise Refused(f"pas de godot/project.godot dans {root}")
    return root


def run(argv):
    split = argv.index("--") if "--" in argv else len(argv)
    parser = argparse.ArgumentParser(prog="capture-fenetre.sh", allow_abbrev=False)
    parser.add_argument("--taille", default="1600x900")
    parser.add_argument("--duree", type=int, default=60)
    parser.add_argument("--ips", type=int, default=60)
    parser.add_argument("--arbre")
    parser.add_argument("--essai-a-blanc", action="store_true")
    options = parser.parse_args(argv[:split])
    godot_args = argv[split + 1:]
    dry = options.essai_a_blanc

    # Test hooks. Honoured only when no real window can be opened.
    fake = os.environ.get("CAPTURE_GODOT_FACTICE")
    simulated = os.environ.get("CAPTURE_ECRANS_SIMULES")
    test = bool(fake) or dry
    if simulated and not test:
        raise Refused("une liste d'écrans simulée ne sert qu'à l'essai à blanc et aux tests")

    def hook(name, default):
        return Path(os.environ[name]) if test and name in os.environ else default

    studio = hook("CAPTURE_STUDIO", DEFAULT_STUDIO)
    locks = hook("CAPTURE_VERROU", Path(os.environ["LOCALAPPDATA"]) / "stickman-capture")

    def allowed():
        return (studio / "CAPTURES-PERMISES").exists()

    if not 1 <= options.duree <= 600 or not 1 <= options.ips <= 60:
        raise Refused("--duree va de 1 à 600 s, --ips de 1 à 60")
    if not allowed():
        raise Refused(f"captures non permises : {studio / 'CAPTURES-PERMISES'} n'existe pas "
                      "(c'est le producteur qui le pose)")
    if not godot_args:
        raise Refused("aucun argument de Godot après « -- » (par exemple res://main.tscn)")
    _dpi_aware()
    screens = json.loads(Path(simulated).read_text("utf-8")) if simulated else real_screens()
    acer = find_acer(screens)
    w, h = parse_size(options.taille, acer)
    check_godot_args(godot_args, acer)
    root = tree_root(options.arbre)
    override = root / "godot" / "override.cfg"
    if override.exists() and not is_ours(override):
        raise Refused(f"{override} existe et ne vient pas de ce script : je n'y touche pas")

    # Godot counts positions from the top left corner of the whole desktop.
    x = acer["x"] - min(s["x"] for s in screens) + max(FRAME_LEFT, (acer["w"] - w) // 2)
    y = acer["y"] - min(s["y"] for s in screens) + max(FRAME_TOP, (acer["h"] - h) // 2)
    binary = [sys.executable, fake] if fake else [godot_binary()]
    command = binary + [
        "--path", str(root / "godot"), "--windowed", "--resolution", f"{w}x{h}",
        "--position", f"{x},{y}", "--audio-driver", "Dummy", "--max-fps", str(options.ips)]
    if "--quit-after" not in godot_args:
        # Second bound, past the watchdog, should this script be frozen.
        command += ["--quit-after", str((options.duree + 10) * options.ips)]
    command += godot_args

    if dry:
        check_free(locks, root)
        if is_ours(override):
            print(f"reste d'un lancement tué : {override} (la prochaine vraie capture le retire)")
        print(f"essai à blanc : tous les contrôles passent, rien n'est ouvert.\nécran : "
              f"{acer['device']} {acer['model']} à {acer['x']},{acer['y']}\ncommande : "
              f"{subprocess.list2cmdline(command)}\n{override} :\n{override_text(x, y, w, h)}")
        return 0

    taken, slot = take_locks(locks, root)
    try:
        if not fake:
            # No saved settings: reglages.gd then leaves the window alone.
            user_dir = Path(os.environ["APPDATA"]) / f"{USER_DIR}-{slot}"
            (user_dir / "settings.cfg").unlink(missing_ok=True)
        override.write_text(override_text(x, y, w, h, slot), encoding="utf-8")
        startup = subprocess.STARTUPINFO(dwFlags=subprocess.STARTF_USESHOWWINDOW,
                                         wShowWindow=4)  # SW_SHOWNOACTIVATE
        process = subprocess.Popen(command, startupinfo=startup, stdin=subprocess.DEVNULL,
                                   creationflags=subprocess.BELOW_NORMAL_PRIORITY_CLASS)
        try:
            if fake:
                process.wait(timeout=options.duree)
                problem, timed_out = None, False
            else:
                job = _kill_with_us(process)  # noqa: F841
                problem, timed_out = watch(process, screens, acer, options.duree, allowed)
        finally:
            if process.poll() is None:
                process.kill()
    finally:
        override.unlink(missing_ok=True)
        for handle in taken:
            release(handle)
    if problem:
        print(f"capture-fenetre: ARRÊT, {problem}", file=sys.stderr)
        return EXIT_DISTURBED
    if timed_out:
        print(f"capture-fenetre: durée maximale atteinte ({options.duree} s)", file=sys.stderr)
        return EXIT_TIMEOUT
    if process.returncode:
        print(f"capture-fenetre: Godot sort avec le code {process.returncode}", file=sys.stderr)
    return process.returncode


def main():
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    sys.stderr.reconfigure(encoding="utf-8")
    try:
        return run(sys.argv[1:])
    except Refused as why:
        print(f"capture-fenetre: refus, {why}", file=sys.stderr)
        return EXIT_REFUSED


if __name__ == "__main__":
    sys.exit(main())
