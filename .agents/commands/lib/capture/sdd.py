# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Service Discovery (.sdd) cryptographic hashing and idempotent mode switching.
"""

import hashlib
from pathlib import Path
import shutil
from typing import Any, Dict, Optional, Union

from lib.env import resolve_paladins_install

DEFAULT_SDD_DIR = resolve_paladins_install() / "ChaosGame" / "ServiceDiscovery"


def get_default_sdd_dir() -> Path:
    """Dynamically resolves ChaosGame/ServiceDiscovery under Paladins install."""
    return resolve_paladins_install() / "ChaosGame" / "ServiceDiscovery"


def calculate_sha256(filepath: Union[str, Path]) -> str:
    """Computes the SHA-256 hex digest of a file in streaming chunks."""
    path = Path(filepath)
    if not path.is_file():
        raise FileNotFoundError(f"File not found for SHA-256 calculation: {path}")
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def inspect_sdd_status(sdd_dir: Optional[Union[str, Path]] = None) -> Dict[str, Any]:
    """
    Inspects the Service Discovery directory to determine the active mode.
    Returns details on target (402.sdd), retail original (.orig), and immortal backup (.immortal).
    """
    base = Path(sdd_dir) if sdd_dir else get_default_sdd_dir()
    target = base / "8.1.5839.0-PC-402.sdd"
    orig = base / "8.1.5839.0-PC-402.sdd.orig"
    immortal = base / "8.1.5839.0-PC-402.sdd.immortal"

    target_sha = calculate_sha256(target) if target.is_file() else None
    orig_sha = calculate_sha256(orig) if orig.is_file() else None
    immortal_sha = calculate_sha256(immortal) if immortal.is_file() else None

    if not target.is_file():
        current_mode = "missing"
    elif orig_sha and target_sha == orig_sha:
        current_mode = "retail"
    elif immortal_sha and target_sha == immortal_sha:
        current_mode = "immortal"
    else:
        current_mode = "custom"

    return {
        "sdd_dir": str(base),
        "target_path": str(target),
        "target_exists": target.is_file(),
        "target_sha256": target_sha,
        "orig_path": str(orig),
        "orig_exists": orig.is_file(),
        "orig_sha256": orig_sha,
        "immortal_path": str(immortal),
        "immortal_exists": immortal.is_file(),
        "immortal_sha256": immortal_sha,
        "current_mode": current_mode,
    }


def prep_sdd(sdd_dir: Optional[Union[str, Path]] = None) -> Dict[str, Any]:
    """
    Idempotently configures Service Discovery for retail capture:
    1. Asserts .sdd.orig exists.
    2. If .immortal does NOT exist and sha256(402.sdd) != sha256(.orig), backup 402.sdd -> .immortal.
       NEVER clobbers an existing .immortal backup with .orig!
    3. Copies .orig -> 402.sdd if hashes differ.
    """
    base = Path(sdd_dir) if sdd_dir else get_default_sdd_dir()
    orig = base / "8.1.5839.0-PC-402.sdd.orig"
    if not orig.is_file():
        raise FileNotFoundError(f"Retail original SDD missing: {orig}")

    orig_sha = calculate_sha256(orig)
    target = base / "8.1.5839.0-PC-402.sdd"
    immortal = base / "8.1.5839.0-PC-402.sdd.immortal"

    target_sha = calculate_sha256(target) if target.is_file() else None

    immortal_created = False
    if not immortal.is_file() and target.is_file() and target_sha != orig_sha:
        shutil.copy2(target, immortal)
        immortal_created = True

    if target_sha == orig_sha:
        previous_mode = "retail"
    elif (immortal.is_file() and target_sha == calculate_sha256(immortal)) or immortal_created:
        previous_mode = "immortal"
    elif target.is_file():
        previous_mode = "custom"
    else:
        previous_mode = "missing"

    if target_sha != orig_sha:
        shutil.copy2(orig, target)

    return {
        "status": "ok",
        "previous_mode": previous_mode,
        "current_mode": "retail",
        "immortal_created": immortal_created,
        "target_sha256": calculate_sha256(target),
    }


def restore_sdd(
    target_mode: str = "auto",
    pre_capture_mode: Optional[str] = None,
    sdd_dir: Optional[Union[str, Path]] = None,
) -> str:
    """
    Restores Service Discovery .sdd to the requested mode (or previously recorded mode).
    Mode resolution:
    - If explicit 'immortal' or 'retail', use that.
    - If 'auto': prefer pre_capture_mode if specified; else if .immortal exists restore to immortal; else retail.
    Safe to execute repeatedly.
    """
    base = Path(sdd_dir) if sdd_dir else get_default_sdd_dir()
    target = base / "8.1.5839.0-PC-402.sdd"
    orig = base / "8.1.5839.0-PC-402.sdd.orig"
    immortal = base / "8.1.5839.0-PC-402.sdd.immortal"

    mode = target_mode.lower()
    if mode == "auto":
        if pre_capture_mode in ("immortal", "retail"):
            mode = pre_capture_mode
        elif immortal.is_file():
            mode = "immortal"
        else:
            mode = "retail"

    if mode == "immortal":
        if immortal.is_file():
            shutil.copy2(immortal, target)
            return "immortal"
        elif orig.is_file():
            shutil.copy2(orig, target)
            return "retail"
    elif mode == "retail":
        if orig.is_file():
            shutil.copy2(orig, target)
            return "retail"

    return mode
