"""Check Douglas's author metadata without restricting other contributors."""
import json
from pathlib import Path

import yaml

ORCID = "0009-0005-0398-3895"
SURNAME = "Pompermayer"


def check(label, authors, key, expected):
    matches = [
        author for author in authors
        if str(author.get("orcid", "")).removeprefix("https://orcid.org/") == ORCID
    ]
    if len(matches) != 1 or matches[0].get(key) != expected:
        raise SystemExit(f"{label}: expected exactly one {ORCID} with {key} = {expected!r}")
    print(f"OK: {label}")


zenodo = json.loads(Path(".zenodo.json").read_text(encoding="utf-8"))
cff = yaml.safe_load(Path("CITATION.cff").read_text(encoding="utf-8"))
check(".zenodo.json creators", zenodo["creators"], "name", f"{SURNAME}, Douglas")
check("CITATION.cff authors", cff["authors"], "family-names", SURNAME)
if "preferred-citation" in cff:
    check("CITATION.cff preferred-citation", cff["preferred-citation"]["authors"],
          "family-names", SURNAME)
