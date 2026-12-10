// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::collections::BTreeSet;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

use lizhisim::{
    Action, Agent, AgentFuture, AgentRegistry, Agents4, Dapai, DecisionBatch, DecisionReplies,
    FourPlayer, RecordSink, Seat, Settings, StopHandle, TileKind, run_normal_4p,
};

struct DiscardRecordSink;

impl<R> RecordSink<R> for DiscardRecordSink {
    fn write(&mut self, _record: R) -> AgentFuture<()> {
        Box::pin(std::future::ready(Ok(())))
    }
}

struct RiverProbe {
    selected: Option<(u64, Seat<FourPlayer>, TileKind)>,
    observed: Sender<(TileKind, Option<TileKind>)>,
}

impl Agent<FourPlayer> for RiverProbe {
    fn decide(
        &mut self,
        batch: DecisionBatch<FourPlayer>,
    ) -> AgentFuture<DecisionReplies<FourPlayer>> {
        if let Some((game_id, dealer, expected)) = self.selected {
            let request = batch.first().expect("expected a follow-up decision");
            assert_eq!(request.context.game_id, game_id);
            let actual = request.observation().river(dealer).first().copied();
            self.observed.send((expected, actual)).unwrap();
            return Box::pin(std::future::pending());
        }

        let [request] = batch.as_slice() else {
            panic!("only the initial dealer can act before the first discard");
        };
        assert_eq!(request.context.seat_index(), 0);
        // Choose the last discard so always applying the first candidate is detectable.
        let (action, tile) = request
            .legal_actions()
            .iter()
            .rev()
            .find_map(|action| match action {
                Action::Dapai(Dapai::Moqie(tile) | Dapai::Shouqie(tile)) => Some((action, *tile)),
                _ => None,
            })
            .expect("dealer must have a legal discard");
        self.selected = Some((request.context.game_id, request.context.seat(), tile));
        Box::pin(std::future::ready(Ok(vec![request.reply(action.clone())])))
    }
}

#[test]
fn next_decision_observes_the_selected_tile_in_the_dealers_river() {
    let (observed, receiver) = channel();
    let stop = StopHandle::new();
    let runner_stop = stop.clone();
    let run = thread::spawn(move || {
        let mut probe = RiverProbe {
            selected: None,
            observed,
        };
        let mut registry = AgentRegistry::new();
        let handle = registry.register(&mut probe);
        run_normal_4p(
            Settings::new(),
            &mut registry,
            Agents4::Independent([handle; 4]),
            &mut DiscardRecordSink,
            runner_stop,
        )
    });

    let observation = receiver.recv_timeout(Duration::from_secs(5));
    stop.request();
    let outcome = run.join().expect("run panicked");
    let (expected, actual) = observation.expect("no decision observed after the first discard");
    assert_eq!(actual, Some(expected));
    assert!(outcome.is_ok() || outcome.unwrap_err().is_user_stop());
}

struct OpeningProbe(Sender<DecisionBatch<FourPlayer>>);

impl Agent<FourPlayer> for OpeningProbe {
    fn decide(
        &mut self,
        batch: DecisionBatch<FourPlayer>,
    ) -> AgentFuture<DecisionReplies<FourPlayer>> {
        self.0.send(batch).unwrap();
        Box::pin(std::future::pending())
    }
}

#[test]
fn opening_discards_match_the_dealers_dealt_hand() {
    let (sender, receiver) = channel();
    let stop = StopHandle::new();
    let runner_stop = stop.clone();
    let run = thread::spawn(move || {
        let mut agent = OpeningProbe(sender);
        let mut registry = AgentRegistry::new();
        let handle = registry.register(&mut agent);
        run_normal_4p(
            Settings::new(),
            &mut registry,
            Agents4::Independent([handle; 4]),
            &mut DiscardRecordSink,
            runner_stop,
        )
    });

    let first = receiver.recv_timeout(Duration::from_secs(5));
    stop.request();
    let outcome = run.join().expect("run panicked");
    assert!(outcome.is_ok() || outcome.unwrap_err().is_user_stop());

    let batch = first.expect("no opening decision");
    let [request] = batch.as_slice() else {
        panic!("expected only the dealer's opening request");
    };
    assert_eq!(request.context.seat_index(), 0);
    let observation = request.observation();
    assert_eq!(observation.hand().len(), 14);
    for index in 0..4 {
        assert!(
            observation
                .river(Seat::from_index(index).unwrap())
                .is_empty()
        );
    }

    let expected: BTreeSet<_> = observation.hand().iter().copied().collect();
    let mut offered = BTreeSet::new();
    for action in request.legal_actions() {
        match action {
            Action::Dapai(Dapai::Shouqie(tile)) => {
                assert!(offered.insert(*tile), "duplicate opening discard: {tile:?}");
            }
            Action::Dapai(Dapai::Moqie(tile)) => panic!("draw discard before first draw: {tile:?}"),
            _ => {}
        }
    }
    assert_eq!(offered, expected);
}
