#!/usr/bin/env -S uv run --locked --script
# /// script
# requires-python = ">=3.11"
# dependencies = ["python-dotenv==1.2.4"]
#
# [tool.uv]
# require-build-hashes = true
# preview-features = ["build-dependency-hashes"]
# ///
"""Run dotenv-limbo testcases through python-dotenv's dotenv_values()."""

import base64
import io
import json
import os
import sys

from dotenv import dotenv_values


def main() -> None:
    suite = json.load(sys.stdin.buffer)
    if type(suite["version"]) is not int or suite["version"] != 1:
        raise SystemExit("Unsupported dotenv-limbo version")

    # dotenv_values() consults the process environment during interpolation.
    os.environ.clear()
    results = []
    for case in suite["testcases"]:
        data = base64.b64decode(case["input_base64"], validate=True)
        with io.TextIOWrapper(io.BytesIO(data), encoding="utf-8") as stream:
            try:
                values = dotenv_values(stream=stream)
            except UnicodeDecodeError as error:
                results.append({"id": case["id"], "error": str(error)})
            else:
                results.append({"id": case["id"], "values": values})

    print(json.dumps({"version": 1, "harness": "python-dotenv", "results": results}))


if __name__ == "__main__":
    main()
