# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Modular CLI handlers for the agyis capture extension command.
"""

from capture_cmd.steam_cli import cmd_steam_opts
from capture_cmd.workflow import (
    cmd_archive,
    cmd_prep,
    cmd_restore,
    cmd_run,
    cmd_selftest,
    cmd_status,
)

__all__ = [
    "cmd_archive",
    "cmd_prep",
    "cmd_restore",
    "cmd_run",
    "cmd_selftest",
    "cmd_status",
    "cmd_steam_opts",
]
