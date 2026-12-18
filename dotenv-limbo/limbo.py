#!/usr/bin/env -S uv run --locked --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["pydantic==2.14.4", "annotated-types>=0.7"]
#
# [tool.uv]
# require-build-hashes = true
# preview-features = ["build-dependency-hashes"]
# ///
"""Compile the dotenv-limbo corpus or run it against an external harness."""

import argparse
import base64
import json
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Annotated, Literal, Self

from annotated_types import Predicate
from pydantic import BaseModel, Field, NonNegativeInt, model_validator

CASES = Path(__file__).resolve().parent / "cases"
CaseID = Annotated[str, Field(pattern=r"^[SX][0-9]{3}$")]
NonBlank = Annotated[str, Field(pattern=r"\S")]
Definitions = dict[str, str | None]
Expected = Literal["FAILURE"] | Definitions
Outcome = Literal["pass", "accepted", "rejected", "different", "skipped"]


class Model(BaseModel, strict=True, extra="forbid"):
    pass


class Unassigned(Model):
    unassigned: Annotated[bool, Predicate(bool)]


class Case(Model):
    id: CaseID
    extensions: list[Literal["lax-assignment", "undefined-variables"]] = []
    max_value_bytes: NonNegativeInt | None = None
    max_total_bytes: NonNegativeInt | None = None

    # Only the parser options and input go to the harness.
    description: NonBlank = Field(exclude=True)
    base64: bool = Field(default=False, exclude=True)
    expected: Literal["FAILURE"] | dict[str, str | Unassigned] = Field(exclude=True)

    @model_validator(mode="after")
    def check_extensions(self) -> Self:
        if bool(self.extensions) != self.id.startswith("X"):
            raise ValueError("extensions must be specified for X cases only")
        return self

    @property
    def group(self) -> str:
        if self.extensions:
            return "extensions"
        if self.max_value_bytes is not None or self.max_total_bytes is not None:
            return "limits"
        return "standard"

    def expectation(self) -> Expected:
        if self.expected == "FAILURE":
            return "FAILURE"
        return {
            name: None if isinstance(value, Unassigned) else value
            for name, value in self.expected.items()
        }


def load_case(path: Path) -> tuple[Case, bytes]:
    case_id, _, slug = path.stem.partition("-")
    if not slug:
        raise ValueError("missing testcase slug")

    # Text-mode reads would normalize CRLF and lone CR in the body.
    source = path.read_bytes().decode("utf-8")
    header, separator, body = source.partition("\n+++\n\n")
    if not header.startswith("+++\n") or not separator:
        raise ValueError("expected +++ delimiters and one blank line before the body")

    case = Case(id=case_id, **tomllib.loads(header[4:]))
    data = body.encode("utf-8")
    if case.base64:
        data = base64.b64decode(data.removesuffix(b"\n"), validate=True)
    return case, data


def compile_suite(directory: Path) -> tuple[dict[str, Case], dict]:
    cases = {}
    testcases = []
    for path in sorted(directory.glob("*.txt")):
        try:
            case, data = load_case(path)
        except (TypeError, ValueError) as error:
            raise ValueError(f"{path}: {error}") from error
        if case.id in cases:
            raise ValueError(f"duplicate testcase ID {case.id}")
        cases[case.id] = case
        testcases.append(
            {
                **case.model_dump(exclude_none=True),
                "input_base64": base64.b64encode(data).decode("ascii"),
            }
        )
    if not cases:
        raise ValueError(f"no testcases in {directory}")
    return cases, {"version": 1, "testcases": testcases}


class Parsed(Model):
    id: CaseID
    values: Definitions


class Rejected(Model):
    id: CaseID
    error: NonBlank


class Skipped(Model):
    id: CaseID
    skipped: NonBlank


Observation = Parsed | Rejected | Skipped


class Harness(Model):
    version: int = Field(ge=1, le=1)
    harness: NonBlank

    @classmethod
    def read(cls, data: bytes) -> Self:
        # Reject duplicate keys before the JSON decoder discards them.
        def unique_keys(pairs):
            obj = dict(pairs)
            if len(obj) != len(pairs):
                raise ValueError("duplicate JSON key")
            return obj

        return cls.model_validate(
            json.loads(data.decode("utf-8"), object_pairs_hook=unique_keys)
        )


class Response(Harness):
    results: list[Observation]


class BaselineEntry(BaseModel):
    outcome: Outcome


class Baseline(Harness):
    results: dict[CaseID, BaselineEntry] = Field(min_length=1)
    changes: dict | None = None


def score(expected: Expected, actual: Observation) -> Outcome:
    if isinstance(actual, Skipped):
        return "skipped"
    if isinstance(actual, Rejected):
        return "pass" if expected == "FAILURE" else "rejected"
    if expected == "FAILURE":
        return "accepted"
    return "pass" if actual.values == expected else "different"


def evaluate(cases: dict[str, Case], response: Response) -> dict:
    results = {}
    for result in response.results:
        if result.id not in cases:
            raise ValueError(f"unknown testcase ID {result.id}")
        if result.id in results:
            raise ValueError(f"duplicate result for {result.id}")
        case = cases[result.id]
        expected = case.expectation()
        results[result.id] = {
            "group": case.group,
            "outcome": score(expected, result),
            "expected": expected,
            "actual": result.model_dump(exclude={"id"}),
        }
    missing = cases.keys() - results.keys()
    if missing:
        raise ValueError(f"missing results: {', '.join(sorted(missing))}")
    return {"version": 1, "harness": response.harness, "results": results}


def compare(previous: Baseline, report: dict) -> dict:
    if previous.harness != report["harness"]:
        raise ValueError("baseline is for a different harness")
    before = {k: v.outcome for k, v in previous.results.items()}
    after = {k: v["outcome"] for k, v in report["results"].items()}
    return {
        key: {"before": before.get(key), "after": after.get(key)}
        for key in before.keys() | after.keys()
        if before.get(key) != after.get(key)
    }


def run(command: list[str], suite: dict, timeout: int) -> Response:
    # Resolve the executable before clearing the environment for variable expansion.
    executable = shutil.which(command[0])
    if executable is None:
        raise FileNotFoundError(f"harness executable not found: {command[0]}")
    process = subprocess.run(
        [executable, *command[1:]],
        input=json.dumps(suite).encode(),
        stdout=subprocess.PIPE,
        env={},
        timeout=timeout,
        check=True,
    )
    return Response.read(process.stdout)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    compile_cmd = commands.add_parser("compile", help="Emit the harness input")
    run_cmd = commands.add_parser("run", help="Run a harness and emit scored results")
    for cmd in (compile_cmd, run_cmd):
        cmd.add_argument("--cases", type=Path, default=CASES)
        cmd.add_argument(
            "-o", "--output", type=Path, help="Write JSON to a file instead of stdout"
        )

    run_cmd.add_argument(
        "--timeout", type=int, default=30, help="Suite timeout in seconds"
    )
    run_cmd.add_argument(
        "--check", action="store_true", help="Fail on mismatches or skips"
    )
    run_cmd.add_argument(
        "--baseline", type=Path, help="Fail on regressions against a saved report"
    )
    run_cmd.add_argument("command", nargs="+", help="Harness command and arguments")
    args = parser.parse_args()

    cases, output = compile_suite(args.cases)
    failed = False
    if args.action == "run":
        if args.timeout <= 0:
            run_cmd.error("the timeout must be positive")
        response = run(args.command, output, args.timeout)
        output = evaluate(cases, response)
        if args.check:
            failed = any(r["outcome"] != "pass" for r in output["results"].values())
        if args.baseline:
            baseline = Baseline.read(args.baseline.read_bytes())
            changes = compare(baseline, output)
            output["changes"] = changes
            failed |= any(
                c["before"] == "pass" and c["after"] is not None
                for c in changes.values()
            )

    data = json.dumps(output, sort_keys=True, indent=2) + "\n"
    if args.output:
        args.output.write_text(data, encoding="utf-8")
    else:
        sys.stdout.write(data)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        print(f"limbo: {error}", file=sys.stderr)
        sys.exit(2)
