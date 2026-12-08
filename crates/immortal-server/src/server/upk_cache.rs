// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Bounded process-level cache for UPK replication schemas and map world collision scenes,
//! keyed strictly by resolved `upk_dir` path (zero hardcoded local paths).

use crate::replication::ActorReplicationSchemas;
use crate::world::WorldCollisionScene;
use anyhow::Result;
use immortal_entities::MapSpec;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const MAX_CACHED_UPK_DIRS: usize = 8;

type SchemasCacheMap = Mutex<HashMap<PathBuf, Arc<ActorReplicationSchemas>>>;
type WorldCollisionCacheMap = Mutex<HashMap<(PathBuf, String), Arc<WorldCollisionScene>>>;

static SCHEMAS_CACHE: OnceLock<SchemasCacheMap> = OnceLock::new();
static COLLISION_CACHE: OnceLock<WorldCollisionCacheMap> = OnceLock::new();

/// Resolves and caches `ActorReplicationSchemas` keyed by `upk_dir` (or builds hermetic schemas).
pub(crate) fn resolve_schemas(upk_dir: Option<&Path>) -> Result<Arc<ActorReplicationSchemas>> {
    let Some(dir) = upk_dir else {
        return Ok(Arc::new(ActorReplicationSchemas::hermetic()));
    };
    let key = dir.to_path_buf();
    let cache = SCHEMAS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Ok(Arc::clone(hit));
        }
    }
    let loaded = Arc::new(ActorReplicationSchemas::from_upk_dir(dir)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_CACHED_UPK_DIRS {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&loaded));
    }
    Ok(loaded)
}

/// Resolves and caches `WorldCollisionScene` keyed by `(upk_dir, map.slug)`.
pub(crate) fn resolve_world_collision_for_map(
    upk_dir: Option<&Path>,
    map: &MapSpec,
) -> Result<Arc<WorldCollisionScene>> {
    let Some(dir) = upk_dir else {
        return Ok(Arc::new(WorldCollisionScene::hermetic()));
    };
    let key = (dir.to_path_buf(), map.slug.to_string());
    let cache = COLLISION_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(&key) {
            return Ok(Arc::clone(hit));
        }
    }
    let loaded = Arc::new(WorldCollisionScene::from_upk_dir_for_map(dir, map)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_CACHED_UPK_DIRS {
            guard.clear();
        }
        guard.insert(key, Arc::clone(&loaded));
    }
    Ok(loaded)
}
