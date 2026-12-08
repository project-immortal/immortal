# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Arafat Zahan (@kuasha420)
# Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
# Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

"""
Modular capture library aggregating SDD, isolation, BPF, Steam VDF, log, and state helpers.
"""

from lib.capture.bpf import (
    DEFAULT_RETAIL_IP,
    QBIT_CONFIG_PATH,
    generate_bpf_filter,
    get_egress_interface,
    get_qbittorrent_ports,
    start_packet_capture,
    stop_packet_capture,
)
from lib.capture.isolation import (
    CT_MARK,
    NFLOG_GROUP,
    NFT_TABLE_NAME,
    SLICE_NAME,
    apply_nftables_rules,
    check_nftables_table_exists,
    generate_nftables_rules,
    generate_nftables_teardown,
    get_cgroup_paths,
    start_slice_holder,
    stop_slice_holder,
    teardown_nftables,
)
from lib.capture.logs import (
    analyze_launch_log,
    append_sha256sums,
    rotate_launch_log,
    summarize_conversations,
)
from lib.capture.sdd import (
    DEFAULT_SDD_DIR,
    calculate_sha256,
    get_default_sdd_dir,
    inspect_sdd_status,
    prep_sdd,
    restore_sdd,
)
from lib.capture.state import (
    CAPTURE_STATE_PATH,
    DEFAULT_CAP_DIR,
    STEAM_LAUNCH_BACKUP_PATH,
    clear_capture_state,
    get_default_cap_dir,
    get_steam_launch_backup_path,
    load_capture_state,
    quiesce_process,
    relaunch_process,
    save_capture_state,
)
from lib.capture.steam_vdf import (
    STEAM_CONFIG_GLOB,
    find_active_localconfig_vdf,
    is_steam_running,
    parse_steam_launch_options,
    unwrap_launch_options_from_slice,
    update_steam_launch_options,
    wrap_launch_options_with_slice,
)

__all__ = [
    "CAPTURE_STATE_PATH",
    "CT_MARK",
    "DEFAULT_CAP_DIR",
    "DEFAULT_RETAIL_IP",
    "DEFAULT_SDD_DIR",
    "NFLOG_GROUP",
    "NFT_TABLE_NAME",
    "QBIT_CONFIG_PATH",
    "SLICE_NAME",
    "STEAM_CONFIG_GLOB",
    "STEAM_LAUNCH_BACKUP_PATH",
    "analyze_launch_log",
    "append_sha256sums",
    "apply_nftables_rules",
    "calculate_sha256",
    "check_nftables_table_exists",
    "clear_capture_state",
    "find_active_localconfig_vdf",
    "generate_bpf_filter",
    "generate_nftables_rules",
    "generate_nftables_teardown",
    "get_cgroup_paths",
    "get_default_cap_dir",
    "get_default_sdd_dir",
    "get_egress_interface",
    "get_qbittorrent_ports",
    "get_steam_launch_backup_path",
    "inspect_sdd_status",
    "is_steam_running",
    "load_capture_state",
    "parse_steam_launch_options",
    "prep_sdd",
    "quiesce_process",
    "relaunch_process",
    "restore_sdd",
    "rotate_launch_log",
    "save_capture_state",
    "start_packet_capture",
    "start_slice_holder",
    "stop_packet_capture",
    "stop_slice_holder",
    "summarize_conversations",
    "teardown_nftables",
    "unwrap_launch_options_from_slice",
    "update_steam_launch_options",
    "wrap_launch_options_with_slice",
]
