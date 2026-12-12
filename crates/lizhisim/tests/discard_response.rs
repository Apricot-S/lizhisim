// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::future::{pending, ready};

use lizhisim::{
    Action, Agent, AgentFuture, AgentRegistry, Dapai, DecisionBatch, DecisionReplies, FourPlayer,
    RunError, Seat, SequentialBipai, StopHandle, TileInventory, TileKind, run_round_4p,
};

struct ResponseProbe {
    response: Action<FourPlayer>,
    stop: StopHandle,
    decisions: usize,
    next_discard: Option<(Seat<FourPlayer>, Vec<Action<FourPlayer>>)>,
}

impl Agent<FourPlayer> for ResponseProbe {
    fn decide(
        &mut self,
        batch: DecisionBatch<FourPlayer>,
    ) -> AgentFuture<DecisionReplies<FourPlayer>> {
        let [request] = batch.as_slice() else {
            panic!("expected one decision request");
        };
        self.decisions += 1;
        let action = match self.decisions {
            1 => {
                assert_eq!(request.context.seat_index(), 0);
                Action::Dapai(Dapai::Shouqie(TileKind::Z1))
            }
            2 => {
                assert_eq!(request.context.seat_index(), 2, "expected the pon response");
                assert!(request.legal_actions().contains(&Action::Pass));
                assert!(
                    request.legal_actions().contains(&Action::Peng(
                        lizhisim::Peng::new(
                            Seat::from_index(0).unwrap(),
                            TileKind::Z1,
                            [TileKind::Z1; 2]
                        )
                        .unwrap()
                    ))
                );
                self.response.clone()
            }
            3 => {
                self.next_discard =
                    Some((request.context.seat(), request.legal_actions().to_vec()));
                self.stop.request();
                return Box::pin(pending());
            }
            _ => panic!("unexpected extra decision"),
        };
        assert!(request.legal_actions().contains(&action));
        Box::pin(ready(Ok(vec![request.reply(action)])))
    }
}

fn next_discard_after(
    response: Action<FourPlayer>,
) -> (Seat<FourPlayer>, Vec<Action<FourPlayer>>, TileKind) {
    let counts = TileKind::ALL.map(|kind| if kind.is_hong_baopai() { 0 } else { 4 });
    let inventory = TileInventory::new(counts).unwrap();
    let mut tiles: [TileKind; 136] = std::array::from_fn(|index| TileKind::BASE_KINDS[index / 4]);
    // The first deal batch gives two Z1 each to seats 0 and 2.
    for (position, source) in [0, 2, 8, 9].into_iter().zip(108..112) {
        tiles.swap(position, source);
    }
    let bipai = SequentialBipai::new(&tiles, &inventory).unwrap();
    let stop = StopHandle::new();
    let mut probe = ResponseProbe {
        response,
        stop: stop.clone(),
        decisions: 0,
        next_discard: None,
    };
    let outcome = {
        let mut registry = AgentRegistry::new();
        let handle = registry.register(&mut probe);
        let zhuangjia = Seat::from_index(0).unwrap();
        run_round_4p(
            &mut registry,
            [handle; 4],
            zhuangjia,
            bipai,
            &lizhisim_rules::RuleSet::new(true),
            stop,
        )
    };
    assert!(matches!(outcome, Err(RunError::UserStop)), "{outcome:?}");
    let (seat, actions) = probe
        .next_discard
        .expect("expected a discard after the response");
    (seat, actions, tiles[53])
}

#[test]
fn pass_allows_the_next_seat_to_draw() {
    let (seat, actions, next_tile) = next_discard_after(Action::Pass);

    assert_eq!(seat.index(), 1);
    assert!(actions.contains(&Action::Dapai(Dapai::Moqie(next_tile))));
}

#[test]
fn pon_gives_the_responding_seat_a_discard_without_drawing() {
    let (seat, actions, _) = next_discard_after(Action::Peng(
        lizhisim::Peng::new(
            Seat::from_index(0).unwrap(),
            TileKind::Z1,
            [TileKind::Z1; 2],
        )
        .unwrap(),
    ));

    assert_eq!(seat.index(), 2);
    assert!(!actions.is_empty());
    assert!(
        actions
            .iter()
            .all(|action| matches!(action, Action::Dapai(Dapai::Shouqie(_))))
    );
}
