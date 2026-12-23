import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from corpus.lint import clip
from corpus.metrics import (
    MIN_AI_FILES,
    SEPARATES_LIFT,
    SEPARATES_RATE,
    lift,
    pct,
    per_1k_words,
    per_kloc,
    precision,
    precision_at_prior,
    rule_verdict,
)


class TestMetrics(unittest.TestCase):
    def test_precision(self):
        self.assertIsNone(precision(0.0, 0.0))
        self.assertEqual(precision(4.0, 4.0), 0.5)
        self.assertEqual(precision(0.0, 4.0), 1.0)

    def test_precision_at_prior(self):
        self.assertIsNone(precision_at_prior(0, 0))
        self.assertEqual(precision_at_prior(3, 1), 0.75)

    def test_lift(self):
        self.assertEqual(lift(0.0, 0.0), "n/a")
        self.assertEqual(lift(0.0, 5.0), "inf")
        self.assertEqual(lift(10.0, 20.0), 2.0)

    def test_pct(self):
        self.assertEqual(pct(1, 4), 25.0)
        self.assertEqual(pct(0, 0), 0.0)

    def test_density_helpers(self):
        self.assertEqual(per_kloc(2, 1000), 2.0)
        self.assertEqual(per_1k_words(2, 500), 4.0)

    def test_clip(self):
        clipped, _offset = clip("x" * 300, 1)
        self.assertTrue(clipped.endswith("…"))
        self.assertEqual(len(clipped), 231)  # LINE_MAX + 1
        self.assertEqual(clip("short line", 1), ("short line", 0))


class TestRuleVerdict(unittest.TestCase):

    def test_nodata_below_min_ai_files(self):
        self.assertEqual(rule_verdict(0, 100, MIN_AI_FILES - 1, 100), "nodata")

    def test_separates_on_infinite_lift(self):
        self.assertEqual(rule_verdict(0, 100, MIN_AI_FILES, 100), "sep")

    def test_separates_on_a_high_finite_lift(self):
        self.assertEqual(rule_verdict(10, 100, 40, 100), "sep")  # lift 4.0 >= SEPARATES_LIFT

    def test_weak_below_the_separates_threshold(self):
        self.assertEqual(rule_verdict(10, 100, 20, 100), "weak")  # lift 2.0

    def test_leans_human_below_point_67(self):
        self.assertEqual(rule_verdict(30, 100, MIN_AI_FILES, 100), "inv")  # lift 0.5

    def test_at_chance_around_lift_one(self):
        self.assertEqual(rule_verdict(20, 100, 20, 100), "chance")  # lift 1.0

    def test_constants_match_the_html_template(self):
        # report_template.html hardcodes these thresholds
        self.assertEqual((MIN_AI_FILES, SEPARATES_LIFT, SEPARATES_RATE), (15, 3, 1))


if __name__ == "__main__":
    unittest.main()
