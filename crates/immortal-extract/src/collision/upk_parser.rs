// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! UE3 `UBrushComponent`, `URB_BodySetup`, and `FKAggregateGeom` UPK property deserializers.

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{Cursor, Read, Seek};

use crate::error::ExtractError;
use crate::index::PackageIndex;
use crate::name::NameTable;
use crate::package::UpkPackage;
use crate::property::{
    find_property, read_object_properties, read_object_properties_with_flags, FPropertyTag,
    PropertyValue, StructValue,
};

use super::types::{
    AggregateGeometry, BoxElem, CollisionExport, ConvexHull, SphereElem, SphylElem,
    WorldCollisionExport, IDENTITY_MATRIX,
};

fn read_vec3_array(raw: &[u8], count: u32) -> Result<Vec<[f32; 3]>, ExtractError> {
    let needed = (count as usize) * 12;
    if raw.len() < needed {
        return Err(ExtractError::BufferOverflow {
            required: needed,
            available: raw.len(),
        });
    }
    let mut c = Cursor::new(raw);
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        out.push([
            c.read_f32::<LittleEndian>()?,
            c.read_f32::<LittleEndian>()?,
            c.read_f32::<LittleEndian>()?,
        ]);
    }
    Ok(out)
}

fn read_fplane_array_raw(raw: &[u8], count: u32) -> Result<Vec<[f32; 4]>, ExtractError> {
    let needed = (count as usize) * 16;
    if raw.len() < needed {
        return Err(ExtractError::BufferOverflow {
            required: needed,
            available: raw.len(),
        });
    }
    let mut c = Cursor::new(raw);
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        out.push([
            c.read_f32::<LittleEndian>()?,
            c.read_f32::<LittleEndian>()?,
            c.read_f32::<LittleEndian>()?,
            c.read_f32::<LittleEndian>()?,
        ]);
    }
    Ok(out)
}

fn compute_aabb_from_vertices(vertices: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    if vertices.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for i in 0..3 {
            min[i] = min[i].min(v[i]);
            max[i] = max[i].max(v[i]);
        }
    }
    (min, max)
}

fn parse_convex_elem(tags: &[FPropertyTag]) -> Result<ConvexHull, ExtractError> {
    let mut vertices = Vec::new();
    let mut permuted_planes = Vec::new();
    let mut edge_directions = Vec::new();
    let mut face_normals = Vec::new();
    let mut plane_equations = Vec::new();
    let mut elem_box: Option<([f32; 3], [f32; 3])> = None;

    for tag in tags {
        match tag.name.to_ascii_lowercase().as_str() {
            "vertexdata" => {
                if let PropertyValue::Array {
                    count,
                    raw_elements,
                } = &tag.value
                {
                    vertices = read_vec3_array(raw_elements, *count)?;
                }
            }
            "permutedvertexdata" => {
                if let PropertyValue::Array {
                    count,
                    raw_elements,
                } = &tag.value
                {
                    permuted_planes = read_fplane_array_raw(raw_elements, *count)?;
                }
            }
            "edgedirections" => {
                if let PropertyValue::Array {
                    count,
                    raw_elements,
                } = &tag.value
                {
                    edge_directions = read_vec3_array(raw_elements, *count)?;
                }
            }
            "facenormaldirections" => {
                if let PropertyValue::Array {
                    count,
                    raw_elements,
                } = &tag.value
                {
                    face_normals = read_vec3_array(raw_elements, *count)?;
                }
            }
            "faceplanedata" => {
                if let PropertyValue::Array {
                    count,
                    raw_elements,
                } = &tag.value
                {
                    // In Paladins UE3 v893, FacePlaneData stores FPlane as (W, X, Y, Z)
                    // representing X*x + Y*y + Z*z - W <= 0. Convert to [A, B, C, D] = [X, Y, Z, -W].
                    let raw_planes = read_fplane_array_raw(raw_elements, *count)?;
                    plane_equations = raw_planes
                        .into_iter()
                        .map(|[w, x, y, z]| [x, y, z, -w])
                        .collect();
                }
            }
            "elembox" => {
                if let PropertyValue::Struct {
                    data: StructValue::Box { min, max, is_valid },
                    ..
                } = &tag.value
                {
                    if *is_valid {
                        elem_box = Some((*min, *max));
                    }
                }
            }
            _ => {}
        }
    }

    let (aabb_min, aabb_max) = elem_box.unwrap_or_else(|| compute_aabb_from_vertices(&vertices));

    Ok(ConvexHull {
        vertices,
        permuted_planes,
        edge_directions,
        face_normals,
        plane_equations,
        aabb_min,
        aabb_max,
    })
}

fn extract_matrix_and_flags(tags: &[FPropertyTag]) -> ([[f32; 4]; 4], bool, bool) {
    let mut transform = IDENTITY_MATRIX;
    let mut no_rb_collision = false;
    let mut per_poly_shape = false;

    for tag in tags {
        match tag.name.to_ascii_lowercase().as_str() {
            "tm" => {
                if let PropertyValue::Struct {
                    data: StructValue::Matrix(m),
                    ..
                } = &tag.value
                {
                    transform = *m;
                }
            }
            "bnorbcollision" => {
                if let PropertyValue::Bool(b) = tag.value {
                    no_rb_collision = b;
                }
            }
            "bperpolyshape" => {
                if let PropertyValue::Bool(b) = tag.value {
                    per_poly_shape = b;
                }
            }
            _ => {}
        }
    }

    (transform, no_rb_collision, per_poly_shape)
}

fn parse_box_elem(tags: &[FPropertyTag]) -> BoxElem {
    let (transform, no_rb_collision, per_poly_shape) = extract_matrix_and_flags(tags);
    let mut x = 0.0;
    let mut y = 0.0;
    let mut z = 0.0;
    for tag in tags {
        if let PropertyValue::Float(v) = tag.value {
            match tag.name.to_ascii_lowercase().as_str() {
                "x" => x = v,
                "y" => y = v,
                "z" => z = v,
                _ => {}
            }
        }
    }
    BoxElem {
        transform,
        x,
        y,
        z,
        no_rb_collision,
        per_poly_shape,
    }
}

fn parse_sphere_elem(tags: &[FPropertyTag]) -> SphereElem {
    let (transform, no_rb_collision, per_poly_shape) = extract_matrix_and_flags(tags);
    let radius = tags
        .iter()
        .find_map(|t| match (&t.value, t.name.to_ascii_lowercase().as_str()) {
            (PropertyValue::Float(v), "radius") => Some(*v),
            _ => None,
        })
        .unwrap_or(0.0);
    SphereElem {
        transform,
        radius,
        no_rb_collision,
        per_poly_shape,
    }
}

fn parse_sphyl_elem(tags: &[FPropertyTag]) -> SphylElem {
    let (transform, no_rb_collision, per_poly_shape) = extract_matrix_and_flags(tags);
    let mut radius = 0.0;
    let mut length = 0.0;
    for tag in tags {
        if let PropertyValue::Float(v) = tag.value {
            match tag.name.to_ascii_lowercase().as_str() {
                "radius" => radius = v,
                "length" => length = v,
                _ => {}
            }
        }
    }
    SphylElem {
        transform,
        radius,
        length,
        no_rb_collision,
        per_poly_shape,
    }
}

/// Parses an `AggregateGeometry` from the tagged properties of a `KAggregateGeom` struct.
pub fn parse_aggregate_geom(
    agg_tags: &[FPropertyTag],
    name_table: &NameTable,
) -> Result<AggregateGeometry, ExtractError> {
    let mut geom = AggregateGeometry::default();

    for tag in agg_tags {
        match tag.name.to_ascii_lowercase().as_str() {
            "convexelems" => {
                for elem_tags in tag.parse_struct_array(name_table)? {
                    geom.convex_hulls.push(parse_convex_elem(&elem_tags)?);
                }
            }
            "boxelems" => {
                for elem_tags in tag.parse_struct_array(name_table)? {
                    geom.boxes.push(parse_box_elem(&elem_tags));
                }
            }
            "sphereelems" => {
                for elem_tags in tag.parse_struct_array(name_table)? {
                    geom.spheres.push(parse_sphere_elem(&elem_tags));
                }
            }
            "sphylelems" => {
                for elem_tags in tag.parse_struct_array(name_table)? {
                    geom.sphyls.push(parse_sphyl_elem(&elem_tags));
                }
            }
            _ => {}
        }
    }

    Ok(geom)
}

fn extract_from_object_tags(
    tags: &[FPropertyTag],
    prop_name: &str,
    name_table: &NameTable,
) -> Result<AggregateGeometry, ExtractError> {
    let Some(prop) = find_property(tags, prop_name) else {
        return Ok(AggregateGeometry::default());
    };
    let Some(agg_tags) = prop.as_tagged_struct() else {
        return Err(ExtractError::InvalidCollision {
            reason: format!("Property '{prop_name}' is not a tagged KAggregateGeom struct"),
        });
    };
    parse_aggregate_geom(agg_tags, name_table)
}

/// Extracts `AggregateGeometry` from a serialized `UBrushComponent` export (`BrushAggGeom`).
pub fn extract_brush_component_collision(
    raw_export: &[u8],
    name_table: &NameTable,
) -> Result<AggregateGeometry, ExtractError> {
    let (_, tags, _) = read_object_properties(raw_export, name_table, true)?;
    extract_from_object_tags(&tags, "BrushAggGeom", name_table)
}

/// Extracts `AggregateGeometry` from a serialized `URB_BodySetup` export (`AggGeom`).
pub fn extract_body_setup_collision(
    raw_export: &[u8],
    name_table: &NameTable,
) -> Result<AggregateGeometry, ExtractError> {
    let (_, tags, _) = read_object_properties(raw_export, name_table, false)?;
    extract_from_object_tags(&tags, "AggGeom", name_table)
}

/// Extracts all `BrushComponent` and `RB_BodySetup` collision geometries from a UPK package.
pub fn extract_package_collision<R: Read + Seek>(
    package: &mut UpkPackage<R>,
) -> Result<Vec<CollisionExport>, ExtractError> {
    let (name_table, import_table, export_table) = package.read_tables()?;
    let mut results = Vec::new();

    for (idx, exp) in export_table.entries().iter().enumerate() {
        let Some(class_name) = exp.resolve_class_name(&name_table, &import_table, &export_table)
        else {
            continue;
        };

        let lower = class_name.to_ascii_lowercase();
        if lower != "brushcomponent" && lower != "rb_bodysetup" {
            continue;
        }

        let raw = package.read_export_data(exp)?;
        let geometry = if lower == "brushcomponent" {
            extract_brush_component_collision(&raw, &name_table)?
        } else {
            extract_body_setup_collision(&raw, &name_table)?
        };

        let object_name = exp
            .resolve_object_name(&name_table)
            .unwrap_or_else(|| format!("Export_{idx}"));
        let full_path = package.resolve_full_path(
            &name_table,
            &import_table,
            &export_table,
            PackageIndex::from_export_index(idx),
        );

        results.push(CollisionExport {
            export_index: idx,
            class_name,
            object_name,
            full_path,
            geometry,
        });
    }

    Ok(results)
}

/// Extracts all `BrushComponent` collision geometries from a UPK package translated into
/// world space by their outer actor's `Location`, along with `m_bCanBaseOn`.
pub fn extract_world_collision<R: Read + Seek>(
    package: &mut UpkPackage<R>,
) -> Result<Vec<WorldCollisionExport>, ExtractError> {
    let (name_table, import_table, export_table) = package.read_tables()?;
    let mut results = Vec::new();

    for (idx, exp) in export_table.entries().iter().enumerate() {
        let Some(class_name) = exp.resolve_class_name(&name_table, &import_table, &export_table)
        else {
            continue;
        };

        if !class_name.eq_ignore_ascii_case("brushcomponent") {
            continue;
        }

        let mut world_location = [0.0f32; 3];
        let mut m_b_can_base_on = true;
        if let Some(outer_idx) = exp.outer_index.to_export_index() {
            if let Some(outer_exp) = export_table.entries().get(outer_idx) {
                if let Ok(outer_raw) = package.read_export_data(outer_exp) {
                    if let Ok((_, outer_tags, _)) = read_object_properties_with_flags(
                        &outer_raw,
                        &name_table,
                        false,
                        outer_exp.object_flags,
                    ) {
                        if let Some(PropertyValue::Struct {
                            data: StructValue::Vector(loc),
                            ..
                        }) = find_property(&outer_tags, "Location").map(|t| &t.value)
                        {
                            world_location = *loc;
                        }
                        if let Some(PropertyValue::Bool(b)) =
                            find_property(&outer_tags, "m_bCanBaseOn").map(|t| &t.value)
                        {
                            m_b_can_base_on = *b;
                        }
                    }
                }
            }
        }

        let raw = package.read_export_data(exp)?;
        let local_geom = extract_brush_component_collision(&raw, &name_table)?;
        let geometry = local_geom.translated(world_location);

        let object_name = exp
            .resolve_object_name(&name_table)
            .unwrap_or_else(|| format!("Export_{idx}"));
        let full_path = package.resolve_full_path(
            &name_table,
            &import_table,
            &export_table,
            PackageIndex::from_export_index(idx),
        );

        results.push(WorldCollisionExport {
            export: CollisionExport {
                export_index: idx,
                class_name,
                object_name,
                full_path,
                geometry,
            },
            world_location,
            m_b_can_base_on,
        });
    }

    Ok(results)
}
