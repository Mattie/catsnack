import base64
import json
from pathlib import Path

import pytest

import catsnack


CORPUS_PATH = Path(__file__).parents[2] / "conformance" / "cases.json"
CASES = json.loads(CORPUS_PATH.read_text(encoding="utf-8"))["cases"]


@pytest.mark.parametrize("case", CASES, ids=lambda case: case["id"])
def test_python_binding_matches_shared_conformance_corpus(case, tmp_path):
    for relative, encoded in case["files"].items():
        destination = tmp_path / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(base64.b64decode(encoded))

    roots = {
        name: tmp_path / relative
        for name, relative in case.get("roots", {}).items()
    }
    expected_error = case.get("expected_error")
    try:
        rendered = catsnack.plan(
            tmp_path / case["entry"],
            roots=roots,
            profile=case["syntax"],
            target_os=case.get("target_os"),
        ).render(case.get("context", {}), decisions=case.get("decisions"))
    except catsnack.CatsnackError as error:
        if expected_error is None:
            raise
        assert error.code == expected_error
        return

    assert expected_error is None, f"expected {expected_error}, render succeeded"
    assert rendered.text.encode("utf-8") == base64.b64decode(
        case["expected_output"]
    )
