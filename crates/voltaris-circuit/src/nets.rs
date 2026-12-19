use std::collections::BTreeMap;

use voltaris_model::{BlockKind, PortRef, Project};

/// Union-find over ports: wires merge ports into nets.
struct Nets {
    parent: Vec<usize>,
}

impl Nets {
    fn find(&mut self, mut i: usize) -> usize {
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.parent[b.max(a)] = b.min(a);
        }
    }
}

/// Net name for each port of the project (`n0`, `n1`, … by first port).
pub fn assign_nets(project: &Project) -> BTreeMap<PortRef, String> {
    let ports: Vec<PortRef> = project
        .blocks
        .iter()
        .flat_map(|b| {
            b.ports.iter().map(|p| PortRef {
                block: b.id,
                port: p.name.clone(),
            })
        })
        .collect();
    let index: BTreeMap<&PortRef, usize> = ports.iter().enumerate().map(|(i, p)| (p, i)).collect();
    let mut nets = Nets {
        parent: (0..ports.len()).collect(),
    };
    // The two ports of a junction are one point.
    for b in project
        .blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Junction)
    {
        let find = |name: &str| {
            let port = PortRef {
                block: b.id,
                port: name.into(),
            };
            index.get(&port).copied()
        };
        if let (Some(a), Some(c)) = (find("in"), find("out")) {
            nets.union(a, c);
        }
    }
    for w in &project.wires {
        if let (Some(&a), Some(&b)) = (index.get(&w.from), index.get(&w.to)) {
            nets.union(a, b);
        }
    }
    ports
        .iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), format!("n{}", nets.find(i))))
        .collect()
}
