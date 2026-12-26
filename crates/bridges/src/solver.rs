//! Solves the way a person would, easiest reasons first, and never guesses.
//!
//! For each way it keeps the fewest and most bridges there could be. The most
//! follows from the fewest: a way is out once a bridge crosses it, and can't take
//! more than either end still needs. So a finished island closes its other ways
//! without anyone having to mark them, and a group of finished islands that's
//! been cut off shows up as one that nothing can reach.
//!
//! Along with each limit is the set of islands whose numbers it follows from,
//! which is what a hint points at.

use crate::grid::{Grid, Set, NONE};

/// Easiest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Reason {
    /// An island needs these, whatever its other ways take.
    Needed = 0,
    /// A group has only one way left to the rest.
    Link = 1,
    /// An island can only be finished without these by cutting some islands off.
    Apart = 2,
    /// A bridge here, or the lack of one, would leave an island short or cut some off, by way of
    /// what it means for other islands.
    Chain = 3,
}

pub const REASONS: [Reason; 4] = [Reason::Needed, Reason::Link, Reason::Apart, Reason::Chain];

/// The most islands a `Chain` in a puzzle can go through. Any longer, and it's trial and error.
const LONGEST: usize = 5;

/// The hardest reason a puzzle needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// One island at a time.
    Easy = 0,
    /// Also keeping the islands connected.
    Medium = 1,
    /// Also islands that work together.
    Hard = 2,
}

pub const LEVELS: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

impl Level {
    pub fn from_u8(level: u8) -> Option<Self> {
        LEVELS.get(level as usize).copied()
    }
    fn hardest(self) -> Reason {
        match self {
            Level::Easy => Reason::Needed,
            Level::Medium => Reason::Apart,
            Level::Hard => Reason::Chain,
        }
    }
}

/// Ways that follow together, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Each way, and how many bridges it has at least, or `NONE`. Never both kinds.
    pub ways: Vec<(usize, u8)>,
    pub reason: Reason,
    /// The islands whose numbers it follows from. The one it's mostly about comes first.
    pub islands: Vec<usize>,
    /// The islands that would be cut off otherwise, if that's why.
    pub group: Set,
}

/// A number, and the islands it follows from.
type Limit = (u8, Set);

/// How a board stands: the fewest bridges on each way, and the most before going by numbers.
#[derive(Clone, Debug)]
struct View {
    low: Vec<Limit>,
    top: Vec<Limit>,
}

struct Fault {
    why: Set,
    /// The one that can't be finished, if it's just one.
    short: Option<usize>,
    group: Set,
}

pub struct Solver<'a> {
    grid: &'a Grid,
}

impl<'a> Solver<'a> {
    pub fn new(grid: &'a Grid) -> Self {
        Solver { grid }
    }

    fn all(&self) -> Set {
        (0..self.grid.islands.len()).collect()
    }

    fn view(&self, board: &[u8]) -> View {
        let limit = |n: u8| (n, Set::default());
        View {
            low: board.iter().map(|&b| limit(if b == NONE { 0 } else { b })).collect(),
            top: board.iter().map(|&b| limit(if b == NONE { 0 } else { 2 })).collect(),
        }
    }

    /// Whether anything's wrong here, going by every number, or once each island has the bridges it
    /// needs if it's to `follow` them. It's what `fault` and `follow` find without the reasons,
    /// which take far longer to work out, so there has to be something to find first.
    fn wrong(&self, low: &mut [u8], top: &[u8], follow: bool) -> bool {
        let Grid { islands, ways, at, .. } = self.grid;
        let mut most = vec![0; low.len()];
        loop {
            let left: Vec<i8> = (0..islands.len()).map(|i| islands[i].number as i8 - at[i].iter().map(|&k| low[k] as i8).sum::<i8>()).collect();
            if left.iter().any(|&n| n < 0) {
                return true;
            }
            for (k, way) in ways.iter().enumerate() {
                let [a, b] = way.ends;
                let crossed = way.crosses.iter().any(|&c| low[c] > 0);
                most[k] = if crossed { 0 } else { top[k].min(low[k] + left[a].min(left[b]) as u8) };
                if most[k] < low[k] {
                    return true;
                }
            }
            let mut found = false;
            for i in 0..islands.len() {
                let spare = at[i].iter().map(|&k| most[k] as i8).sum::<i8>() - islands[i].number as i8;
                if spare < 0 {
                    return true;
                }
                for &k in at[i].iter().filter(|_| follow) {
                    let need = most[k] as i8 - spare;
                    if need > low[k] as i8 {
                        low[k] = need as u8;
                        found = true;
                    }
                }
            }
            if !found {
                let mut beside = vec![Set::default(); islands.len()];
                for (way, _) in ways.iter().zip(&most).filter(|(_, n)| **n > 0) {
                    let [a, b] = way.ends;
                    beside[a] = beside[a] | Set::of(b);
                    beside[b] = beside[b] | Set::of(a);
                }
                let (mut group, mut new) = (Set::of(0), Set::of(0));
                while !new.is_empty() {
                    new = new.iter().fold(Set::default(), |all, i| all | beside[i]) - group;
                    group = group | new;
                }
                return group.len() < islands.len();
            }
        }
    }

    /// The most each way can take, going by the numbers of the islands in `known`.
    fn most(&self, v: &View, known: Set) -> Vec<Limit> {
        let way = |k: usize| {
            let mut best = v.top[k];
            let mut consider = |limit: Limit| {
                if (limit.0, limit.1.len()) < (best.0, best.1.len()) {
                    best = limit;
                }
            };
            for &c in &self.grid.ways[k].crosses {
                if v.low[c].0 > 0 {
                    consider((0, v.low[c].1));
                }
            }
            for i in self.grid.ways[k].ends.into_iter().filter(|&i| known.contains(i)) {
                let others = self.grid.at[i].iter().filter(|&&o| o != k).map(|&o| v.low[o]);
                let (used, why) = others.fold((0, Set::of(i)), |(n, why), low| (n + low.0, why | low.1));
                consider((self.grid.islands[i].number.saturating_sub(used).min(2), why));
            }
            best
        };
        (0..v.low.len()).map(way).collect()
    }

    /// What `most` rests on, at every way that touches this group from outside it.
    fn border(&self, most: &[Limit], group: Set, but: Option<usize>) -> Set {
        let leaves = |k: &usize| {
            let [a, b] = self.grid.ways[*k].ends;
            group.contains(a) != group.contains(b) && Some(*k) != but
        };
        (0..most.len()).filter(leaves).fold(Set::default(), |why, k| why | most[k].1)
    }

    /// The islands that can't be reached from the rest, if there are any. It's the smallest such
    /// group, and what that follows from.
    fn split(&self, most: &[Limit], but: Option<usize>) -> Option<Fault> {
        let groups = self.grid.groups(|k| most[k].0 > 0 && Some(k) != but);
        if groups.len() < 2 {
            return None;
        }
        let group = groups.into_iter().min_by_key(|g| g.len())?;
        Some(Fault { why: self.border(most, group, but), short: None, group })
    }

    /// What can't be right, if anything.
    fn fault(&self, v: &View, most: &[Limit], known: Set) -> Option<Fault> {
        let fault = |why: Set, short: Option<usize>| Fault { why, short, group: Set::default() };
        let short = known.iter().filter(|&i| self.grid.at[i].iter().map(|&k| most[k].0 as usize).sum::<usize>() < self.grid.number(i));
        let short = short.map(|i| fault(self.grid.at[i].iter().fold(Set::of(i), |why, &k| why | most[k].1), Some(i)));
        let over = (0..most.len()).filter(|&k| most[k].0 < v.low[k].0).map(|k| fault(most[k].1 | v.low[k].1, None));
        short.chain(over).min_by_key(|f| f.why.len()).or_else(|| self.split(most, None))
    }

    /// The bridges an island has to have, where that's more than it does.
    fn needs(&self, v: &View, most: &[Limit], i: usize) -> Vec<(usize, Limit)> {
        let at = &self.grid.at[i];
        let need = |&k: &usize| {
            let others = at.iter().filter(|&&o| o != k).map(|&o| most[o]);
            let (room, why) = others.fold((0, Set::of(i)), |(n, why), most| (n + most.0, why | most.1));
            let low = self.grid.islands[i].number.saturating_sub(room);
            (low > v.low[k].0).then_some((k, (low, why)))
        };
        at.iter().filter_map(need).collect()
    }

    /// Follow each island's number from here, up to where something can't be right.
    fn follow(&self, mut v: View, known: Set, longest: usize) -> Option<Fault> {
        loop {
            let most = self.most(&v, known);
            if let Some(fault) = self.fault(&v, &most, known) {
                return (fault.why.len() <= longest).then_some(fault);
            }
            let mut found: Vec<(usize, Limit)> = known.iter().flat_map(|i| self.needs(&v, &most, i)).collect();
            found.retain(|(_, (_, why))| why.len() <= longest);
            if found.is_empty() {
                return None;
            }
            // Where both ends need it, the simpler reason goes in last.
            found.sort_by_key(|&(_, (low, why))| (low, usize::MAX - why.len()));
            found.into_iter().for_each(|(k, low)| v.low[k] = low);
        }
    }

    /// Every way to finish an island that doesn't cut others off, as the fewest bridges each of
    /// its ways has in any of them.
    fn apart(&self, v: &View, most: &[Limit], known: Set, i: usize) -> Option<Step> {
        let at = &self.grid.at[i];
        if at.iter().all(|&k| v.low[k].0 >= most[k].0) {
            return None;
        }
        let picks = |code: usize| (0..at.len()).map(move |n| (code / 3usize.pow(n as u32) % 3) as u8);
        let fits = |code: &usize| {
            at.iter().zip(picks(*code)).all(|(&k, n)| (v.low[k].0..=most[k].0).contains(&n))
                && picks(*code).map(|n| n as usize).sum::<usize>() == self.grid.number(i)
        };
        let ways_to: Vec<usize> = (0..3usize.pow(at.len() as u32)).filter(fits).collect();
        // Without the reasons first.
        let (low, top): (Vec<u8>, Vec<u8>) = v.low.iter().zip(&v.top).map(|(a, b)| (a.0, b.0)).unzip();
        let mut spare: Vec<u8> = vec![2; at.len()];
        for &code in &ways_to {
            let (mut low, mut top) = (low.clone(), top.clone());
            at.iter().zip(picks(code)).for_each(|(&k, n)| (low[k], top[k]) = (n, n));
            if !self.wrong(&mut low, &top, false) {
                spare.iter_mut().zip(picks(code)).for_each(|(a, b)| *a = b.min(*a));
            }
        }
        if at.iter().zip(&spare).all(|(&k, &n)| n <= v.low[k].0) {
            return None;
        }
        let mut fewest: Vec<u8> = vec![2; at.len()];
        let mut why = at.iter().fold(Set::of(i), |why, &k| why | most[k].1);
        let mut group = Set::default();
        for code in ways_to {
            let picks: Vec<u8> = picks(code).collect();
            let mut then = v.clone();
            at.iter().zip(&picks).for_each(|(&k, &n)| (then.low[k].0, then.top[k].0) = (n, n));
            if let Some(cut) = self.split(&self.most(&then, known), None) {
                why = why | cut.why;
                group = group | cut.group;
            } else {
                fewest.iter_mut().zip(picks).for_each(|(a, b)| *a = b.min(*a));
            }
        }
        let ways: Vec<(usize, u8)> = at.iter().copied().zip(fewest).filter(|&(k, n)| n > v.low[k].0 && n <= most[k].0).collect();
        (!ways.is_empty() && !group.is_empty()).then(|| step(ways, Reason::Apart, Some(i), why, group))
    }

    /// Everything that follows for this reason, from the numbers of the islands in `known`.
    fn steps<'b>(&'b self, v: &'b View, reason: Reason, known: Set, longest: usize) -> Box<dyn Iterator<Item = Step> + 'b> {
        let most = self.most(v, known);
        let open = move |most: &[Limit], k: usize| v.low[k].0 == 0 && most[k].0 > 0;
        let with = |k: usize| {
            let mut then = v.clone();
            then.low[k].0 += 1;
            then
        };
        let none = move |k: usize, reason: Reason, f: Fault| step(vec![(k, NONE)], reason, f.short, f.why, f.group);
        let ways = 0..v.low.len();
        match reason {
            Reason::Needed => Box::new(known.iter().filter_map(move |i| {
                let needs = self.needs(v, &most, i);
                let why = needs.iter().fold(Set::of(i), |why, n| why | n.1.1);
                (!needs.is_empty()).then(|| step(needs.iter().map(|n| (n.0, n.1.0)).collect(), reason, Some(i), why, Set::default()))
            })),
            Reason::Link => Box::new(ways.filter(move |&k| open(&most, k)).filter_map({
                let most = self.most(v, known);
                let (low, top): (Vec<u8>, Vec<u8>) = v.low.iter().zip(&v.top).map(|(a, b)| (a.0, b.0)).unzip();
                move |k| {
                    let mut top = top.clone();
                    top[k] = 0;
                    if !self.wrong(&mut low.clone(), &top, false) {
                        return None;
                    }
                    let cut = self.split(&most, Some(k))?;
                    Some(step(vec![(k, 1)], reason, None, cut.why, cut.group))
                }
            })),
            Reason::Apart => Box::new(known.iter().filter_map(move |i| self.apart(v, &most, known, i))),
            Reason::Chain => Box::new(ways.filter(move |&k| v.low[k].0 < most[k].0).flat_map(move |k| {
                let (low, top): (Vec<u8>, Vec<u8>) = v.low.iter().zip(&v.top).map(|(a, b)| (a.0, b.0)).unzip();
                let wrong = |low_k: u8, top_k: u8| {
                    let (mut low, mut top) = (low.clone(), top.clone());
                    (low[k], top[k]) = (low_k, top_k);
                    self.wrong(&mut low, &top, true)
                };
                let mut out = Vec::new();
                if low[k] == 0 && wrong(1, top[k]) {
                    out.extend(self.follow(with(k), known, longest).map(|f| none(k, reason, f)));
                }
                if wrong(low[k], low[k]) {
                    let mut then = v.clone();
                    then.top[k].0 = low[k];
                    let more = self.follow(then, known, longest);
                    out.extend(more.map(|f| step(vec![(k, low[k] + 1)], reason, f.short, f.why, f.group)));
                }
                out
            })),
        }
    }

    /// The easiest step from here. Where several are as easy, one that follows from the
    /// fewest islands, and one that adds bridges over one that rules them out.
    pub fn next(&self, board: &[u8]) -> Option<Step> {
        let v = self.view(board);
        let first = |reason: Reason, longest: usize| {
            let steps = self.steps(&v, reason, self.all(), longest);
            steps.min_by_key(|s| (s.islands.len(), s.ways[0].1 == NONE, s.group.len()))
        };
        // What the player has done can make for a chain that no puzzle needs.
        let step = REASONS.into_iter().find_map(|r| first(r, LONGEST)).or_else(|| first(Reason::Chain, usize::MAX))?;
        Some(self.trim(&v, step))
    }

    /// The same step, without any island it doesn't need.
    fn trim(&self, v: &View, mut step: Step) -> Step {
        for i in step.islands.clone() {
            let known = step.islands.iter().copied().filter(|&o| o != i).collect();
            let found = self.steps(v, step.reason, known, usize::MAX).find(|s| s.ways == step.ways && s.islands.len() < step.islands.len());
            step = found.unwrap_or(step);
        }
        step
    }

    /// Work from an empty board for as long as this level allows. Harder reasons are only used
    /// where easier ones run out, and nothing easier would have got past there, so the hardest
    /// used is also what the puzzle needs.
    pub fn work(&self, level: Level) -> Work {
        let mut work = Work { bridges: vec![0; self.grid.ways.len()], uses: [0; REASONS.len()], finished: false };
        let mut top = vec![2; self.grid.ways.len()];
        loop {
            // This is as far as `Needed` goes.
            let wrong = self.wrong(&mut work.bridges, &top, true);
            work.finished = self.grid.finished(&work.bridges);
            if work.finished || wrong {
                return work;
            }
            let v = View {
                low: work.bridges.iter().map(|&n| (n, Set::default())).collect(),
                top: top.iter().map(|&n| (n, Set::default())).collect(),
            };
            let harder = REASONS.into_iter().filter(|&r| r > Reason::Needed && r <= level.hardest());
            let Some(step) = harder.into_iter().find_map(|r| self.steps(&v, r, self.all(), LONGEST).next()) else { return work };
            work.uses[step.reason as usize] += 1;
            for (k, n) in step.ways {
                if n == NONE { top[k] = 0 } else { work.bridges[k] = n }
            }
        }
    }

    /// The bridges, if this level is enough to find them all.
    pub fn solve(&self, level: Level) -> Option<Vec<u8>> {
        let work = self.work(level);
        work.finished.then_some(work.bridges)
    }

    /// The easiest level that finishes the board, and its bridges. `None` if none does.
    pub fn level(&self) -> Option<(Level, Vec<u8>)> {
        let work = self.work(Level::Hard);
        work.finished.then(|| (work.level(), work.bridges))
    }
}

/// How far the solver got.
#[derive(Clone, Debug)]
pub struct Work {
    pub bridges: Vec<u8>,
    /// How many times it had to turn to each reason. `Needed` isn't counted.
    pub uses: [usize; REASONS.len()],
    pub finished: bool,
}

impl Work {
    pub fn level(&self) -> Level {
        let used = |level: &Level| REASONS.iter().all(|&r| r <= level.hardest() || self.uses[r as usize] == 0);
        LEVELS.into_iter().find(used).unwrap_or(Level::Hard)
    }
}

fn step(ways: Vec<(usize, u8)>, reason: Reason, about: Option<usize>, why: Set, group: Set) -> Step {
    let rest = about.map_or(why, |i| why - Set::of(i));
    Step { ways, reason, islands: about.into_iter().chain(rest.iter()).collect(), group }
}
