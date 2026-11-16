use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt};

/// A stable application-owned panel identity, independent of its position.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DockPanelId(pub String);
impl From<&str> for DockPanelId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}
impl From<String> for DockPanelId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// A stable identity for a tab group or split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DockNodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockAxis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// Serializable placement only; panel entities remain owned by the application.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DockNode {
    Tabs {
        id: DockNodeId,
        panels: Vec<DockPanelId>,
        selected: Option<DockPanelId>,
    },
    Split {
        id: DockNodeId,
        axis: DockAxis,
        children: Vec<DockNode>,
        sizes: Vec<f32>,
    },
}
impl DockNode {
    pub fn id(&self) -> DockNodeId {
        match self {
            Self::Tabs { id, .. } | Self::Split { id, .. } => *id,
        }
    }
    pub fn tabs(id: DockNodeId, panels: Vec<DockPanelId>, selected: Option<DockPanelId>) -> Self {
        Self::Tabs {
            id,
            panels,
            selected,
        }
    }
    pub fn find(&self, target: DockNodeId) -> Option<&Self> {
        if self.id() == target {
            return Some(self);
        }
        match self {
            Self::Split { children, .. } => children.iter().find_map(|n| n.find(target)),
            _ => None,
        }
    }
    fn find_mut(&mut self, target: DockNodeId) -> Option<&mut Self> {
        if self.id() == target {
            return Some(self);
        }
        match self {
            Self::Split { children, .. } => children.iter_mut().find_map(|n| n.find_mut(target)),
            _ => None,
        }
    }
    pub fn panel_group(&self, panel: &DockPanelId) -> Option<DockNodeId> {
        match self {
            Self::Tabs { id, panels, .. } => panels.contains(panel).then_some(*id),
            Self::Split { children, .. } => children.iter().find_map(|n| n.panel_group(panel)),
        }
    }
    pub fn selected_panels(&self) -> Vec<DockPanelId> {
        match self {
            Self::Tabs { selected, .. } => selected.iter().cloned().collect(),
            Self::Split { children, .. } => {
                children.iter().flat_map(Self::selected_panels).collect()
            }
        }
    }
    pub fn panels(&self) -> Vec<DockPanelId> {
        match self {
            Self::Tabs { panels, .. } => panels.clone(),
            Self::Split { children, .. } => children.iter().flat_map(Self::panels).collect(),
        }
    }
    fn remove(&mut self, panel: &DockPanelId) {
        match self {
            Self::Tabs {
                panels, selected, ..
            } => {
                if let Some(index) = panels.iter().position(|p| p == panel) {
                    panels.remove(index);
                    if selected.as_ref() == Some(panel) {
                        *selected = panels
                            .get(index.min(panels.len().saturating_sub(1)))
                            .cloned();
                    }
                }
            }
            Self::Split { children, .. } => {
                for child in children {
                    child.remove(panel);
                }
            }
        }
    }
    fn normalize(&mut self) {
        if let Self::Split {
            children, sizes, ..
        } = self
        {
            for child in children.iter_mut() {
                child.normalize();
            }
            let mut index = 0;
            children.retain(|child| {
                let keep = !matches!(child, Self::Tabs { panels, .. } if panels.is_empty());
                if !keep {
                    sizes.remove(index);
                } else {
                    index += 1;
                }
                keep
            });
            if children.len() == 1 {
                *self = children.remove(0);
            } else if !sizes.is_empty() {
                let total: f32 = sizes.iter().sum();
                for size in sizes {
                    *size = *size / total * 100.;
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockSnapshot {
    pub version: u32,
    pub root: DockNode,
    /// Hidden regions retain their entire placement subtree and expanded percentages.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collapsed: Vec<DockNodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockError(pub String);
impl fmt::Display for DockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DockError {}

/// A tab insertion position or an edge split relative to an existing group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DockPlacement {
    Tab { group: DockNodeId, index: usize },
    Split { group: DockNodeId, side: DockSide },
}

impl DockSnapshot {
    pub fn new(root: DockNode) -> Result<Self, DockError> {
        let value = Self {
            version: 1,
            root,
            collapsed: Vec::new(),
        };
        value.validate()?;
        Ok(value)
    }
    /// Rejects duplicate identities, invalid selection and malformed sizes before restoration.
    pub fn validate(&self) -> Result<(), DockError> {
        if self.version != 1 {
            return Err(DockError(format!(
                "Unsupported dock snapshot version {}",
                self.version
            )));
        }
        fn visit(
            node: &DockNode,
            root: bool,
            depth: usize,
            ids: &mut HashSet<DockNodeId>,
            panels_seen: &mut HashSet<DockPanelId>,
        ) -> Result<(), DockError> {
            if depth > 128 {
                return Err(DockError("Dock nesting exceeds 128 levels".into()));
            }
            if !ids.insert(node.id()) {
                return Err(DockError(format!("Duplicate dock node {:?}", node.id())));
            }
            match node {
                DockNode::Tabs {
                    id,
                    panels,
                    selected,
                } => {
                    if panels.is_empty() && !root {
                        return Err(DockError(format!("Empty nested dock group {id:?}")));
                    }
                    if panels.is_empty() != selected.is_none()
                        || selected.as_ref().is_some_and(|p| !panels.contains(p))
                    {
                        return Err(DockError(format!(
                            "Invalid selected panel in dock group {id:?}"
                        )));
                    }
                    for panel in panels {
                        if panel.0.is_empty() || !panels_seen.insert(panel.clone()) {
                            return Err(DockError(format!(
                                "Empty or duplicate dock panel {panel:?}"
                            )));
                        }
                    }
                }
                DockNode::Split {
                    id,
                    children,
                    sizes,
                    ..
                } => {
                    if children.len() < 2
                        || children.len() != sizes.len()
                        || sizes.iter().any(|s| !s.is_finite() || *s <= 0.)
                        || (sizes.iter().sum::<f32>() - 100.).abs() > 0.01
                    {
                        return Err(DockError(format!(
                            "Invalid split sizes in dock node {id:?}: {sizes:?}"
                        )));
                    }
                    for child in children {
                        visit(child, false, depth + 1, ids, panels_seen)?;
                    }
                }
            }
            Ok(())
        }
        visit(
            &self.root,
            true,
            0,
            &mut HashSet::new(),
            &mut HashSet::new(),
        )?;
        let mut hidden = HashSet::new();
        for id in &self.collapsed {
            if *id == self.root.id() || self.root.find(*id).is_none() || !hidden.insert(*id) {
                return Err(DockError(format!("Invalid collapsed dock region {id:?}")));
            }
        }
        Ok(())
    }
    /// Controls visibility independently from panel removal and layout percentages.
    pub fn set_collapsed(&self, node: DockNodeId, collapsed: bool) -> Result<Self, DockError> {
        if node == self.root.id() || self.root.find(node).is_none() {
            return Err(DockError(format!(
                "Dock region {node:?} is not a resizable child"
            )));
        }
        let mut next = self.clone();
        next.collapsed.retain(|id| *id != node);
        if collapsed {
            next.collapsed.push(node);
            next.collapsed.sort_by_key(|id| id.0);
        }
        next.validate()?;
        Ok(next)
    }
    pub fn is_collapsed(&self, node: DockNodeId) -> bool {
        self.collapsed.contains(&node)
    }
    pub fn visible_selected_panels(&self) -> Vec<DockPanelId> {
        fn visit(node: &DockNode, hidden: &[DockNodeId], out: &mut Vec<DockPanelId>) {
            if hidden.contains(&node.id()) {
                return;
            }
            match node {
                DockNode::Tabs { selected, .. } => out.extend(selected.iter().cloned()),
                DockNode::Split { children, .. } => {
                    for child in children {
                        visit(child, hidden, out)
                    }
                }
            }
        }
        let mut visible = Vec::new();
        visit(&self.root, &self.collapsed, &mut visible);
        visible
    }
    fn prune_collapsed(&mut self) {
        self.collapsed
            .retain(|id| *id != self.root.id() && self.root.find(*id).is_some());
    }
    pub fn select(&self, panel: &DockPanelId) -> Result<Self, DockError> {
        let group = self
            .root
            .panel_group(panel)
            .ok_or_else(|| DockError(format!("Dock panel {panel:?} is not placed")))?;
        let mut next = self.clone();
        next.collapsed.retain(|id| {
            !self
                .root
                .find(*id)
                .is_some_and(|node| node.panels().contains(panel))
        });
        if let Some(DockNode::Tabs { selected, .. }) = next.root.find_mut(group) {
            *selected = Some(panel.clone());
        }
        Ok(next)
    }
    /// Returns a validated new tree; rejected moves leave the original untouched.
    pub fn place(&self, panel: &DockPanelId, placement: &DockPlacement) -> Result<Self, DockError> {
        self.validate()?;
        let target = match placement {
            DockPlacement::Tab { group, .. } | DockPlacement::Split { group, .. } => *group,
        };
        let Some(DockNode::Tabs { panels, .. }) = self.root.find(target) else {
            return Err(DockError(format!(
                "Dock target {target:?} is not a tab group"
            )));
        };
        if let DockPlacement::Tab { index, .. } = placement {
            if *index > panels.len() {
                return Err(DockError(format!(
                    "Dock insertion index {index} exceeds {} tabs",
                    panels.len()
                )));
            }
        }
        if matches!(placement, DockPlacement::Split { .. })
            && panels.len() == 1
            && panels.contains(panel)
        {
            return Err(DockError(
                "Cannot split a group using its only panel".into(),
            ));
        }
        let previous_index = panels.iter().position(|p| p == panel);
        let mut next = self.clone();
        next.root.remove(panel);
        match placement {
            DockPlacement::Tab { index, .. } => {
                let Some(DockNode::Tabs {
                    panels, selected, ..
                }) = next.root.find_mut(target)
                else {
                    unreachable!()
                };
                let index = index - usize::from(previous_index.is_some_and(|old| old < *index));
                panels.insert(index, panel.clone());
                *selected = Some(panel.clone());
            }
            DockPlacement::Split { side, .. } => {
                fn max_id(node: &DockNode) -> u64 {
                    match node {
                        DockNode::Tabs { id, .. } => id.0,
                        DockNode::Split { id, children, .. } => {
                            children.iter().map(max_id).fold(id.0, u64::max)
                        }
                    }
                }
                let first = max_id(&next.root)
                    .checked_add(1)
                    .ok_or_else(|| DockError("Dock node identity exhausted".into()))?;
                let second = first
                    .checked_add(1)
                    .ok_or_else(|| DockError("Dock node identity exhausted".into()))?;
                let node = next.root.find_mut(target).expect("validated target");
                let inserted =
                    DockNode::tabs(DockNodeId(first), vec![panel.clone()], Some(panel.clone()));
                let children = match side {
                    DockSide::Left | DockSide::Top => vec![inserted, node.clone()],
                    DockSide::Right | DockSide::Bottom => vec![node.clone(), inserted],
                };
                *node = DockNode::Split {
                    id: DockNodeId(second),
                    axis: match side {
                        DockSide::Left | DockSide::Right => DockAxis::Horizontal,
                        _ => DockAxis::Vertical,
                    },
                    children,
                    sizes: vec![50., 50.],
                };
            }
        }
        next.root.normalize();
        next.prune_collapsed();
        next = next.select(panel)?;
        next.validate()?;
        Ok(next)
    }
    pub fn remove(&self, panel: &DockPanelId) -> Result<Self, DockError> {
        if self.root.panel_group(panel).is_none() {
            return Err(DockError(format!("Dock panel {panel:?} is not placed")));
        }
        let mut next = self.clone();
        next.root.remove(panel);
        next.root.normalize();
        next.prune_collapsed();
        next.validate()?;
        Ok(next)
    }
    pub fn resize(&self, node: DockNodeId, sizes: Vec<f32>) -> Result<Self, DockError> {
        let mut next = self.clone();
        let Some(DockNode::Split { sizes: current, .. }) = next.root.find_mut(node) else {
            return Err(DockError(format!("Dock node {node:?} is not a split")));
        };
        *current = sizes;
        next.validate()?;
        Ok(next)
    }
}
