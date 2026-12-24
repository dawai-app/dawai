//! The same in the engine alone, block by block, with a compressor on every track. #625.
#![allow(dead_code)]
use engine::*;
use kit::describe::find;
use std::time::Instant;
#[path = "/tmp/speed_pub.rs"]
mod speed;

/// With a limiter between the level of track 100 and its out.
fn with_a_limiter() -> Plan {
    let mut plan = speed::large();
    let first = 1_000;
    let limiter = plan::Node::new(NodeId(100_000), find("limiter").unwrap());
    plan.tracks[100].nodes.push(limiter);
    let (level, out) = (NodeId(first + 4), NodeId(first + 5));
    let cable = plan.cables.iter_mut().find(|c| c.from == level && c.to == out);
    cable.unwrap().to = NodeId(100_000);
    plan.cables.push(Cable {
        id: CableId(1_000_000),
        from: NodeId(100_000),
        to: out,
        into: Goes::Sound,
    });
    plan
}

fn takes(change: Option<Plan>) -> Result<[f64; 4], String> {
    let start = Start::at(time::Ticks(0));
    let (mut player, mut remote) = Player::new(Ready::new(speed::large(), 48_000)?, start)?;
    player.fill(&mut vec![[0.0; 2]; 48_000]);
    if let Some(plan) = change {
        remote.change(plan, When::Now, &[])?;
    }
    let mut sound = [[0.0; 2]; 32];
    let mut each = vec![];
    for _ in 0..48_000 * 5 / 2 / 32 {
        let began = Instant::now();
        player.fill(&mut sound);
        each.push(began.elapsed().as_secs_f64() * 1e3);
    }
    remote.tidy();
    each.sort_by(f64::total_cmp);
    let mean = each.iter().sum::<f64>() / each.len() as f64;
    Ok([mean, each[each.len() / 2], each[each.len() * 99 / 100], each[each.len() - 1]])
}

fn main() -> Result<(), String> {
    for _ in 0..3 {
        let all = [
            ("nothing changes", None),
            ("the same plan again", Some(speed::large())),
            ("a limiter comes", Some(with_a_limiter())),
        ];
        for (what, change) in all {
            let [mean, middle, slow, slowest] = takes(change)?;
            println!(
                "The engine, 200 tracks, {what}: a block takes {mean:.3} ms on average, {middle:.3} in the middle, {slow:.3} for the \
                 slowest of a hundred, {slowest:.3} at worst. It lasts 0.667 ms."
            );
        }
    }
    Ok(())
}
