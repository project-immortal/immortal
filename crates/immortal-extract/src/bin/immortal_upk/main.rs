// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Reusable cleanroom Unreal Engine 3 `.upk` inspection CLI (`immortal-upk`).
//!
//! Built directly on `immortal_extract` (`UpkPackage`, `NetCacheRegistry`,
//! `read_object_properties`, `PackageSummary`) with zero external CLI dependencies.

mod cli;
mod commands;
mod reports;

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use cli::{parse_args, usage, CliAction};
use commands::execute_command;

fn run_cli(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> ExitCode {
    match parse_args(args) {
        Ok(CliAction::Help) => {
            let _ = writeln!(out, "{}", usage());
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(cmd)) => match execute_command(&cmd, out) {
            Ok(()) => ExitCode::SUCCESS,
            Err(msg) => {
                let _ = writeln!(err, "Error: {msg}");
                ExitCode::FAILURE
            }
        },
        Err(msg) => {
            let _ = writeln!(err, "Error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out_lock = stdout.lock();
    let mut err_lock = stderr.lock();
    run_cli(&args, &mut out_lock, &mut err_lock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::{LittleEndian, WriteBytesExt};
    use immortal_extract::synthetic_upk::{
        write_fname, write_ufunction_bytes, write_uproperty_bytes, SyntheticUpkBuilder,
        TestFuncSpec, TestPropSpec,
    };
    use immortal_extract::{
        write_fstring, FName, ObjectExport, ObjectImport, PackageIndex, COMPRESS_LZO_XOR, CPF_NET,
        CPF_PARM, FUNC_NET, FUNC_NET_SERVER,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!(
                "immortal_upk_test_{prefix}_{}_{}",
                std::process::id(),
                id
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    fn export_entry(
        class_index: PackageIndex,
        super_index: PackageIndex,
        outer_index: PackageIndex,
        name_idx: i32,
        guid_byte: u8,
    ) -> ObjectExport {
        ObjectExport {
            class_index,
            super_index,
            outer_index,
            object_name: FName::new(name_idx, 0),
            archetype: PackageIndex::NULL,
            object_flags: 0x0007_0004,
            serial_size: 0,
            serial_offset: 0,
            export_flags: 0,
            generation_net_object_count: vec![],
            guid: [guid_byte; 16],
            package_flags: 0,
        }
    }

    fn build_synthetic_upk_file(dest: &Path) {
        let mut class_bytes = Vec::new();
        class_bytes.write_i32::<LittleEndian>(10).unwrap();
        PackageIndex::NULL.write(&mut class_bytes).unwrap();
        PackageIndex::from_import_index(1)
            .write(&mut class_bytes)
            .unwrap();
        PackageIndex::NULL.write(&mut class_bytes).unwrap();
        PackageIndex::from_export_index(1)
            .write(&mut class_bytes)
            .unwrap();

        let prop_bytes = write_uproperty_bytes(TestPropSpec {
            net_index: 11,
            none_idx: 0,
            next: PackageIndex::from_export_index(2).as_i32(),
            array_dim: 1,
            elem_flags: 0,
            property_flags: CPF_NET,
            category: FName::new(15, 0),
            rep_offset: Some(4),
            tail_indices: &[],
        });

        let func_bytes = write_ufunction_bytes(TestFuncSpec {
            net_index: 12,
            none_idx: 0,
            next: 0,
            super_field: 0,
            children: PackageIndex::from_export_index(3).as_i32(),
            bytecode: &[],
            function_flags: FUNC_NET | FUNC_NET_SERVER,
            rep_offset: Some(8),
            friendly_name: FName::new(12, 0),
        });

        let param_bytes = write_uproperty_bytes(TestPropSpec {
            net_index: 13,
            none_idx: 0,
            next: 0,
            array_dim: 1,
            elem_flags: 0,
            property_flags: CPF_PARM,
            category: FName::new(0, 0),
            rep_offset: None,
            tail_indices: &[],
        });

        let mut default_bytes = Vec::new();
        default_bytes.write_i32::<LittleEndian>(14).unwrap();
        write_fname(&mut default_bytes, 9);
        write_fname(&mut default_bytes, 4);
        default_bytes.write_u32::<LittleEndian>(4).unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.write_i32::<LittleEndian>(100).unwrap();

        write_fname(&mut default_bytes, 10);
        write_fname(&mut default_bytes, 5);
        default_bytes.write_u32::<LittleEndian>(4).unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.write_f32::<LittleEndian>(35.5).unwrap();

        let mut str_payload = Vec::new();
        write_fstring(&mut str_payload, "FlameLance", false).unwrap();
        write_fname(&mut default_bytes, 11);
        write_fname(&mut default_bytes, 6);
        default_bytes
            .write_u32::<LittleEndian>(str_payload.len() as u32)
            .unwrap();
        default_bytes.write_u32::<LittleEndian>(0).unwrap();
        default_bytes.extend_from_slice(&str_payload);
        write_fname(&mut default_bytes, 0);

        let mut builder = SyntheticUpkBuilder::new()
            .with_names(&[
                "None",
                "Core",
                "Class",
                "Object",
                "IntProperty",
                "FloatProperty",
                "StrProperty",
                "Function",
                "TestWeapon",
                "AmmoCount",
                "Damage",
                "Label",
                "ServerFire",
                "Charge",
                "Default__TestWeapon",
                "Weapon",
            ])
            .with_imports(vec![
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(2, 0),
                    outer_index: PackageIndex::NULL,
                    object_name: FName::new(1, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(2, 0),
                    outer_index: PackageIndex::from_import_index(0),
                    object_name: FName::new(3, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(2, 0),
                    outer_index: PackageIndex::from_import_index(0),
                    object_name: FName::new(4, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(2, 0),
                    outer_index: PackageIndex::from_import_index(0),
                    object_name: FName::new(5, 0),
                },
                ObjectImport {
                    class_package: FName::new(1, 0),
                    class_name: FName::new(2, 0),
                    outer_index: PackageIndex::from_import_index(0),
                    object_name: FName::new(7, 0),
                },
            ])
            .with_compression(COMPRESS_LZO_XOR)
            .with_guid([0xAB; 16])
            .with_net_object_count(20);

        let cls_idx = builder.add_export(
            export_entry(
                PackageIndex::NULL,
                PackageIndex::from_import_index(1),
                PackageIndex::NULL,
                8,
                0x11,
            ),
            class_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(2),
                PackageIndex::NULL,
                cls_idx,
                9,
                0x22,
            ),
            prop_bytes,
        );
        let fn_idx = builder.add_export(
            export_entry(
                PackageIndex::from_import_index(4),
                PackageIndex::NULL,
                cls_idx,
                12,
                0x33,
            ),
            func_bytes,
        );
        builder.add_export(
            export_entry(
                PackageIndex::from_import_index(3),
                PackageIndex::NULL,
                fn_idx,
                13,
                0x44,
            ),
            param_bytes,
        );
        builder.add_export(
            export_entry(cls_idx, PackageIndex::NULL, PackageIndex::NULL, 14, 0x55),
            default_bytes,
        );

        builder.write_to_file(dest);
    }

    #[test]
    fn test_synthetic_upk_subcommands_end_to_end() {
        let dir = TempDir::new("e2e");
        let pkg_path = dir.path().join("SyntheticGame.upk");
        build_synthetic_upk_file(&pkg_path);
        let pkg_str = pkg_path.to_str().unwrap();

        let mut out = Vec::new();
        let mut err = Vec::new();
        let rc = run_cli(&s(&["summary", pkg_str, "--json"]), &mut out, &mut err);
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let summary_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(summary_json["file_version"], 893);
        assert_eq!(summary_json["export_count"], 5);
        assert_eq!(summary_json["compression_codec"], "LZO+XOR(0x2A)");
        assert_eq!(summary_json["is_xor_compressed"], true);

        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&[
                "exports",
                pkg_str,
                "--filter",
                "TestWeapon",
                "--limit",
                "2",
                "--json",
            ]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let exports_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(exports_json["total_exports"], 5);
        assert_eq!(exports_json["matched_count"], 5);
        assert_eq!(exports_json["returned_count"], 2);
        assert_eq!(exports_json["truncated"], true);
        assert_eq!(exports_json["exports"][0]["index"], 1);
        assert_eq!(exports_json["exports"][0]["class_name"], "Class");

        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&[
                "props",
                pkg_str,
                "Default__TestWeapon",
                "--limit",
                "2",
                "--json",
            ]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let props_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(props_json["matched_exports"], 1);
        assert_eq!(props_json["exports"][0]["index"], 5);
        assert_eq!(props_json["exports"][0]["total_properties"], 3);
        assert_eq!(props_json["exports"][0]["returned_properties"], 2);
        assert_eq!(props_json["exports"][0]["truncated"], true);
        assert_eq!(
            props_json["exports"][0]["properties"][0]["name"],
            "AmmoCount"
        );
        assert_eq!(props_json["exports"][0]["properties"][0]["value"], "100");
        assert_eq!(props_json["exports"][0]["properties"][1]["name"], "Damage");
        assert_eq!(props_json["exports"][0]["properties"][1]["value"], "35.5");

        out.clear();
        err.clear();
        let rc = run_cli(&s(&["props", pkg_str, "5"]), &mut out, &mut err);
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let props_text = String::from_utf8(out.clone()).unwrap();
        assert!(props_text.contains("FlameLance"));

        out.clear();
        err.clear();
        let rc = run_cli(
            &s(&["netcache", pkg_str, "--class", "TestWeapon", "--json"]),
            &mut out,
            &mut err,
        );
        assert_eq!(
            rc,
            ExitCode::SUCCESS,
            "stderr: {}",
            String::from_utf8_lossy(&err)
        );
        let nc_json: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(nc_json["matched_classes"], 1);
        assert_eq!(nc_json["total_replicated_fields"], 2);
        assert_eq!(nc_json["returned_fields"], 2);
        assert_eq!(nc_json["classes"][0]["class_name"], "TestWeapon");
        assert_eq!(
            nc_json["classes"][0]["own_fields"][0]["field_name"],
            "AmmoCount"
        );
        assert_eq!(
            nc_json["classes"][0]["own_fields"][1]["field_name"],
            "ServerFire"
        );
    }

    #[test]
    fn test_error_propagation_on_missing_or_corrupt_files() {
        let dir = TempDir::new("errs");
        let missing = dir.path().join("does_not_exist.upk");
        let corrupt = dir.path().join("corrupt.upk");
        fs::write(&corrupt, b"NOT_A_VALID_UPK_MAGIC").unwrap();
        let valid = dir.path().join("valid.upk");
        build_synthetic_upk_file(&valid);

        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(
            run_cli(
                &s(&["summary", missing.to_str().unwrap()]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(!err.is_empty());

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["summary", corrupt.to_str().unwrap()]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("Invalid UPK magic"));

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["props", valid.to_str().unwrap(), "9999"]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("out of range"));

        err.clear();
        assert_eq!(
            run_cli(
                &s(&["props", valid.to_str().unwrap(), "NoSuchExport"]),
                &mut out,
                &mut err
            ),
            ExitCode::FAILURE
        );
        assert!(String::from_utf8_lossy(&err).contains("No export matching"));
    }
}
