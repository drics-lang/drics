#!/usr/bin/env python3
"""The software bill of materials of `drics` (0.9.25, docs/gates/G3.md row 9a).

Writes a CycloneDX 1.5 JSON SBOM, offline, from:

- the build graph that `Cargo.lock` resolves to for the target (`cargo metadata --offline
  --locked --filter-platform TARGET`, which reads only `Cargo.lock` and `vendor/`): the
  crates linked into `drics` (scope `required`) and the crates that only build it, such as
  `cc` for ring's build script (scope `excluded`, property `drics:dependency-kind=build`);
- each crate's `license` field from `vendor/<crate>/Cargo.toml`;
- each crate's SHA-256 from `vendor/<crate>/.cargo-checksum.json`, checked against the
  checksum in `Cargo.lock` (a mismatch is an error: the vendored copy is not the locked one);
- two data components: the IANA tz database that jiff-tzdb embeds (its version from
  `vendor/jiff-tzdb/tzname.rs`) and the Mozilla root certificates that webpki-roots embeds.

Python standard library only; run it with `-I`:

    python3 -I scripts/sbom.py                  # writes docs/sbom/drics-<version>.cdx.json
    python3 -I scripts/sbom.py --out FILE
    python3 -I scripts/sbom.py --check          # exit 1 if the written SBOM is out of date
    python3 -I scripts/sbom.py --list required  # one `name version` per line, for tests

The output is deterministic: no time stamp unless SOURCE_DATE_EPOCH is set, and a serial
number derived from the content.
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib
import uuid

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def die(msg):
    print(f"sbom: {msg}", file=sys.stderr)
    sys.exit(2)


def host_target():
    out = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    for line in out.splitlines():
        if line.startswith("host: "):
            return line[len("host: "):].strip()
    die("rustc -vV printed no host")


def rustc_version():
    return subprocess.run(["rustc", "-V"], capture_output=True, text=True, check=True).stdout.strip()


def metadata(target):
    cmd = [
        "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
        "--filter-platform", target, "--manifest-path", os.path.join(ROOT, "Cargo.toml"),
    ]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        die("cargo metadata failed:\n" + r.stderr)
    return json.loads(r.stdout)


def lock_checksums():
    with open(os.path.join(ROOT, "Cargo.lock"), "rb") as f:
        lock = tomllib.load(f)
    return {(p["name"], p["version"]): p.get("checksum") for p in lock["package"]}


def vendored():
    """(name, version) -> (license, sha256 of the .crate) for every crate in vendor/."""
    out = {}
    vdir = os.path.join(ROOT, "vendor")
    for d in sorted(os.listdir(vdir)):
        toml = os.path.join(vdir, d, "Cargo.toml")
        if not os.path.isfile(toml):
            continue
        with open(toml, "rb") as f:
            pkg = tomllib.load(f)["package"]
        with open(os.path.join(vdir, d, ".cargo-checksum.json")) as f:
            sha = json.load(f).get("package")
        out[(pkg["name"], pkg["version"])] = (pkg.get("license"), sha, d)
    return out


def spdx(expr):
    """A license field as an SPDX expression: the old `MIT/Apache-2.0` form is `OR`."""
    if expr is None:
        return None
    return re.sub(r"\s*/\s*", " OR ", expr.strip())


def tree(target, edge_kinds):
    """`name version` of every crate `cargo tree` compiles for `target` over `edge_kinds`.

    `cargo metadata` lists an optional dependency as an edge even when no enabled feature
    turns it on (jiff's `log` and `serde_core`, reached only through weak `dep?/feature`
    entries), so its graph is filtered by this one, which resolves features as the build does.
    """
    r = subprocess.run(
        ["cargo", "tree", "--offline", "--locked", "-e", edge_kinds, "--target", target,
         "--prefix", "none", "-f", "{p}"],
        cwd=ROOT, capture_output=True, text=True)
    if r.returncode != 0:
        die("cargo tree failed:\n" + r.stderr)
    out = set()
    for line in r.stdout.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1].startswith("v"):
            out.add(f"{parts[0]} {parts[1][1:]}")
    return out


def graph(meta, target):
    """The crates reachable from `drics`: {id: kind}, kind `required` when reachable by
    normal dependencies only, else `build`; and the dependency edges by id. Only crates that
    `cargo tree` builds for `target` count (see `tree`)."""
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    pkgs = {p["id"]: p for p in meta["packages"]}
    built = tree(target, "normal,build")
    root = meta["resolve"]["root"]
    edges = {}
    for nid, n in nodes.items():
        edges[nid] = []
        for dep in n["deps"]:
            p = pkgs[dep["pkg"]]
            if f"{p['name']} {p['version']}" not in built:
                continue
            kinds = {k["kind"] for k in dep["dep_kinds"]}
            edges[nid].append((dep["pkg"], kinds))

    def walk(start_kinds):
        seen = set()
        stack = [root]
        while stack:
            cur = stack.pop()
            for pkg, kinds in edges[cur]:
                if kinds & start_kinds and pkg not in seen:
                    seen.add(pkg)
                    stack.append(pkg)
        return seen

    normal = walk({None})
    every = walk({None, "build"})
    kinds = {pid: ("required" if pid in normal else "build") for pid in every}
    return root, kinds, edges


def tzdb_version():
    with open(os.path.join(ROOT, "vendor", "jiff-tzdb", "tzname.rs")) as f:
        m = re.search(r'VERSION: Option<&str> = Some\(r"([^"]+)"\)', f.read())
    if not m:
        die("no version in vendor/jiff-tzdb/tzname.rs")
    return m.group(1)


def file_sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def build_sbom():
    target = host_target()
    meta = metadata(target)
    pkgs = {p["id"]: p for p in meta["packages"]}
    root, kinds, edges = graph(meta, target)
    locked = lock_checksums()
    vend = vendored()
    root_pkg = pkgs[root]
    version = root_pkg["version"]

    def ref(pid):
        p = pkgs[pid]
        return f"pkg:cargo/{p['name']}@{p['version']}"

    components = []
    for pid in sorted(kinds, key=lambda i: (pkgs[i]["name"], pkgs[i]["version"])):
        p = pkgs[pid]
        key = (p["name"], p["version"])
        if key not in vend:
            die(f"{p['name']} {p['version']} is in the build graph but not in vendor/")
        lic, sha, vdir = vend[key]
        if sha is None or locked.get(key) != sha:
            die(f"{p['name']} {p['version']}: vendor/{vdir}/.cargo-checksum.json has {sha}, "
                f"Cargo.lock has {locked.get(key)}")
        c = {
            "type": "library",
            "bom-ref": ref(pid),
            "name": p["name"],
            "version": p["version"],
            "scope": "required" if kinds[pid] == "required" else "excluded",
            "hashes": [{"alg": "SHA-256", "content": sha}],
            "licenses": [{"expression": spdx(lic)}] if lic else [],
            "purl": ref(pid),
            "properties": [
                {"name": "drics:dependency-kind", "value": kinds[pid]},
                {"name": "drics:vendor-dir", "value": f"vendor/{vdir}"},
            ],
        }
        if p.get("description"):
            c["description"] = " ".join(p["description"].split())
        components.append(c)

    by_name = {pkgs[pid]["name"]: pid for pid in kinds}
    tz = tzdb_version()
    if "jiff-tzdb" in by_name:
        tzfile = os.path.join(ROOT, "vendor", "jiff-tzdb", "concatenated-zoneinfo.dat")
        components.append({
            "type": "data",
            "bom-ref": f"data:iana-tzdb@{tz}",
            "name": "IANA tz database",
            "version": tz,
            "scope": "required",
            "description": "the time zone database that jiff-tzdb embeds (tzdb-bundle-always); "
                           "std.time reads it",
            "hashes": [{"alg": "SHA-256", "content": file_sha256(tzfile)}],
            "licenses": [{"license": {"id": "LicenseRef-IANA-tzdb-public-domain",
                                      "name": "public domain (IANA tz database)"}}],
            "externalReferences": [{"type": "website", "url": "https://www.iana.org/time-zones"}],
            "properties": [{"name": "drics:embedded-by", "value": ref(by_name["jiff-tzdb"])}],
        })
    if "webpki-roots" in by_name:
        wr = os.path.join(ROOT, "vendor", "webpki-roots", "src", "lib.rs")
        with open(wr) as f:
            roots = f.read().count("TrustAnchor {")
        wv = pkgs[by_name["webpki-roots"]]["version"]
        components.append({
            "type": "data",
            "bom-ref": f"data:mozilla-ca-roots@webpki-roots-{wv}",
            "name": "Mozilla root certificates",
            "version": f"webpki-roots {wv}",
            "scope": "required",
            "description": f"{roots} root certificates trusted by Mozilla (CCADB), compiled into "
                           "webpki-roots; std.http's TLS client trusts them",
            "hashes": [{"alg": "SHA-256", "content": file_sha256(wr)}],
            "licenses": [{"expression": "CDLA-Permissive-2.0"}],
            "externalReferences": [{"type": "website", "url": "https://www.ccadb.org/"}],
            "properties": [
                {"name": "drics:embedded-by", "value": ref(by_name["webpki-roots"])},
                {"name": "drics:root-count", "value": str(roots)},
            ],
        })

    dependencies = []
    for pid in [root] + sorted(kinds, key=ref):
        on = sorted({ref(d) for d, k in edges[pid] if d in kinds and k & {None, "build"}})
        if pid == by_name.get("jiff-tzdb"):
            on.append(f"data:iana-tzdb@{tz}")
        if pid == by_name.get("webpki-roots"):
            on.append(next(c["bom-ref"] for c in components if c["name"] == "Mozilla root certificates"))
        dependencies.append({"ref": ref(pid), "dependsOn": on})

    meta_block = {
        "tools": {"components": [{"type": "application", "name": "scripts/sbom.py",
                                  "version": version}]},
        "component": {
            "type": "application",
            "bom-ref": ref(root),
            "name": "drics",
            "version": version,
            "description": " ".join((root_pkg.get("description") or "").split()),
            "licenses": [{"expression": root_pkg.get("license") or "Apache-2.0"}],
            "purl": ref(root),
            "supplier": {"name": "Neodrics Technologies"},
        },
        "properties": [
            {"name": "drics:target", "value": target},
            {"name": "drics:rustc", "value": rustc_version()},
            {"name": "drics:cargo-lock-sha256", "value": file_sha256(os.path.join(ROOT, "Cargo.lock"))},
            {"name": "drics:runtime-library",
             "value": "libdrics_rt.a: drics's own src/text.rs, src/bigint.rs and src/rt.rs with "
                      "Rust's std, built by build.rs and embedded in drics"},
        ],
    }
    if os.environ.get("SOURCE_DATE_EPOCH"):
        import datetime
        t = datetime.datetime.fromtimestamp(int(os.environ["SOURCE_DATE_EPOCH"]), datetime.UTC)
        meta_block["timestamp"] = t.strftime("%Y-%m-%dT%H:%M:%SZ")

    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": meta_block,
        "components": components,
        "dependencies": dependencies,
    }
    body = json.dumps(bom, sort_keys=True)
    serial = uuid.uuid5(uuid.NAMESPACE_URL, "drics-sbom:" + hashlib.sha256(body.encode()).hexdigest())
    bom = {"bomFormat": "CycloneDX", "specVersion": "1.5",
           "serialNumber": f"urn:uuid:{serial}", **{k: v for k, v in bom.items()
                                                    if k not in ("bomFormat", "specVersion")}}
    return version, bom


def main(argv):
    out = None
    check = False
    listing = None
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--out" and i + 1 < len(argv):
            out = argv[i + 1]
            i += 1
        elif a == "--check":
            check = True
        elif a == "--list" and i + 1 < len(argv) and argv[i + 1] in ("required", "build", "all"):
            listing = argv[i + 1]
            i += 1
        else:
            print(__doc__.strip(), file=sys.stderr)
            return 2
        i += 1
    version, bom = build_sbom()
    if listing:
        for c in bom["components"]:
            if c["type"] != "library":
                continue
            kind = next(p["value"] for p in c["properties"] if p["name"] == "drics:dependency-kind")
            if listing == "all" or listing == kind:
                print(f"{c['name']} {c['version']}")
        return 0
    text = json.dumps(bom, indent=2, ensure_ascii=False) + "\n"
    path = out or os.path.join(ROOT, "docs", "sbom", f"drics-{version}.cdx.json")
    if check:
        try:
            with open(path, encoding="utf-8") as f:
                old = f.read()
        except OSError:
            old = None
        if old != text:
            print(f"sbom: {path} is out of date: run python3 -I scripts/sbom.py", file=sys.stderr)
            return 1
        print(f"sbom: {path} is up to date ({len(bom['components'])} components)")
        return 0
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    libs = [c for c in bom["components"] if c["type"] == "library"]
    req = sum(1 for c in libs if c["scope"] == "required")
    print(f"sbom: wrote {path}: {len(libs)} crates ({req} linked, {len(libs) - req} build-only), "
          f"{len(bom['components']) - len(libs)} data components")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
