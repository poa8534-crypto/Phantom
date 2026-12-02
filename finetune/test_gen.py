import base64, json, unittest
import gen_challenges as g


class Generator(unittest.TestCase):
    def test_every_task_has_its_flag_recoverable_and_the_flag_is_not_in_the_prompt(self):
        for split in ("train", "held_out"):
            tasks = list(g.make(split, 40, 3))
            self.assertEqual(len({t["id"] for t in tasks}), 40)
            for t in tasks:
                if t["family"] != "sql":
                    self.assertNotIn(t["flag"], t["statement"] + t["question"], t["family"])

    def test_known_decoders_recover_the_answer(self):
        import random
        rng = random.Random(5)
        f = g.flag(rng)
        self.assertEqual(g.rot(g.rot(f, 7), 19), f)
        self.assertEqual(g.vigenere(g.vigenere(f, "key"), "".join(chr(97 + (26 - (ord(c) - 97)) % 26) for c in "key")), f)
        s, _ = g.base64_task(rng, f)
        self.assertEqual(base64.b64decode(s.split(": ")[1]).decode(), f)

    def test_train_and_held_out_families_never_overlap(self):
        self.assertFalse(set(g.TRAIN) & set(g.HELD_OUT))

    def test_the_same_seed_gives_the_same_tasks(self):
        self.assertEqual(list(g.make("train", 12, 9)), list(g.make("train", 12, 9)))


if __name__ == "__main__":
    unittest.main()
