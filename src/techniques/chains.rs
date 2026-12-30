//! Only the graph of candidate relationships is searched. Each vertex is
//! an oriented strong pair, each edge a same-digit exclusion between peers.

use super::units;
use crate::{Board, Cell, ChainLimit, Step, StrongLink, Technique};

fn strong_pairs(board: &Board, kind: Technique) -> Vec<StrongLink> {
    let mut pairs = Vec::new();
    if kind == Technique::XChain {
        for unit in units() {
            for digit in board.missing(unit).iter() {
                if board.position_mask(unit, digit).count_ones() != 2 {
                    continue;
                }
                let mut cells = board.positions(unit, digit);
                let (a, b) = (cells.next().unwrap(), cells.next().unwrap());
                // A block and a line may justify the same pair. Keep the first.
                if pairs
                    .iter()
                    .any(|link: &StrongLink| link.ends() == [(a, digit), (b, digit)])
                {
                    continue;
                }
                for cells in [[a, b], [b, a]] {
                    pairs.push(StrongLink::Unit { unit, cells, digit });
                }
            }
        }
    } else {
        for cell in Cell::all() {
            let set = board.candidates(cell);
            if set.len() == 2 {
                let mut digits = set.iter();
                let (a, b) = (digits.next().unwrap(), digits.next().unwrap());
                for digits in [[a, b], [b, a]] {
                    pairs.push(StrongLink::Cell { cell, digits });
                }
            }
        }
        pairs.sort_by_key(|link| link.ends()[0].1);
    }
    pairs
}

struct Graph {
    pairs: Vec<StrongLink>,
    next: Vec<Vec<usize>>,
}

impl Graph {
    fn new(pairs: Vec<StrongLink>) -> Self {
        let next = pairs
            .iter()
            .map(|link| {
                let (exit, digit) = link.ends()[1];
                pairs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, other)| {
                        let (entry, d) = other.ends()[0];
                        (d == digit && exit.sees(entry)).then_some(i)
                    })
                    .collect()
            })
            .collect();
        Self { pairs, next }
    }

    // For a given start, which targets could be reached from each pair in
    // exactly k more hops? Allow repeats here to cheaply rule out dead ends
    // even in dense graphs. Only the simple paths checked below are proofs.
    fn reachable(&self, board: &Board, start: StrongLink, size: usize) -> Vec<Vec<u128>> {
        let (first, digit) = start.ends()[0];
        let candidates: Vec<_> = first
            .peers()
            .filter(|&c| board.candidates(c).contains(digit))
            .collect();
        let ends: Vec<_> = self
            .pairs
            .iter()
            .map(|pair| {
                let (last, d) = pair.ends()[1];
                if d != digit || first == last {
                    return 0;
                }
                candidates
                    .iter()
                    .filter(|&&c| c.sees(last))
                    .fold(0u128, |mask, c| mask | 1 << c.index())
            })
            .collect();
        let mut reachable = vec![ends];
        for k in 1..size {
            let previous = &reachable[k - 1];
            reachable.push(
                self.next
                    .iter()
                    .map(|neighbors| neighbors.iter().fold(0, |mask, &j| mask | previous[j]))
                    .collect(),
            );
        }
        reachable
    }

    fn path(
        &self,
        i: usize,
        reachable: &[Vec<u128>],
        used: u128,
        links: &mut Vec<StrongLink>,
    ) -> Option<u128> {
        let pair = self.pairs[i];
        let [(a, _), (b, _)] = pair.ends();
        let cells = (1u128 << a.index()) | (1u128 << b.index());
        let (ends, shorter) = reachable.split_last()?;
        let targets = ends[i] & !(used | cells);
        if cells & used != 0 || targets == 0 {
            return None;
        }
        links.push(pair);
        if shorter.is_empty() {
            return Some(targets);
        }
        for &j in &self.next[i] {
            if let Some(result) = self.path(j, shorter, used | cells, links) {
                return Some(result);
            }
        }
        links.pop();
        None
    }
}

pub(super) fn find(board: &Board, kind: Technique, limit: ChainLimit) -> Option<Step> {
    let min = if kind == Technique::XChain {
        ChainLimit::MIN
    } else {
        ChainLimit::XY_MIN
    };
    if limit.length() < min {
        return None;
    }
    let graph = Graph::new(strong_pairs(board, kind));
    let mut best = None;
    let mut max_pairs = limit.length().div_ceil(2);
    let min_pairs = min.div_ceil(2);
    // Keep the first proof at a given length, only looking for shorter ones
    // from subsequent starts. The graph's iteration order breaks ties.
    for (i, &start) in graph.pairs.iter().enumerate() {
        let reachable = graph.reachable(board, start, max_pairs);
        for size in min_pairs..=max_pairs {
            let mut links = Vec::with_capacity(size);
            let Some(mask) = graph.path(i, &reachable[..size], 0, &mut links) else {
                continue;
            };
            let targets = Cell::all()
                .filter(|c| mask & (1 << c.index()) != 0)
                .collect();
            let digit = start.ends()[0].1;
            best = Some(if kind == Technique::XChain {
                Step::XChain {
                    digit,
                    links,
                    targets,
                }
            } else {
                Step::XYChain {
                    digit,
                    links,
                    targets,
                }
            });
            if size == min_pairs {
                return best;
            }
            max_pairs = size - 1;
            break;
        }
    }
    best
}
