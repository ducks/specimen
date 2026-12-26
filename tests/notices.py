"""Collect locked Linux crate license texts without embedding host paths."""
import json
from pathlib import Path
import subprocess

target = subprocess.check_output(["rustc","-vV"],text=True).split("host: ")[1].splitlines()[0]
packages=json.loads(subprocess.check_output(["cargo","metadata","--offline","--locked","--format-version","1","--filter-platform",target]))["packages"]
for p in sorted(packages,key=lambda p:(p["name"],p["version"])):
    if not p["source"]:
        continue
    root=Path(p["manifest_path"]).parent
    print("\n",p["name"],p["version"],p["license"],"\n")
    for f in sorted(root.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE","NOTICE","COPYING","COPYRIGHT")):
            print(f.read_text(errors="replace"))
