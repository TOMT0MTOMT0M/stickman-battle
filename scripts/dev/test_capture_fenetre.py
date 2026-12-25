"""Tests of capture_fenetre.py. No window is ever opened: dry runs and a fake Godot.

Run: python scripts/dev/test_capture_fenetre.py
"""

import json
import os
import subprocess
import sys
import tempfile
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

    def test_tom_plays(self):
        (self.dir / "studio" / "TOM-JOUE").write_text("")
        self.refused(self.call(), "Tom joue")
        (self.dir / "studio" / "CAPTURES-PERMISES").write_text("")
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
            self.assertFalse(self.lock.exists())

    def test_override_removed_after_timeout(self):
        result = self.call("--duree", "1", dry=False, fake=self.fake("import time; time.sleep(30)"))
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.override.exists())
        self.assertFalse(self.lock.exists())

    def test_second_call_during_the_first(self):
        ready = self.dir / "ready"
        fake = self.fake(f"import pathlib, time\npathlib.Path({str(ready)!r}).touch()\n"
                         "time.sleep(8)\n")
        env = dict(os.environ, CAPTURE_STUDIO=str(self.dir / "studio"),
                   CAPTURE_VERROU=str(self.lock), CAPTURE_GODOT_FACTICE=fake,
                   CAPTURE_ECRANS_SIMULES=str(self.dir / "screens.json"))
        (self.dir / "screens.json").write_text(json.dumps(GOOD))
        first = subprocess.Popen([sys.executable, "-I", str(SCRIPT), "--arbre",
                                  str(self.dir / "tree"), "--", "res://main.tscn"], env=env,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(200):
            if ready.exists():
                break
            first.poll()
            import time
            time.sleep(0.05)
        second = self.call(dry=False, fake=fake)
        self.assertEqual(second.returncode, 2, second.stderr)
        self.assertIn("déjà en cours", second.stderr)
        self.assertTrue(self.override.exists(), "the refused call must not remove it")
        self.assertEqual(first.wait(timeout=30), 0)
        self.assertFalse(self.lock.exists())

    def test_lock_of_a_dead_process_is_reclaimed(self):
        self.lock.mkdir()
        (self.lock / "qui.txt").write_text("999999999 gone")
        result = self.call(dry=False, fake=self.fake("pass"))
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
