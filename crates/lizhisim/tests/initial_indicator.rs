// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use lizhisim::{
    Agent, AgentFuture, AgentRegistry, DecisionBatch, DecisionReplies, FourPlayer, RunError, Seat,
    SequentialBipai, StopHandle, TileInventory, TileKind, run_round_4p,
};
use lizhisim_rules::RuleSet;

struct IndicatorProbe {
    stop: StopHandle,
    observed: Option<(Seat<FourPlayer>, Vec<TileKind>)>,
}

impl Agent<FourPlayer> for IndicatorProbe {
    fn decide(
        &mut self,
        batch: DecisionBatch<FourPlayer>,
    ) -> AgentFuture<DecisionReplies<FourPlayer>> {
        let [request] = batch.as_slice() else {
            panic!("expected one opening decision")
        };
        self.observed = Some((
            request.context.seat(),
            request.observation().baopai_indicators().to_vec(),
        ));
        self.stop.request();
        Box::pin(std::future::pending())
    }
}

fn opening_indicators(enable_baopai: bool) -> Vec<TileKind> {
    let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
    let inventory = TileInventory::new(counts).unwrap();
    let mut tiles: [TileKind; 136] = std::array::from_fn(|index| TileKind::BASE_KINDS[index / 4]);
    // Place M1 in the first indicator slot, fifth from the end of this wall.
    tiles.swap(0, 131);
    let wall = SequentialBipai::new(&tiles, &inventory).unwrap();
    let dealer = Seat::from_index(2).unwrap();
    let stop = StopHandle::new();
    let mut probe = IndicatorProbe {
        stop: stop.clone(),
        observed: None,
    };
    let mut registry = AgentRegistry::new();
    let handle = registry.register(&mut probe);
    let outcome = run_round_4p(
        &mut registry,
        [handle; 4],
        dealer,
        wall,
        &RuleSet::new(enable_baopai),
        stop,
    );
    assert!(matches!(outcome, Err(RunError::UserStop)), "{outcome:?}");
    let (seat, indicators) = probe.observed.expect("expected the first decision");
    assert_eq!(seat, dealer);
    indicators
}

#[test]
fn dealer_sees_initial_baopai_indicator_in_first_decision() {
    assert_eq!(opening_indicators(true), [TileKind::M1]);
}

#[test]
fn dealer_sees_no_indicators_when_baopai_is_disabled() {
    assert!(opening_indicators(false).is_empty());
}
