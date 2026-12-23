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
    let mut late = vec![0; knots.len()];
    for &node in order {
        let reaches = knots[node].from.iter().map(|&f| late[f] + knots[f].delays);
        late[node] = reaches.max().unwrap_or(0);
    }
    late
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
