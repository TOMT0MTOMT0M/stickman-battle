"""Contrôle des fichiers de godot/sons/ (spec 012, critères 2 à 4) : python -m unittest test_sons"""

import json
import unittest
from pathlib import Path

from scipy.io import wavfile

import audio
import generate

CFG = json.loads(generate.PROMPTS.read_text(encoding="utf-8"))


def files():
    for s in CFG["sounds"]:
        for k in range(1, s["variants"] + 1):
            p = generate.target(s, k)
            if p.exists():
                yield s, p


class GameSounds(unittest.TestCase):
    def test_every_sound_of_the_catalogue_is_in_the_game(self):
        missing = [generate.target(s, k).name for s in CFG["sounds"]
                   for k in range(1, s["variants"] + 1) if not generate.target(s, k).exists()]
        self.assertEqual(missing, [])

    def test_format(self):
        for s, p in files():
            with self.subTest(p.name):
                if s["kind"] == "music":
                    self.assertEqual(audio.decode(p, 2).shape[1], 2)
                else:
                    rate, data = wavfile.read(p)
                    self.assertEqual((rate, str(data.dtype), data.ndim), (44100, "int16", 1))

    def test_nothing_saturates_and_levels_follow_the_family(self):
        for s, p in files():
            with self.subTest(p.name):
                fam = CFG["families"][s["family"]]
                x = audio.decode(p, 2 if s["kind"] == "music" else 1)
                m = audio.measure(x, loop=bool(s.get("loop")))
                self.assertLessEqual(m["true_peak"], fam["ceiling"] + 0.3)
                loud = m["lufs_i"] if s["kind"] == "music" else m["lufs_100ms"]
                self.assertLessEqual(loud, fam["lufs"] + 0.7)
                self.assertGreaterEqual(loud, fam["lufs"] - 6)
                self.assertGreaterEqual(m["crest"], CFG["min_crest"][s["kind"]] - 0.5)

    def test_combat_stays_above_the_match_and_the_announcer_and_music_below_the_effects(self):
        """Hiérarchie (critère 3) : chaque son de combat, même plafonné par sa crête, est au moins
        aussi fort que la cible de la partie et de l'annonceur ; la musique (sonie intégrée) est
        sous la cible la plus basse des effets."""
        fams = CFG["families"]
        floor = max(fams["partie"]["lufs"], fams["annonceur"]["lufs"])
        for s, p in files():
            if s["family"] == "combat":
                with self.subTest(p.name):
                    self.assertGreaterEqual(audio.measure(audio.decode(p, 1))["lufs_100ms"], floor)
        lowest_effect = min(f["lufs"] for k, f in fams.items() if k != "musique")
        self.assertLess(fams["musique"]["lufs"], lowest_effect)

    def test_combat_sounds_hit_on_the_first_milliseconds(self):
        for s, p in files():
            if s["family"] != "combat":
                continue
            with self.subTest(p.name):
                m = audio.measure(audio.decode(p, 1))
                self.assertLessEqual(m["onset_ms"], 2.0)
                if s["id"] not in generate.SLOW_ATTACK:  # souffles et chute : montée plus lente
                    self.assertLessEqual(m["attack_ms"], 5.0)

    def test_loops_join_without_a_click(self):
        for s, p in files():
            if s.get("loop"):
                with self.subTest(p.name):
                    self.assertLessEqual(audio.seam_jump(audio.decode(p, 2)), 10.0)


if __name__ == "__main__":
    unittest.main()
