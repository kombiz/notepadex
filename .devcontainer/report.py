"""Turns nextest's JUnit report into the Playwright-shaped JSON that the
sandbox runner reads, with the last screenshot of each interface test."""

import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

artifacts = Path(sys.argv[1]).resolve()
suites = []
for suite in ET.parse(artifacts / "nextest/verify/junit.xml").getroot().iter("testsuite"):
    specs = []
    for case in suite.iter("testcase"):
        name = case.get("name", "")
        if case.find("failure") is not None or case.find("error") is not None:
            status = "failed"
        elif case.find("skipped") is not None:
            status = "skipped"
        else:
            status = "passed"
        shot = artifacts / "shots" / (name.removeprefix("uitest::").replace("::", "-") + ".png")
        attachments = (
            [{"name": "screenshot", "contentType": "image/png", "path": str(shot)}]
            if shot.is_file()
            else []
        )
        result = {"status": status, "attachments": attachments}
        specs.append({"title": name, "tests": [{"results": [result]}]})
    suites.append({"title": suite.get("name", ""), "specs": specs})
(artifacts / "playwright.json").write_text(json.dumps({"suites": suites}))
