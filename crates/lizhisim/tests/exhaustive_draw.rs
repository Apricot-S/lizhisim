// SPDX-FileCopyrightText: 2026 Apricot S.
// SPDX-License-Identifier: MIT
// This file is part of https://github.com/Apricot-S/lizhisim

use std::future::ready;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

use lizhisim::{
    Action, Agent, AgentContext, AgentFuture, AgentRegistry, Agents4, DecisionBatch,
    DecisionReplies, FourPlayer, Observation, RecordSink, Seat, Settings, StopHandle,
    run_normal_4p,
};

struct DiscardRecordSink;

impl RecordSink<()> for DiscardRecordSink {
    fn write(&mut self, _record: ()) -> AgentFuture<()> {
        Box::pin(ready(Ok(())))
    }
}

struct DiscardOnlyAgent {
    round_ended: Sender<usize>,
}

impl Agent<FourPlayer> for DiscardOnlyAgent {
    fn decide(
        &mut self,
        batch: DecisionBatch<FourPlayer>,
    ) -> AgentFuture<DecisionReplies<FourPlayer>> {
        let replies = batch
            .iter()
            .map(|request| {
                let discard = request
                    .legal_actions()
                    .iter()
                    .find(|action| matches!(action, Action::Dapai(_)))
                    .expect("the active player must have a legal discard");
                request.reply(discard.clone())
            })
            .collect();
        Box::pin(ready(Ok(replies)))
    }

    fn end_round(
        &mut self,
        _context: AgentContext<FourPlayer>,
        obs: Observation<FourPlayer>,
    ) -> AgentFuture<()> {
        let discards = (0..4)
            .map(|index| obs.river(Seat::from_index(index).unwrap()).len())
            .sum();
        let _ = self.round_ended.send(discards);
        Box::pin(ready(Ok(())))
    }
}

#[test]
fn ends_the_round_after_the_last_live_wall_tile_is_discarded() {
    let (round_ended, receiver) = channel();
    let stop = StopHandle::new();
    let runner_stop = stop.clone();
    let run = thread::spawn(move || {
        let mut agent = DiscardOnlyAgent { round_ended };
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

    let discards = receiver.recv_timeout(Duration::from_secs(5));
    stop.request();
    let outcome = run.join().expect("run panicked");
    // Four 13-tile hands and a 14-tile dead wall leave 70 discards,
    // including the dealer's opening discard.
    assert_eq!(
        discards.unwrap_or_else(|error| panic!("no end_round: {error}; run returned {outcome:?}")),
        70
    );
}
