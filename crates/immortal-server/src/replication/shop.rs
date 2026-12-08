// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! In-match item shop (`ServerPurchaseItem` / `ServerRequestAddTempItem`) backed by `immortal_entities::items`.

use super::writers::prop_item;
use super::{
    ActorReplicationSchemas, ReplicationSession, PLAYABLE_PAWN_CHANNEL_INDEX, PRI_CHANNEL_INDEX,
};
use anyhow::Result;
use immortal_core::ItemId;
use immortal_entities::item_by_id;
use immortal_net::{ActorBunch, ActorBunchCodec, Bunch, NetValue};

impl ReplicationSession {
    pub(crate) fn handle_purchase_item(
        &mut self,
        table_id: i32,
        item_id: i32,
        count: i32,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let catalog_spec = u32::try_from(item_id)
            .ok()
            .and_then(|id| item_by_id(ItemId(id)));
        if let Some(spec) = catalog_spec {
            return self.purchase_catalog_item(table_id, item_id, count, spec, schemas);
        }

        // Preserve legacy 250 * count deduction for unknown/synthetic item IDs.
        let cost = 250_i32.saturating_mul(count.max(1));
        if self.credits < cost {
            tracing::info!(
                "🛒 C->S ch=3 ServerPurchaseItem rejected (insufficient credits: have {}, need {})",
                self.credits,
                cost
            );
            return Ok(Vec::new());
        }
        self.credits -= cost;
        if self.purchased_items.len() < 32 {
            self.purchased_items.push((table_id, item_id, count));
        }
        tracing::info!(
            "🛒 C->S ch=3 ServerPurchaseItem table={} item={} count={} cost={} -> credits={}",
            table_id,
            item_id,
            count,
            cost,
            self.credits
        );
        Ok(vec![self.encode_pri_credits_bunch(schemas, &[])?])
    }

    fn purchase_catalog_item(
        &mut self,
        table_id: i32,
        item_id: i32,
        count: i32,
        spec: &'static immortal_entities::ItemSpec,
        schemas: &ActorReplicationSchemas,
    ) -> Result<Vec<Bunch>> {
        let cur_tier = self
            .active_loadout
            .items
            .iter()
            .find(|&&(id, _)| id == spec.id)
            .map_or(0, |&(_, t)| t);
        if cur_tier >= 3 {
            tracing::info!("🛒 Item {} ({}) already at max tier 3", spec.slug, item_id);
            return Ok(Vec::new());
        }
        let target_tier: u8 = if count > i32::from(cur_tier) && count <= 3 {
            count as u8
        } else if count == 1 {
            cur_tier + 1
        } else {
            tracing::info!(
                "🛒 Invalid tier/count {} for {} (current tier {})",
                count,
                spec.slug,
                cur_tier
            );
            return Ok(Vec::new());
        };

        let cost = spec.tier_costs[(target_tier - 1) as usize];
        if self.credits < cost {
            tracing::info!(
                "🛒 C->S ch=3 {} T{} rejected (insufficient credits: have {}, need {})",
                spec.slug,
                target_tier,
                self.credits,
                cost
            );
            return Ok(Vec::new());
        }

        self.credits -= cost;
        if let Some(entry) = self
            .active_loadout
            .items
            .iter_mut()
            .find(|(id, _)| *id == spec.id)
        {
            entry.1 = target_tier;
        } else {
            self.active_loadout.items.push((spec.id, target_tier));
        }
        if self.purchased_items.len() < 32 {
            self.purchased_items
                .push((table_id, item_id, i32::from(target_tier)));
        }

        let old_max_hp = self.effective_kit.max_health;
        let old_speed = self.effective_kit.ground_speed;
        self.recompute_effective_kit();
        let hp_changed = (self.effective_kit.max_health - old_max_hp).abs() > 1e-3;
        let speed_changed = (self.effective_kit.ground_speed - old_speed).abs() > 1e-3;

        tracing::info!(
            "🛒 C->S ch=3 Purchased {} T{} (cost={} -> credits={}, max_hp={:.0}, speed={:.1})",
            spec.slug,
            target_tier,
            cost,
            self.credits,
            self.effective_kit.max_health,
            self.effective_kit.ground_speed
        );

        let pri_cache = &schemas.rep_info_player;
        let mut pri_extra = Vec::new();
        if hp_changed {
            pri_extra.push(prop_item(
                pri_cache,
                "r_nHealthMaximum",
                0,
                NetValue::Int(self.pawn.max_health.round() as i32),
            )?);
            pri_extra.push(prop_item(
                pri_cache,
                "r_nHealthCurrent",
                0,
                NetValue::Int(self.pawn.health.round() as i32),
            )?);
        }
        let mut replies = vec![self.encode_pri_credits_bunch(schemas, &pri_extra)?];

        if self.playable_pawn_mode && (hp_changed || speed_changed) {
            let pawn_cache = &schemas.pawn_fernando;
            let mut pawn_items = Vec::new();
            if hp_changed {
                pawn_items.push(prop_item(
                    pawn_cache,
                    "Health",
                    0,
                    NetValue::Int(self.pawn.health.round() as i32),
                )?);
                pawn_items.push(prop_item(
                    pawn_cache,
                    "r_fCachedMaxHealth",
                    0,
                    NetValue::Float(self.pawn.max_health),
                )?);
                pawn_items.push(prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    17,
                    NetValue::Float(self.pawn.max_health),
                )?);
                pawn_items.push(prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    19,
                    NetValue::Float(self.pawn.health),
                )?);
            }
            if speed_changed {
                pawn_items.push(prop_item(
                    pawn_cache,
                    "GroundSpeed",
                    0,
                    NetValue::Float(self.current_ground_speed()),
                )?);
                pawn_items.push(prop_item(
                    pawn_cache,
                    "r_CurrentPropValues",
                    8,
                    NetValue::Float(self.effective_kit.ground_speed),
                )?);
            }
            let seq = self.next_playable_pawn_seq();
            replies.push(ActorBunchCodec::encode_to_bunch(
                PLAYABLE_PAWN_CHANNEL_INDEX,
                seq,
                true,
                pawn_cache,
                &ActorBunch {
                    open_header: None,
                    items: pawn_items,
                },
            )?);
        }

        Ok(replies)
    }

    fn encode_pri_credits_bunch(
        &mut self,
        schemas: &ActorReplicationSchemas,
        extra: &[immortal_net::ReplicatedItem],
    ) -> Result<Bunch> {
        let pri_cache = &schemas.rep_info_player;
        let seq = self.next_pri_seq();
        let mut items = vec![prop_item(
            pri_cache,
            "r_nCredits",
            0,
            NetValue::Int(self.credits),
        )?];
        items.extend(extra.iter().cloned());
        ActorBunchCodec::encode_to_bunch(
            PRI_CHANNEL_INDEX,
            seq,
            true,
            pri_cache,
            &ActorBunch {
                open_header: None,
                items,
            },
        )
        .map_err(Into::into)
    }
}
