"""Tests des mesures (spec 012) sur des signaux synthétiques : python -m unittest test_audio"""

import unittest

import numpy as np

import audio

R = audio.RATE


def sine(freq, secs, amp=0.5):
    t = np.arange(int(secs * R)) / R
    return (amp * np.sin(2 * np.pi * freq * t))[:, None]


class Measures(unittest.TestCase):
    def test_a_997_hz_sine_at_minus_20_dbfs_reads_about_minus_20_lufs(self):
        x = sine(997, 5, amp=10 ** (-20 / 20) * np.sqrt(2))
        self.assertAlmostEqual(audio.loudness_integrated(x), -20.0, delta=0.5)

    def test_true_peak_sees_an_inter_sample_peak(self):
        x = sine(R / 4, 1, amp=1.0)  # échantillons pris à ±0,707 : la crête vraie est à 0 dB
        x = np.sin(2 * np.pi * (R / 4) * np.arange(R) / R + np.pi / 4)[:, None]
        self.assertLess(audio.db(np.abs(x).max()), -2.5)
        self.assertGreater(audio.true_peak_db(x), -0.5)

    def test_clipping_and_crest(self):
        clean = sine(200, 1)
        clipped = np.clip(sine(200, 1, amp=4.0), -1, 1)
        self.assertEqual(audio.clip_fraction(clean), 0.0)
        self.assertGreater(audio.clip_fraction(clipped), 0.5)
        self.assertAlmostEqual(audio.crest_db(clean), 3.0, delta=0.2)
        self.assertLess(audio.crest_db(clipped), 1.0)

    def test_a_clipped_noise_piles_up_against_its_ceiling_a_natural_one_does_not(self):
        rng = np.random.default_rng(1)
        noise = rng.normal(0, 0.3, (R, 1))
        self.assertLess(audio.pile_ratio(noise), 1.0)
        self.assertGreater(audio.pile_ratio(np.clip(noise * 3, -1, 1)), 1.0)

    def test_shape_puts_the_attack_on_the_first_millisecond(self):
        x = np.concatenate([np.zeros((int(0.08 * R), 1)), 0.001 * np.ones((100, 1)), sine(300, 0.3)])
        y = audio.shape(x, "sfx", 0.5)
        self.assertLess(audio.onset_index(y), int(0.002 * R))

    def test_gain_is_capped_by_the_true_peak_never_limited(self):
        m = {"lufs_100ms": -30.0, "lufs_i": None, "true_peak": -3.0}
        g, capped = audio.gain_for(m, "sfx", -11.0, -1.0)
        self.assertTrue(capped)
        self.assertAlmostEqual(g, 2.0)
        g, capped = audio.gain_for({"lufs_100ms": -12.0, "lufs_i": None, "true_peak": -10.0}, "sfx", -11.0, -1.0)
        self.assertFalse(capped)
        self.assertAlmostEqual(g, 1.0)


if __name__ == "__main__":
    unittest.main()
