"""Tests of capture_fenetre.py. No window is ever opened: dry runs and a fake Godot.

Run: python scripts/dev/test_capture_fenetre.py
"""

import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("capture_fenetre.py")


def screen(model, x, primary, y=0, w=1920, h=1080):
    return {"device": f"D{x}", "model": model, "primary": primary, "x": x, "y": y, "w": w, "h": h}


GOOD = [screen("ZOWIE", 0, True), screen("KG241Q", 1920, False)]


class CaptureTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dir = Path(temp.name)
        (self.dir / "tree" / "godot").mkdir(parents=True)
        (self.dir / "tree" / "godot" / "project.godot").write_text("")
        (self.dir / "studio").mkdir()
        (self.dir / "studio" / "CAPTURES-PERMISES").write_text("")
        self.override = self.dir / "tree" / "godot" / "override.cfg"
        self.lock = self.dir / "lock"
        self.engine = self.dir / "Godot_test.exe"
        self.engine.write_text("")

    def fake(self, code):
        path = self.dir / "fake.py"
        path.write_text(code)
        return str(path)

    def call(self, *args, screens=GOOD, fake=None, dry=True, godot=("res://main.tscn",)):
        env = {k: v for k, v in os.environ.items() if not k.startswith("CAPTURE_")}
        env |= {"CAPTURE_STUDIO": str(self.dir / "studio"), "CAPTURE_VERROU": str(self.lock),
                "GODOT4_BIN": str(self.engine)}
        if screens is not None:
            (self.dir / "screens.json").write_text(json.dumps(screens))
            env["CAPTURE_ECRANS_SIMULES"] = str(self.dir / "screens.json")
        if fake:
            env["CAPTURE_GODOT_FACTICE"] = fake
        command = [sys.executable, "-I", str(SCRIPT), "--arbre", str(self.dir / "tree")]
        command += ["--essai-a-blanc"] if dry else []
        command += [*args, "--", *godot]
        return subprocess.run(command, env=env, capture_output=True, encoding="utf-8", timeout=60)

    def refused(self, result, text):
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn(text, result.stderr)
        self.assertFalse(self.override.exists())

    def test_dry_run_shows_command_and_opens_nothing(self):
        result = self.call()
        self.assertEqual(result.returncode, 0, result.stderr)
        for part in ("--position 2080,90", "--resolution 1600x900", "--audio-driver Dummy",
                     "no_focus=true", "window/size/mode=0"):
            self.assertIn(part, result.stdout)
        self.assertFalse(self.override.exists())
        self.assertFalse(self.lock.exists())

    def test_full_size_keeps_frame_off_primary(self):
        self.assertIn("--position 1928,32", self.call("--taille", "1920x1080").stdout)

    def test_position_counts_from_desktop_origin(self):
        screens = [screen("ZOWIE", -1920, True), screen("KG241Q", 0, False)]
        self.assertIn("--position 2080,90", self.call(screens=screens).stdout)

    def test_screen_refusals(self):
        self.refused(self.call(screens=GOOD[:1]), "introuvable")
        self.refused(self.call(screens=[screen("ZOWIE", -1920, False),
                                        screen("KG241Q", 0, True)]), "principal")
        self.refused(self.call(screens=[GOOD[0], screen("KG241Q", -1920, False)]), "place")
        self.refused(self.call(screens=[GOOD[0], screen("KG241Q", 1920, False, y=200)]), "place")

    def test_size_refusals(self):
        self.refused(self.call("--taille", "2560x1080"), "déborde")
        self.refused(self.call("--taille", "1920x1200"), "déborde")
        self.refused(self.call(godot=("res://t.tscn", "--", "--size=2560x1440")), "déborde")
        for size in ("1920x822", "1728x1080"):  # 21:9 and 16:10
            self.assertEqual(self.call("--taille", size).returncode, 0)

    def test_forbidden_arguments(self):
        for args in (["--position", "0,0"], ["--screen", "0"], ["--fullscreen"], ["-f"],
                     ["--maximized"], ["--resolution", "800x600"], ["--audio-driver", "WASAPI"],
                     ["--always-on-top"], ["--path", "x"], ["--position=0,0"], ["--headless"],
                     ["--editor"], ["--max-fps", "240"], ["++"]):
            with self.subTest(args=args):
                self.refused(self.call(godot=("res://main.tscn", *args)), "interdit")

    def test_only_the_permission_file_opens_captures(self):
        permit = self.dir / "studio" / "CAPTURES-PERMISES"
        permit.unlink()
        self.refused(self.call(), "non permises")
        (self.dir / "studio" / "TOM-JOUE").write_text("")
        self.refused(self.call(), "non permises")
        permit.write_text("")
        self.assertEqual(self.call().returncode, 0)

    def test_simulated_screens_cannot_open_a_real_window(self):
        self.refused(self.call(dry=False), "simulée")

    def test_foreign_override_is_left_alone(self):
        self.override.write_text("[application]\n")
        self.assertEqual(self.call().returncode, 2)
        self.assertEqual(self.override.read_text(), "[application]\n")

    def test_override_removed_after_success_and_failure(self):
        seen = self.dir / "seen.txt"
        code = ("import sys, pathlib\n"
                "p = pathlib.Path(sys.argv[sys.argv.index('--path') + 1]) / 'override.cfg'\n"
                f"pathlib.Path({str(seen)!r}).write_text(p.read_text())\n")
        for exit_code in (0, 7):
            result = self.call(dry=False, fake=self.fake(code + f"sys.exit({exit_code})\n"))
            self.assertEqual(result.returncode, exit_code, result.stderr)
            self.assertIn("no_focus=true", seen.read_text())
            self.assertFalse(self.override.exists())
            self.assertEqual(self.held(), [])

    def test_override_removed_after_timeout(self):
        result = self.call("--duree", "1", dry=False, fake=self.fake("import time; time.sleep(30)"))
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.override.exists())
        self.assertEqual(self.held(), [])

    def tree(self, name):
        (self.dir / name / "godot").mkdir(parents=True, exist_ok=True)
        (self.dir / name / "godot" / "project.godot").write_text("")
        return str(self.dir / name)

    def start(self, tree, name):
        """A capture that holds its place until the file `stop` appears."""
        ready, stop = self.dir / f"ready-{name}", self.dir / "stop"
        fake = self.dir / f"fake-{name}.py"
        fake.write_text("import pathlib, time\n"
                        f"pathlib.Path({str(ready)!r}).touch()\n"
                        f"while not pathlib.Path({str(stop)!r}).exists(): time.sleep(0.05)\n")
        (self.dir / "screens.json").write_text(json.dumps(GOOD))
        env = dict(os.environ, CAPTURE_STUDIO=str(self.dir / "studio"),
                   CAPTURE_VERROU=str(self.lock), CAPTURE_GODOT_FACTICE=str(fake),
                   CAPTURE_ECRANS_SIMULES=str(self.dir / "screens.json"))
        process = subprocess.Popen([sys.executable, "-I", str(SCRIPT), "--arbre", tree, "--",
                                    "res://main.tscn"], env=env, stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL)
        self.addCleanup(process.wait, 30)
        self.addCleanup(stop.touch)
        for _ in range(600):
            if ready.exists():
                return process
            time.sleep(0.05)
        self.fail("the capture never started")

    def held(self):
        """Names of the places some process holds right now."""
        sys.path.insert(0, str(SCRIPT.parent))
        import capture_fenetre
        return sorted(p.name for p in self.lock.glob("*.verrou") if capture_fenetre.lock_owner(p))

    def test_same_tree_is_refused(self):
        first = self.start(self.tree("tree"), "a")
        second = self.call(dry=False, fake=self.fake("pass"))
        self.assertEqual(second.returncode, 2, second.stderr)
        self.assertIn("dans cet arbre", second.stderr)
        self.assertIn("dans cet arbre", self.call().stderr)  # dry run too
        self.assertTrue(self.override.exists(), "the refused call must not remove it")
        (self.dir / "stop").touch()
        self.assertEqual(first.wait(timeout=30), 0)
        self.assertEqual(self.held(), [])

    def test_two_at_once_and_the_third_is_refused(self):
        running = [self.start(self.tree("one"), "a"), self.start(self.tree("two"), "b")]
        third = self.call(dry=False, fake=self.fake("pass"))
        self.assertEqual(third.returncode, 2, third.stderr)
        self.assertIn("2 captures", third.stderr)
        self.assertIn("2 captures", self.call().stderr)
        self.assertEqual(len(self.held()), 4, "the refused call keeps nothing")
        names = {(self.dir / t / "godot" / "override.cfg").read_text().count(f"StickmanCapture-{n}")
                 for t, n in (("one", 1), ("two", 2))}
        self.assertEqual(names, {1}, "each window has its own user folder")
        (self.dir / "stop").touch()
        for process in running:
            self.assertEqual(process.wait(timeout=30), 0)
        self.assertEqual(self.held(), [])

    def test_place_is_given_back_after_a_failure(self):
        for _ in range(3):
            result = self.call(dry=False, fake=self.fake("raise SystemExit(9)"))
            self.assertEqual(result.returncode, 9, result.stderr)
        self.assertEqual(self.held(), [])

    def leftover(self):
        self.override.write_text("; written by capture-fenetre, removed after each capture\n",
                                 encoding="utf-8")

    def test_killed_outright_then_run_again(self):
        first = self.start(self.tree("tree"), "a")
        self.assertEqual(len(self.held()), 2)
        refused = self.call(dry=False, fake=self.fake("pass"))
        self.assertIn(f"pid {first.pid}", refused.stderr)
        first.kill()  # TerminateProcess: no cleanup code runs
        first.wait(timeout=30)
        self.assertEqual(self.held(), [])
        self.assertTrue(self.override.exists(), "left behind, as CAPTURES.md says")
        result = self.call(dry=False, fake=self.fake("pass"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.override.exists(), "the leftover is gone")

    def test_leftover_removed_even_when_no_slot_is_left(self):
        running = [self.start(self.tree("one"), "a"), self.start(self.tree("two"), "b")]
        self.leftover()
        third = self.call(dry=False, fake=self.fake("pass"))
        self.assertIn("2 captures", third.stderr)
        self.assertFalse(self.override.exists())
        (self.dir / "stop").touch()
        for process in running:
            self.assertEqual(process.wait(timeout=30), 0)

    def test_dry_run_only_reports_a_leftover(self):
        self.leftover()
        result = self.call()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("reste d'un lancement", result.stdout)
        self.assertTrue(self.override.exists())

    def test_override_is_ignored_by_git(self):
        result = subprocess.run(["git", "check-ignore", "-q", "godot/override.cfg"],
                                cwd=SCRIPT.parents[2])
        self.assertEqual(result.returncode, 0)

    def test_two_simultaneous_starts_only_one_passes(self):
        tree, stop = self.tree("tree"), self.dir / "stop"
        (self.dir / "screens.json").write_text(json.dumps(GOOD))
        fake = self.fake("import pathlib, time\n"
                         f"while not pathlib.Path({str(stop)!r}).exists(): time.sleep(0.05)\n")
        env = dict(os.environ, CAPTURE_STUDIO=str(self.dir / "studio"),
                   CAPTURE_VERROU=str(self.lock), CAPTURE_GODOT_FACTICE=fake,
                   CAPTURE_ECRANS_SIMULES=str(self.dir / "screens.json"))
        command = [sys.executable, "-I", str(SCRIPT), "--arbre", tree, "--", "res://main.tscn"]
        for attempt in range(5):
            with self.subTest(attempt=attempt):
                stop.unlink(missing_ok=True)
                both = [subprocess.Popen(command, env=env, stdout=subprocess.DEVNULL,
                                         stderr=subprocess.DEVNULL) for _ in range(2)]
                try:
                    for _ in range(600):
                        if any(p.poll() is not None for p in both):
                            break
                        time.sleep(0.05)
                    time.sleep(0.5)
                    self.assertEqual(sorted((p.poll() for p in both), key=str), [2, None])
                finally:
                    stop.touch()
                    codes = sorted(p.wait(timeout=30) for p in both)
                self.assertEqual(codes, [0, 2])

if __name__ == "__main__":
    unittest.main()
