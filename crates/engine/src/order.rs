//! Which node runs first, and how late each one's sound is.
//!
//! A node is as late as the latest thing that reaches it: sound, trigger or control. Everything else that reaches it
//! waits. So whatever meets there belongs to the same moment.

/// One node as seen from here: where its cables come from, and how many samples late it makes its sound.
pub(crate) struct Knot {
    pub from: Vec<usize>,
    pub delays: usize,
}

/// The nodes in an order where each comes after everything it needs. Without a cable that says otherwise, they stay as
/// they were given, so a track's stay together. If they go round in a loop there's no such order: then it's the loop,
/// from the node it starts at back to that node.
pub(crate) fn order(knots: &[Knot]) -> Result<Vec<usize>, Vec<usize>> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        Not,
        OnTheWay,
        Done,
    }
    let mut seen = vec![Seen::Not; knots.len()];
    let mut order = Vec::with_capacity(knots.len());
    // Each node being looked at, and how many of its cables have been followed back. Not by calling itself, because a
    // long chain could then use up the stack.
    let mut way: Vec<(usize, usize)> = vec![];
    for start in 0..knots.len() {
        if seen[start] == Seen::Not {
            seen[start] = Seen::OnTheWay;
            way.push((start, 0));
        }
        while let Some((node, followed)) = way.last_mut() {
            let node = *node;
            let Some(&from) = knots[node].from.get(*followed) else {
                seen[node] = Seen::Done;
                order.push(node);
                way.pop();
                continue;
            };
            *followed += 1;
            match seen[from] {
                Seen::Done => {}
                Seen::Not => {
                    seen[from] = Seen::OnTheWay;
                    way.push((from, 0));
                }
                Seen::OnTheWay => {
                    // The way goes against the cables, so turn it round to follow the sound.
                    let round = way.iter().skip_while(|(node, _)| *node != from);
                    let mut round: Vec<_> = round.map(|(node, _)| *node).collect();
                    round.push(from);
                    round.reverse();
                    return Err(round);
                }
            }
        }
    }
    Ok(order)
}

/// How many samples late each node runs. What it gives is later still if it delays the sound itself.
pub(crate) fn lateness(knots: &[Knot], order: &[usize]) -> Vec<usize> {
    at_least(knots, order, &[])
}

/// The same, where each of these late ones isn't earlier than that.
fn at_least(knots: &[Knot], order: &[usize], least: &[(usize, usize)]) -> Vec<usize> {
    let mut late = vec![0; knots.len()];
    for &(node, by) in least {
        late[node] = by;
    }
    for &node in order {
        let reaches = knots[node].from.iter().map(|&f| late[f] + knots[f].delays);
        late[node] = reaches.max().unwrap_or(0).max(late[node]);
    }
    late
}

/// The same where sound goes round. `back` are the cables that the knots leave out, each into the Delay it goes round through.
/// That Delay runs as late as the latest thing that comes into its way round from elsewhere. If it ran sooner, what goes
/// round would have to wait for that each time, and couldn't be as short as the Delay.
pub(crate) fn lateness_round(
    knots: &[Knot],
    order: &[usize],
    back: &[(usize, usize)],
) -> Vec<usize> {
    if back.is_empty() {
        return lateness(knots, order);
    }
    let mut before: Vec<Vec<usize>> = knots.iter().map(|knot| knot.from.clone()).collect();
    for &(from, to) in back {
        before[to].push(from);
    }
    let mut after = vec![vec![]; knots.len()];
    for (to, all) in before.iter().enumerate() {
        all.iter().for_each(|&from| after[from].push(to));
    }
    let mut delays: Vec<usize> = back.iter().map(|&(_, to)| to).collect();
    delays.sort_unstable();
    delays.dedup();
    // What comes into each one's way round from elsewhere.
    let comes: Vec<(usize, Vec<usize>)> = delays
        .into_iter()
        .map(|delay| {
            let [leads, led] = [&before, &after].map(|next| reached(next, delay));
            let is_on = |node: usize| leads[node] && led[node];
            let on = (0..knots.len()).filter(|&node| is_on(node));
            let from = on.flat_map(|node| &knots[node].from).copied();
            (delay, from.filter(|&from| !is_on(from)).collect())
        })
        .collect();
    // One way round can lead to another. No way round makes what comes into it later, so this ends.
    let mut least: Vec<(usize, usize)> = comes.iter().map(|(delay, _)| (*delay, 0)).collect();
    loop {
        let late = at_least(knots, order, &least);
        let mut is_new = false;
        for ((_, from), (_, least)) in comes.iter().zip(&mut least) {
            let latest = from.iter().map(|&from| late[from] + knots[from].delays);
            let latest = latest.max().unwrap_or(0);
            is_new |= latest > *least;
            *least = latest.max(*least);
        }
        if !is_new {
            return late;
        }
    }
}

/// Everything that's got to from here, and this one itself.
fn reached(next: &[Vec<usize>], start: usize) -> Vec<bool> {
    let mut all = vec![false; next.len()];
    let mut left = vec![start];
    while let Some(node) = left.pop() {
        if !std::mem::replace(&mut all[node], true) {
            left.extend(&next[node]);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knots(from: &[(&[usize], usize)]) -> Vec<Knot> {
        let knot = |&(from, delays): &(&[usize], usize)| Knot {
            from: from.to_vec(),
            delays,
        };
        from.iter().map(knot).collect()
    }

    #[test]
    fn everything_comes_after_what_it_needs_and_otherwise_stays_put() {
        let knots = knots(&[(&[3], 0), (&[0], 0), (&[], 0), (&[], 0), (&[1, 2, 3], 0)]);
        assert_eq!(order(&knots), Ok(vec![3, 0, 1, 2, 4]));
    }

    #[test]
    fn a_loop_is_told_in_the_order_the_sound_goes() {
        // 0 > 1 > 2 > 3 > 1, and 4 hangs off it.
        let knots = knots(&[(&[], 0), (&[0, 3], 0), (&[1], 0), (&[2], 0), (&[3], 0)]);
        assert_eq!(order(&knots), Err(vec![1, 2, 3, 1]));
    }

    #[test]
    fn a_delay_waits_for_what_comes_into_its_way_round_and_not_for_what_is_on_it() {
        // 0 (late by 5) > 1 > 2, a Delay > 3 (late by 7) > 1. And 2 > 4 > 5, another Delay > 4, where 6 (late by 20) comes in.
        let knots = knots(&[
            (&[], 5),
            (&[0, 3], 0),
            (&[], 0),
            (&[2], 7),
            (&[2, 5, 6], 0),
            (&[], 0),
            (&[], 20),
        ]);
        let order = order(&knots).unwrap();
        let late = lateness_round(&knots, &order, &[(1, 2), (4, 5)]);
        assert_eq!(late, [0, 12, 5, 5, 20, 20, 0]);
        assert_eq!(
            lateness_round(&knots, &order, &[]),
            lateness(&knots, &order)
        );
    }

    #[test]
    fn a_very_long_chain_is_fine() {
        let long = 200_000;
        let knot = |i: usize| Knot {
            from: if i + 1 < long { vec![i + 1] } else { vec![] },
            delays: 1,
        };
        let knots: Vec<_> = (0..long).map(knot).collect();
        let order = order(&knots).unwrap();
        assert_eq!(order[0], long - 1);
        assert_eq!(lateness(&knots, &order)[0], long - 1);
    }

    #[test]
    fn a_node_is_as_late_as_the_latest_thing_that_reaches_it() {
        // 0 delays by 10 and goes to 1, which delays by 5. 2 is on time, and all three meet at 3.
        let knots = knots(&[(&[], 10), (&[0], 5), (&[], 0), (&[0, 1, 2], 0)]);
        let order = order(&knots).unwrap();
        assert_eq!(lateness(&knots, &order), [0, 10, 0, 15]);
    }
}
