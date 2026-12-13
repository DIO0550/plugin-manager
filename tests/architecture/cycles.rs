//! 各参照について、参照先から参照元へ戻れるかを調べる。

use super::source::Dependency;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) struct DependencyGraph<'a> {
    outgoing: BTreeMap<&'a str, BTreeMap<&'a str, &'a Dependency>>,
}

impl<'a> DependencyGraph<'a> {
    pub(super) fn new(dependencies: &'a [Dependency]) -> Self {
        let mut graph = Self {
            outgoing: BTreeMap::new(),
        };
        for edge in dependencies {
            graph
                .outgoing
                .entry(&edge.from)
                .or_default()
                .entry(&edge.to)
                .or_insert(edge);
        }
        graph
    }

    pub(super) fn violations(&self, known: &[&str]) -> Vec<String> {
        let mut remaining = known.iter().copied().collect::<BTreeSet<_>>();
        let mut reported = BTreeSet::new();
        let mut errors = Vec::new();
        for edge in self.outgoing.values().flat_map(BTreeMap::values) {
            let Some(cycle) = self.cycle_through(edge) else {
                continue;
            };
            let direction = edge.direction();
            // 既に表示した経路の辺も、循環から外れた記録の判定には必要。
            let is_known = remaining.remove(direction.as_str());
            let already_covered = is_known || reported.contains(&direction);
            if already_covered {
                continue;
            }
            reported.extend(cycle.iter().map(|step| step.direction()));
            errors.push(Self::diagnostic(&cycle));
        }
        errors.extend(remaining.into_iter().map(|edge| {
            format!("循環が解消済みです。known_cycles.rs から「{edge}」を削除してください")
        }));
        errors
    }

    // 既存の辺も通って探索する。除外すると、既存の循環内に追加した近道を見落とす。
    fn cycle_through(&self, first: &'a Dependency) -> Option<Vec<&'a Dependency>> {
        let mut visited = BTreeSet::from([first.to.as_str()]);
        let mut queue = VecDeque::from([(first, Vec::new())]);
        while let Some((step, mut path)) = queue.pop_front() {
            path.push(step);
            if step.to == first.from {
                return Some(path);
            }
            let Some(outgoing) = self.outgoing.get(step.to.as_str()) else {
                continue;
            };
            for next in outgoing.values() {
                if visited.insert(next.to.as_str()) {
                    queue.push_back((next, path.clone()));
                }
            }
        }
        None
    }

    fn diagnostic(cycle: &[&Dependency]) -> String {
        let route = std::iter::once(cycle[0].from.as_str())
            .chain(cycle.iter().map(|step| step.to.as_str()))
            .collect::<Vec<_>>();
        let locations = cycle
            .iter()
            .map(|step| step.reference())
            .collect::<Vec<_>>();
        format!(
            "新しい循環依存: {}\n  {}",
            route.join(" → "),
            locations.join("\n  ")
        )
    }
}
