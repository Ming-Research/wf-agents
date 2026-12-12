#!/usr/bin/env python3
"""Tests of `measure.py`, the harness of the measure workflow: each case runs it on three checkouts made in a temporary
directory, with a stand-in measurement, a short bash script, in place of the project's. Run it with
`python3 ci/measure_test.py` from any directory.
"""

import contextlib
import csv
import importlib.util
import io
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parent / "measure.py"
spec = importlib.util.spec_from_file_location("measure", SCRIPT)
measure = importlib.util.module_from_spec(spec)
spec.loader.exec_module(measure)

# A stand-in measurement: it logs each call to `calls` beside the checkouts. In the pieces phase it writes the pieces
# the file `pieces` beside the checkouts holds, or `set` and `get`. In the time phase it writes the rows the file
# `rows.<side>` holds for its side, if there is one, with `ROUND` replaced by the round and `PIECE` by the piece.
STAND_IN = """set -euo pipefail
echo "$MEASURE_PHASE $MEASURE_SIDE ${MEASURE_ROUND:-} ${MEASURE_PIECE:-} ${MEASURE_PIECES:-} $(basename "$PWD") \
$MEASURE_ARGUMENTS" >> "$MEASURE_CANDIDATE/../calls"
if [ "$MEASURE_PHASE" = pieces ]; then
  if [ -f "$MEASURE_CANDIDATE/../pieces" ]; then cat "$MEASURE_CANDIDATE/../pieces" >> "$MEASURE_ROWS"
  else printf 'set\\nget\\n' >> "$MEASURE_ROWS"; fi
fi
[ "$MEASURE_PHASE" = time ] || exit 0
rows="$MEASURE_CANDIDATE/../rows.$MEASURE_SIDE"
[ -f "$rows" ] && sed "s/ROUND/$MEASURE_ROUND/; s/PIECE/$MEASURE_PIECE/" "$rows" >> "$MEASURE_ROWS"
exit 0
"""


class Checkouts:
    """Three checkouts and a scratch directory in a temporary directory, the candidate holding `measure/stand`."""

    def __init__(self, tmp: Path, script: str = STAND_IN):
        self.tmp = tmp
        for side in measure.SIDES:
            (tmp / side).mkdir()
        (tmp / "candidate/measure").mkdir()
        (tmp / "candidate/measure/stand").write_text(script)
        self.out = tmp / "measurement.csv"

    def rows(self, side: str, text: str):
        (self.tmp / f"rows.{side}").write_text(text)

    def pieces(self, text: str):
        (self.tmp / "pieces").write_text(text)

    def args(self, phase: str, *extra: str) -> list:
        args = [phase, "stand"]
        for side in measure.SIDES:
            args += [f"--{side}", str(self.tmp / side)]
        args += ["--scratch", str(self.tmp / "scratch"), "--arguments", "file=a tests=b"]
        if phase == "time":
            args += ["--out", str(self.out)]
        return args + list(extra)

    def calls(self) -> list:
        return [" ".join(line.split()) for line in (self.tmp / "calls").read_text().splitlines()]

    def table(self) -> list:
        return list(csv.reader(self.out.read_text().splitlines()))


def run(args: list):
    """Runs the harness, and returns its exit code and what it said on its standard error."""
    err = io.StringIO()
    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
        code = measure.main(args)
    return code, err.getvalue()


class Phases(unittest.TestCase):
    def test_the_sides_rotate_by_the_rounds_number_whichever_slice_it_is_in(self):
        self.assertEqual([measure.order(r) for r in range(1, 5)], [
            ["base", "twin", "candidate"], ["twin", "candidate", "base"], ["candidate", "base", "twin"],
            ["base", "twin", "candidate"],
        ])
        self.assertEqual(measure.order(8), measure.order(2))

    def test_prepare_asks_for_the_pieces_then_runs_once_in_each_side_for_them_and_times_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            self.assertEqual(run(c.args("prepare")), (0, ""))
            self.assertEqual(c.calls(), [
                "pieces candidate candidate file=a tests=b",
                "prepare base set get base file=a tests=b", "prepare twin set get twin file=a tests=b",
                "prepare candidate set get candidate file=a tests=b",
            ])
            self.assertFalse(c.out.exists())

    def test_the_slice_runs_its_rounds_each_piece_in_each_side_in_the_rotating_order(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            self.assertEqual(run(c.args("time", "--first", "7", "--rounds", "2")), (0, ""))
            self.assertEqual(c.calls(), ["pieces candidate candidate file=a tests=b"] + [
                f"time {side} {round_} {piece} {side} file=a tests=b"
                for round_ in (7, 8) for piece in ("set", "get") for side in measure.order(round_)
            ])

    def test_every_phase_in_every_side_is_given_the_bases_root_and_not_one_from_the_harnesss_own_environment(self):
        script = 'echo "$MEASURE_PHASE $MEASURE_SIDE ${MEASURE_BASE:-none}" >> "$MEASURE_CANDIDATE/../bases"\n' + STAND_IN
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {"MEASURE_BASE": "/elsewhere"}):
            c = Checkouts(Path(tmp), script)
            self.assertEqual(run(c.args("prepare")), (0, ""))
            self.assertEqual(run(c.args("time", "--first", "1", "--rounds", "1")), (0, ""))
            given = [line.split() for line in (Path(tmp) / "bases").read_text().splitlines()]
            base = str((Path(tmp) / "base").resolve())
        self.assertEqual({(phase, side) for phase, side, _ in given},
                         {("pieces", "candidate")} | {(phase, side) for phase in ("prepare", "time")
                                                      for side in measure.SIDES})
        self.assertEqual({root for _, _, root in given}, {base})

    def test_only_the_pieces_named_are_measured_and_prepared(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            self.assertEqual(run(c.args("prepare", "--pieces", "get")), (0, ""))
            self.assertEqual(run(c.args("time", "--first", "1", "--rounds", "1", "--pieces", "get")), (0, ""))
            calls = c.calls()
        self.assertEqual(calls[1], "prepare base get base file=a tests=b")
        self.assertEqual([call.split()[3] for call in calls if call.startswith("time ")], ["get"] * 3)


class Table(unittest.TestCase):
    def test_each_round_piece_and_side_is_a_row_with_its_time_by_the_clock_and_each_metric(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            # Each side writes the round in its metric `compiling`, and a `preparing` that took no time, a true 0.
            c.rows("base", "compiling,1.ROUND\npreparing,0\n")
            c.rows("twin", "compiling,2.ROUND\npreparing,0\n")
            c.rows("candidate", "compiling,3.ROUND\npreparing,0.0\n")
            self.assertEqual(run(c.args("time", "--first", "4", "--rounds", "2")), (0, ""))
            rows = c.table()
        self.assertEqual(rows[0], ["side", "round", "piece", "took", "compiling", "preparing"])
        self.assertEqual(len(rows), 1 + 2 * 2 * 3)
        self.assertEqual([(r[0], r[1], r[2]) for r in rows[1:4]],
                         [(side, "4", "set") for side in measure.order(4)])
        self.assertTrue(all(float(r[3]) > 0 for r in rows[1:]), "every run took some time")
        of = {(r[0], r[1], r[2]): (float(r[4]), float(r[5])) for r in rows[1:]}
        self.assertEqual(of[("twin", "5", "get")], (2.5, 0.0))
        self.assertEqual(of[("candidate", "4", "set")], (3.4, 0.0))

    def test_a_piece_with_signs_a_name_may_hold_is_written_as_csv_quotes_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            c.pieces("set,16\n")
            for side in measure.SIDES:
                c.rows(side, "rps,150000\n")
            self.assertEqual(run(c.args("time", "--first", "1", "--rounds", "1")), (0, ""))
            self.assertEqual({r[2] for r in c.table()[1:]}, {"set,16"})
            self.assertIn('"set,16"', c.out.read_text())


class Refused(unittest.TestCase):
    def refused(self, rows: dict, script: str = STAND_IN, pieces: str = None, *extra: str) -> str:
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp), script)
            for side, text in rows.items():
                c.rows(side, text)
            if pieces is not None:
                c.pieces(pieces)
            code, said = run(c.args("time", "--first", "1", "--rounds", "2", *extra))
            self.assertEqual(code, 1, said)
            self.assertFalse(c.out.exists(), "a refused run writes no file")
        return said

    def test_a_metric_that_is_no_finite_number_is_refused(self):
        for value in ("abc", "nan", "inf", ""):
            with self.subTest(value=value):
                self.assertIn("which is no finite number", self.refused({"base": f"compiling,{value}\n"}))

    def test_a_line_that_is_not_a_metric_and_value_or_names_a_column_or_a_metric_twice_is_refused(self):
        self.assertIn("is not `metric,value`", self.refused({"base": "compiling\n"}))
        self.assertIn("names no metric", self.refused({"base": "a b,1\n"}))
        self.assertIn("`took` is a column of the harness's own", self.refused({"base": "took,1\n"}))
        self.assertIn("the metric compiling is written twice", self.refused({"base": "compiling,1\ncompiling,2\n"}))

    def test_a_run_that_wrote_other_metrics_than_the_first_is_refused(self):
        said = self.refused({"base": "compiling,1\n", "twin": "compiling,1\n", "candidate": "compiling,1\nextra,1\n"})
        self.assertIn("it wrote the metrics compiling, extra, and the first run wrote compiling", said)

    def test_pieces_that_are_no_names_or_a_piece_not_measured_are_refused(self):
        self.assertIn("is no piece's name", self.refused({}, STAND_IN, "a piece\n"))
        self.assertIn("the piece set is written twice", self.refused({}, STAND_IN, "set\nset\n"))
        self.assertIn("it wrote no piece", self.refused({}, STAND_IN, "\n"))
        self.assertIn("--pieces names put, which the measurement does not measure for this request: it measures "
                      "set, get", self.refused({}, STAND_IN, None, "--pieces", "get put"))

    def test_a_measurement_that_fails_is_refused_with_the_end_of_its_output(self):
        failing = ('if [ "$MEASURE_SIDE" = twin ] && [ "${MEASURE_ROUND:-}" = 2 ]; then echo "the build broke"; '
                   'exit 3; fi\n' + STAND_IN)
        said = self.refused({}, failing)
        self.assertIn("the measurement stand failed with 3 in the twin checkout, round 2, piece set", said)
        self.assertIn("the build broke", said)
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp), 'if [ "$MEASURE_PHASE" = prepare ]; then echo cannot prepare; exit 4; fi\n'
                          + STAND_IN)
            code, said = run(c.args("prepare"))
        self.assertEqual(code, 1)
        self.assertIn("failed with 4 in the base checkout, the prepare phase", said)
        self.assertIn("cannot prepare", said)
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp), "echo no such key\nexit 5\n")
            code, said = run(c.args("prepare"))
        self.assertEqual(code, 1)
        self.assertIn("failed with 5 in the candidate checkout, the pieces phase", said)

    def test_a_run_whose_time_by_the_clock_is_not_above_zero_is_refused(self):
        with mock.patch.object(measure.time, "monotonic", return_value=7.0):
            self.assertIn("not above zero: nothing ran", self.refused({}))

    def test_a_name_that_is_not_a_measurements_a_measurement_the_candidate_lacks_or_no_slice_cannot_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = Checkouts(Path(tmp))
            args = c.args("time", "--first", "1", "--rounds", "1")
            self.assertEqual(run([args[0], "../stand"] + args[2:])[0], 2)
            code, said = run([args[0], "missing"] + args[2:])
            self.assertEqual(code, 2)
            self.assertIn("the candidate has no file measure/missing", said)
            self.assertEqual(run(c.args("time", "--first", "0", "--rounds", "1"))[0], 2)
            self.assertEqual(run(c.args("time", "--first", "1", "--rounds", "0"))[0], 2)
            self.assertEqual(run(c.args("time", "--first", "1"))[0], 2)
            self.assertFalse(c.out.exists())


if __name__ == "__main__":
    for key in measure.GIVEN:
        os.environ.pop(key, None)
    unittest.main()
