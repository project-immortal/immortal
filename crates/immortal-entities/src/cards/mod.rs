// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Champion card deck primitives and starter deck stubs (`DeckId(16379)`).

use immortal_core::{CardId, ChampionId, DeckId};
use serde::{Deserialize, Serialize};

/// Ranked card slot inside a champion loadout deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardRank {
    pub card_id: CardId,
    pub rank: u8,
}

/// Static or player-selected champion card deck (`m_CardDeck`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CardDeck {
    pub deck_id: DeckId,
    pub champion_id: ChampionId,
    pub name: &'static str,
    pub slots: &'static [CardRank],
    /// `true` until `m_CardDeck` wire capture completes (`OBL-PROP-001`).
    pub is_placeholder: bool,
}

/// Fernando starter deck (`DeckId(16379)` from `MCTS_INVENTORY_TEMPLATE.md` / `G2_SERVER_PROTOCOL.md`).
/// Individual card slots remain empty pending `OBL-PROP-001` `m_CardDeck` wire capture.
pub const FERNANDO_STARTER_DECK: CardDeck = CardDeck {
    deck_id: DeckId::FERNANDO_STARTER,
    champion_id: ChampionId::FERNANDO,
    name: "Fernando Starter Deck",
    slots: &[],
    is_placeholder: true,
};
