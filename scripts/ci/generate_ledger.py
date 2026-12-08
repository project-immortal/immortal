#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""Deterministically generate and verify cleanroom ledger artifacts from shards."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import textwrap
from pathlib import Path
from typing import Any

CANONICAL_SLICES = ("upk", "mcts_tcp", "ue3_udp", "combat_physics", "oracle_future")
ALLOWED_STATUSES = ("satisfied", "partial", "in_progress", "open", "planned", "archived")
_SHA256_RE = re.compile(r"^[a-f0-9]{64}$")
_EV_ID_RE = re.compile(r"^ev_[a-f0-9]{64}$")
_BUNDLE_KEYS = frozenset(
    {"artifacts", "captures", "environments", "providers", "records", "scenarios", "unknowns"}
)
_REVIEWED_KEYS = frozenset(
    {
        "obligation_id",
        "obligation_version",
        "title",
        "application_layer",
        "family",
        "target",
        "required",
        "required_case_kinds",
        "required_original_authority",
        "required_fixture_authority",
        "required_verifier_authority",
        "requires_parser_type",
        "dependency_obligation_ids",
        "residual_unknown_ids",
        "unavailable_authority",
        "required_next_evidence",
        "disposition",
        "review_evidence_ids",
    }
)
_BINDING_KEYS = frozenset(
    {"obligation_id", "owner", "parser_type", "original_cases", "fixtures", "verifier"}
)
_FORBIDDEN_HOST_PATHS = (
    "/" + "mnt/" + "fast_data",
    "/" + "home/" + "kuasha",
    "/" + "Users/",
)
MAX_MD_LINE_LEN = 120


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_file(path: Path) -> str:
    if not path.is_file():
        raise FileNotFoundError(f"Missing required path on disk: {path}")
    return _sha256_bytes(path.read_bytes())


def _dump_json(obj: Any) -> str:
    return json.dumps(obj, indent=2) + "\n"


def _load_shards(ledger_dir: Path) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    evidence_path = ledger_dir / "evidence.json"
    slices_dir = ledger_dir / "slices"
    if not evidence_path.is_file():
        raise FileNotFoundError(f"Missing evidence shard: {evidence_path}")
    if not slices_dir.is_dir():
        raise FileNotFoundError(f"Missing slices directory: {slices_dir}")

    evidence = json.loads(evidence_path.read_text(encoding="utf-8"))
    found = {p.stem: p for p in slices_dir.glob("*.json")}
    ordered_names = [s for s in CANONICAL_SLICES if s in found]
    ordered_names.extend(sorted(n for n in found if n not in CANONICAL_SLICES))
    if not ordered_names:
        raise ValueError(f"No slice JSON files found in {slices_dir}")

    slices: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for name in ordered_names:
        data = json.loads(found[name].read_text(encoding="utf-8"))
        obs = data.get("obligations")
        if not isinstance(obs, list) or not obs:
            raise ValueError(f"Slice {name}.json must contain a non-empty 'obligations' list")
        for item in obs:
            oid = item.get("id")
            if not isinstance(oid, str) or not oid:
                raise ValueError(f"Slice {name}.json has obligation with invalid 'id'")
            if oid in seen_ids:
                raise ValueError(f"Duplicate obligation ID '{oid}' across slices")
            seen_ids.add(oid)
        slices.append(data)
    return evidence, slices


def _build_evidence_bundle(evidence: dict[str, Any]) -> list[dict[str, Any]]:
    records = evidence.get("evidence_records", [])
    if not isinstance(records, list) or not records:
        raise ValueError("evidence.json must contain non-empty 'evidence_records'")
    out: list[dict[str, Any]] = []
    for rec in records:
        out.append(
            {
                "evidence_id": rec["evidence_id"],
                "subject": rec["subject"],
                "provider": rec["provider"],
                "digest": rec["digest"],
                "source_path": rec["source_path"],
            }
        )
    return out


def _build_outputs(
    root: Path,
    evidence: dict[str, Any],
    slices: list[dict[str, Any]],
) -> tuple[list[dict[str, Any]], list[dict[str, Any]], dict[str, Any], dict[str, Any]]:
    ev_bundle = _build_evidence_bundle(evidence)
    ev_bundle_text = _dump_json(ev_bundle)
    ev_hash = _sha256_bytes(ev_bundle_text.encode("utf-8"))

    obligations_summary: list[dict[str, Any]] = []
    active_reviewed: list[dict[str, Any]] = []
    inactive_reviewed: list[dict[str, Any]] = []
    bindings: list[dict[str, Any]] = []
    satisfied_list: list[dict[str, str]] = []
    open_list: list[dict[str, str]] = []
    counts = {s: 0 for s in ALLOWED_STATUSES}

    for sl in slices:
        for item in sl["obligations"]:
            oid = item["id"]
            status = item["status"]
            if status not in counts:
                raise ValueError(f"{oid}: invalid status {status!r}")
            counts[status] += 1

            obligations_summary.append(
                {
                    "id": oid,
                    "subject": item["subject"],
                    "claim": item["claim"],
                    "evidence_criteria": item["evidence_criteria"],
                    "status": status,
                }
            )
            entry = {"id": oid, "status": status}
            if status == "satisfied":
                satisfied_list.append(entry)
            else:
                open_list.append(entry)

            rev_raw = item["reviewed"]
            loc = rev_raw["target"]["location"]
            if not (root / loc).is_file():
                raise FileNotFoundError(f"{oid}: target.location missing on disk: {loc}")

            rev_obj = {"obligation_id": oid, **rev_raw}
            if rev_obj.get("disposition") == "active":
                active_reviewed.append(rev_obj)
            else:
                inactive_reviewed.append(rev_obj)

            raw_bind = item.get("binding")
            if raw_bind is not None:
                mod_path = raw_bind["owner"]["module_path"]
                owner_sha = _sha256_file(root / mod_path)
                bind_obj = {
                    "obligation_id": oid,
                    "owner": {
                        "module_path": mod_path,
                        "symbol": raw_bind["owner"]["symbol"],
                        "owner_sha256": owner_sha,
                    },
                    "parser_type": raw_bind.get("parser_type"),
                    "original_cases": raw_bind["original_cases"],
                    "fixtures": raw_bind["fixtures"],
                    "verifier": raw_bind.get("verifier"),
                }
                bindings.append(bind_obj)

    meta = evidence["metadata"]
    manifest_summary = {
        "status": meta["status"],
        "updated_at": meta["updated_at"],
        "baseline_commit": meta["baseline_commit"],
        "evidence_hash": ev_hash,
        "counts": {
            "total": len(obligations_summary),
            **counts,
            "evidence_records": len(ev_bundle),
        },
        "obligations": satisfied_list,
        "open_obligations": open_list,
    }
    obligation_ledger = {
        "evidence_bundle": evidence["rea_bundle"],
        "reviewed_obligations": active_reviewed + inactive_reviewed,
        "manifest": {
            "bindings": bindings,
            "contradictions": evidence.get("contradictions", []),
        },
    }
    return ev_bundle, obligations_summary, manifest_summary, obligation_ledger


def _validate_ledger_schema(root: Path, ledger: dict[str, Any]) -> list[str]:
    errors: list[str] = []
    if "$schema" in ledger:
        errors.append("Top-level '$schema' is forbidden in REA 6.9.0 schema.")
    if set(ledger.keys()) != {"evidence_bundle", "reviewed_obligations", "manifest"}:
        errors.append(f"Unexpected top-level keys: {sorted(ledger.keys())}")
        return errors

    bundle = ledger["evidence_bundle"]
    if not isinstance(bundle, dict) or set(bundle.keys()) != _BUNDLE_KEYS:
        errors.append("evidence_bundle must contain exact strictObject keys.")
        return errors
    records = bundle.get("records", [])
    if not isinstance(records, list) or not records:
        errors.append("evidence_bundle.records must be non-empty.")
    retained: set[str] = set()
    for idx, rec in enumerate(records):
        ev_id = rec.get("evidence_id", "")
        if not _EV_ID_RE.match(str(ev_id)):
            errors.append(f"evidence_bundle.records[{idx}].evidence_id invalid: {ev_id!r}")
        else:
            retained.add(ev_id)

    reviewed = ledger["reviewed_obligations"]
    if not isinstance(reviewed, list) or not reviewed:
        errors.append("reviewed_obligations must be non-empty.")
        return errors
    rev_map: dict[str, dict[str, Any]] = {}
    for idx, ob in enumerate(reviewed):
        oid = ob.get("obligation_id", f"idx[{idx}]")
        if set(ob.keys()) != _REVIEWED_KEYS:
            errors.append(f"{oid}: reviewed_obligations keys mismatch.")
        if ob.get("disposition") not in {"active", "out-of-scope"}:
            errors.append(f"{oid}: disposition must be 'active' or 'out-of-scope'.")
        if ob.get("disposition") == "active" and ob.get("required") is True:
            for k in ("residual_unknown_ids", "unavailable_authority", "required_next_evidence"):
                if ob.get(k):
                    errors.append(f"{oid}: active required obligation has non-empty {k}.")
        for ev_id in ob.get("review_evidence_ids", []):
            if ev_id not in retained:
                errors.append(f"{oid}: missing review evidence {ev_id!r}.")
        rev_map[oid] = ob

    manifest = ledger["manifest"]
    if set(manifest.keys()) != {"bindings", "contradictions"}:
        errors.append("manifest must contain exact keys {'bindings', 'contradictions'}.")
        return errors
    if manifest["contradictions"]:
        errors.append("manifest.contradictions must be empty.")
    bound_ids: set[str] = set()
    for b in manifest["bindings"]:
        oid = b.get("obligation_id", "")
        if set(b.keys()) != _BINDING_KEYS:
            errors.append(f"binding[{oid}]: strictObject key mismatch.")
        if oid not in rev_map:
            errors.append(f"binding[{oid}]: unknown obligation_id.")
        bound_ids.add(oid)
        owner = b.get("owner", {})
        mod_path = owner.get("module_path", "")
        sha = owner.get("owner_sha256", "")
        if not _SHA256_RE.match(sha):
            errors.append(f"binding[{oid}]: invalid owner_sha256.")
        elif not (root / mod_path).is_file() or _sha256_file(root / mod_path) != sha:
            errors.append(f"binding[{oid}]: owner_sha256 mismatch for {mod_path}.")
        ver = b.get("verifier")
        ob = rev_map.get(oid)
        if ob and ob.get("disposition") == "active" and ob.get("required") is True:
            if ob.get("requires_parser_type") and b.get("parser_type") is None:
                errors.append(f"{oid}: requires non-null parser_type.")
            if not ver or ver.get("status") != "pass":
                errors.append(f"{oid}: active obligation verifier must pass.")

    for oid, ob in rev_map.items():
        if ob.get("disposition") == "active" and ob.get("required") is True and oid not in bound_ids:
            errors.append(f"{oid}: missing binding in manifest.bindings.")
    return errors


def _protect_code_spans(text: str) -> str:
    def _repl(match: re.Match[str]) -> str:
        span = match.group(0)
        return span.replace(" ", "\x00") if len(span) <= 88 else span

    return re.sub(r"`[^`]+`", _repl, text)


def _wrap_bullet(prefix: str, body: str, width: int = 116) -> list[str]:
    clean = " ".join(body.split())
    protected = _protect_code_spans(clean)
    lead = len(prefix) - len(prefix.lstrip())
    lines = textwrap.wrap(
        protected,
        width=width,
        initial_indent=prefix,
        subsequent_indent=" " * (lead + 2),
        break_long_words=False,
        break_on_hyphens=False,
    )
    if not lines:
        return [prefix.rstrip()]
    return [line.replace("\x00", " ") for line in lines]


def _render_markdown(
    evidence: dict[str, Any],
    slices: list[dict[str, Any]],
    manifest: dict[str, Any],
    ledger: dict[str, Any],
) -> str:
    bind_map = {b["obligation_id"]: b for b in ledger["manifest"]["bindings"]}
    meta = evidence["metadata"]
    counts = manifest["counts"]

    lines: list[str] = [
        "# Cleanroom Obligation Ledger: Project Immortal",
        "<!-- SPDX-License-Identifier: AGPL-3.0 -->",
        "<!-- Copyright (c) 2026 Arafat Zahan (@kuasha420) -->",
        "<!-- Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL) -->",
        "<!-- Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework) -->",
        "<!-- Auto-generated by scripts/ci/generate_ledger.py from .agents/ledger/shards. -->",
        "",
        "## Overview",
        "",
        f"- **Verification Status**: `{meta['status']}` (`{meta['updated_at']}`)",
        f"- **Baseline Commit**: `{meta['baseline_commit']}`",
        f"- **Evidence Bundle SHA-256**: `{manifest['evidence_hash']}`",
        (
            f"- **Counts**: `total={counts['total']}` | `satisfied={counts['satisfied']}` | "
            f"`partial={counts['partial']}` | `in_progress={counts['in_progress']}` | "
            f"`planned={counts['planned']}` | `archived={counts['archived']}`"
        ),
        "",
        "---",
        "",
        "## 1. Immutable Evidence Registry",
        "",
    ]

    all_ev = list(evidence["evidence_records"]) + list(evidence.get("doc_evidence_extras", []))
    for rec in all_ev:
        eid = rec["evidence_id"]
        lines.append(f"### `{eid}`")
        lines.append("")
        lines.extend(_wrap_bullet("- **Subject**: ", rec["subject"]))
        lines.extend(_wrap_bullet("- **Source**: ", f"`{rec['source_path']}`"))
        lines.extend(_wrap_bullet("- **SHA-256 / Observed**: ", f"`{rec['digest']}`"))
        if rec.get("size_bytes") is not None:
            lines.extend(_wrap_bullet("- **Size (Bytes)**: ", f"`{rec['size_bytes']}`"))
        auth = rec.get("doc_authority") or rec.get("provider", "verified")
        lines.extend(_wrap_bullet("- **Authority**: ", str(auth)))
        lines.append("")

    lines.extend(["---", "", "## 2. Sharded Obligations & Reconstruction Claims", ""])

    for idx, sl in enumerate(slices, 1):
        lines.append(f"### 2.{idx} {sl['title']} (`slices/{sl['slice']}.json`)")
        lines.append("")
        for item in sl["obligations"]:
            oid = item["id"]
            rev = item["reviewed"]
            title_line = f"#### `{oid}` - {rev['title']}"
            if len(title_line) <= MAX_MD_LINE_LEN:
                lines.append(title_line)
            else:
                lines.append(f"#### `{oid}`")
            lines.append("")
            lines.extend(
                _wrap_bullet(
                    "- **Status**: ",
                    f"`{item['status']}` | **Disposition**: `{rev['disposition']}` | "
                    f"**Layer**: `{rev['application_layer']}` | **Family**: `{rev['family']}`",
                )
            )
            lines.extend(_wrap_bullet("- **Target**: ", f"`{rev['target']['location']}`"))
            if oid in bind_map:
                b = bind_map[oid]
                own = b["owner"]
                lines.extend(
                    _wrap_bullet(
                        "- **Owner**: ",
                        f"`{own['symbol']}` in `{own['module_path']}`",
                    )
                )
                lines.extend(_wrap_bullet("- **Owner SHA-256**: ", f"`{own['owner_sha256']}`"))
                if b.get("verifier"):
                    ver = b["verifier"]
                    lines.extend(
                        _wrap_bullet(
                            "- **Verifier**: ",
                            f"`{ver['command']}` (`{ver['status']}`, `{ver['authority']}`)",
                        )
                    )
            lines.extend(_wrap_bullet("- **Claim**: ", item["claim"]))
            lines.extend(_wrap_bullet("- **Evidence Criteria**: ", item["evidence_criteria"]))
            for claim_doc in item.get("doc_claims", []):
                lines.extend(_wrap_bullet("- **Record**: ", claim_doc["heading"]))
                for fk, fv in claim_doc.get("fields", {}).items():
                    if fk == "Status":
                        continue
                    lines.extend(_wrap_bullet(f"  - **{fk}**: ", fv))
            lines.append("")

    lines.extend(["---", "", "## 3. Residual Unknowns Ledger", ""])
    for unk in evidence.get("doc_unknowns", []):
        lines.append(f"### `{unk['unknown_id']}`")
        lines.append("")
        lines.extend(_wrap_bullet("- **Description**: ", unk["description"]))
        lines.extend(_wrap_bullet("- **Impact**: ", unk["impact"]))
        lines.extend(_wrap_bullet("- **Required Authority**: ", unk["required_authority"]))
        lines.extend(_wrap_bullet("- **Resolution Criteria**: ", unk["resolution_criteria"]))
        lines.append("")

    rendered = "\n".join(lines).rstrip() + "\n"
    for lineno, line in enumerate(rendered.splitlines(), 1):
        if len(line) > MAX_MD_LINE_LEN:
            raise ValueError(
                f"CLEANROOM_LEDGER.md line {lineno} exceeds {MAX_MD_LINE_LEN} chars "
                f"({len(line)}): {line}"
            )
    return rendered


def _check_host_leaks(rendered_files: dict[Path, str]) -> None:
    for path, content in rendered_files.items():
        for lineno, line in enumerate(content.splitlines(), 1):
            for pat in _FORBIDDEN_HOST_PATHS:
                if pat in line:
                    raise ValueError(f"Host path leak ({pat}) in {path}:{lineno}")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate and check sharded cleanroom ledger files.")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--check", action="store_true", help="Exit non-zero if generated files are stale.")
    args = parser.parse_args(argv)

    root = args.root.resolve()
    ledger_dir = root / ".agents" / "ledger"
    try:
        evidence, slices = _load_shards(ledger_dir)
        ev_bundle, obs_summary, manifest_summary, ob_ledger = _build_outputs(root, evidence, slices)
        schema_errors = _validate_ledger_schema(root, ob_ledger)
        if schema_errors:
            for err in schema_errors:
                print(f"ERROR: {err}", file=sys.stderr)
            return 1
        md_text = _render_markdown(evidence, slices, manifest_summary, ob_ledger)
        outputs = {
            ledger_dir / "evidence_bundle.json": _dump_json(ev_bundle),
            ledger_dir / "obligations.json": _dump_json(obs_summary),
            ledger_dir / "manifest.json": _dump_json(manifest_summary),
            ledger_dir / "obligation_ledger.json": _dump_json(ob_ledger),
            root / "docs" / "specs" / "CLEANROOM_LEDGER.md": md_text,
        }
        _check_host_leaks(outputs)
    except (OSError, ValueError, KeyError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if args.check:
        stale = [
            str(p.relative_to(root))
            for p, expected in outputs.items()
            if not p.is_file() or p.read_text(encoding="utf-8") != expected
        ]
        if stale:
            print(f"OUT OF SYNC: {', '.join(stale)}", file=sys.stderr)
            print("Run: python3 scripts/ci/generate_ledger.py", file=sys.stderr)
            return 1
        print(
            f"OK: {len(outputs)} ledger artifacts verified against {len(slices)} shards "
            f"({manifest_summary['counts']['total']} obligations)."
        )
        return 0

    for path, content in outputs.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
    print(
        f"Generated {len(outputs)} ledger artifacts from {len(slices)} shards "
        f"({manifest_summary['counts']['total']} obligations)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
