//! Live vertical extent of every scene cluster.
//!
//! A vertex height is a sector plane height, clamped by other plane heights,
//! so a cluster spans at most the lowest to highest height of the planes its
//! vertices follow. When plane heights change, only the clusters following a
//! changed plane are bounded again.

/// Planes each cluster follows, the clusters each plane bounds, and the
/// resulting live bounds.
#[derive(Debug, Default)]
pub(super) struct ClusterHeights {
    /// Plane-table entries each cluster follows.
    cluster_planes: Vec<Vec<u32>>,
    /// How far each cluster reaches below and above its planes.
    reach: Vec<[f32; 2]>,
    /// Clusters following each plane-table entry.
    plane_clusters: Vec<Vec<u32>>,
    /// Plane heights the bounds were computed from.
    heights: Vec<f32>,
    /// Lowest and highest height of each cluster that follows a plane.
    bounds: Vec<[f32; 2]>,
    /// Lowest and highest of all plane heights, for clusters without planes.
    overall: [f32; 2],
    /// Clusters to bound again, deduplicated by `pending`.
    stale: Vec<u32>,
    pending: Vec<bool>,
}

impl ClusterHeights {
    /// Bounds clusters following `cluster_planes`, an entry per cluster
    /// listing plane-table indices, extended by `reach` below and above;
    /// a cluster without one reaches no further. Indices outside
    /// `plane_heights` are ignored.
    pub(super) fn new(
        cluster_planes: &[Vec<u32>],
        reach: &[[f32; 2]],
        plane_heights: &[f32],
    ) -> Self {
        let mut plane_clusters = vec![Vec::new(); plane_heights.len()];
        let cluster_planes: Vec<Vec<u32>> = cluster_planes
            .iter()
            .zip(0_u32..)
            .map(|(planes, cluster)| {
                planes
                    .iter()
                    .copied()
                    .filter(|plane| {
                        plane_clusters
                            .get_mut(*plane as usize)
                            .map(|clusters: &mut Vec<u32>| {
                                clusters.push(cluster);
                            })
                            .is_some()
                    })
                    .collect()
            })
            .collect();
        let count = cluster_planes.len();
        let mut heights = Self {
            cluster_planes,
            reach: reach.to_vec(),
            plane_clusters,
            heights: Vec::new(),
            bounds: vec![[0.0; 2]; count],
            overall: [0.0; 2],
            stale: Vec::new(),
            pending: vec![false; count],
        };
        let _ = heights.update(plane_heights);
        heights
    }

    /// Lowest and highest live height of `cluster`, with its reach; of
    /// every plane when the cluster follows none.
    pub(super) fn bounds(&self, cluster: usize) -> [f32; 2] {
        let follows_planes = self
            .cluster_planes
            .get(cluster)
            .is_some_and(|planes| !planes.is_empty());
        let [low, high] = match self.bounds.get(cluster) {
            Some(bounds) if follows_planes => *bounds,
            _ => self.overall,
        };
        let [below, above] =
            self.reach.get(cluster).copied().unwrap_or_default();
        [low + below, high + above]
    }

    /// Bounds again every cluster following a plane whose height changed.
    /// Returns whether any cluster's bounds may have changed.
    pub(super) fn update(&mut self, plane_heights: &[f32]) -> bool {
        let overall = self.overall;
        self.overall = plane_heights
            .iter()
            .fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], height| {
                [low.min(*height), high.max(*height)]
            });
        if self.heights.len() != plane_heights.len() {
            self.heights = plane_heights.to_vec();
            self.stale.clear();
            self.stale.extend(0..self.bounds.len() as u32);
        } else {
            for ((old, new), clusters) in self
                .heights
                .iter_mut()
                .zip(plane_heights)
                .zip(&self.plane_clusters)
            {
                if *old == *new {
                    continue;
                }
                *old = *new;
                for &cluster in clusters {
                    if let Some(pending) =
                        self.pending.get_mut(cluster as usize)
                        && !std::mem::replace(pending, true)
                    {
                        self.stale.push(cluster);
                    }
                }
            }
        }
        let changed = !self.stale.is_empty() || overall != self.overall;
        for cluster in self.stale.drain(..) {
            let cluster = cluster as usize;
            if let Some(pending) = self.pending.get_mut(cluster) {
                *pending = false;
            }
            let (Some(bounds), Some(planes)) = (
                self.bounds.get_mut(cluster),
                self.cluster_planes.get(cluster),
            ) else {
                continue;
            };
            *bounds = planes.iter().fold(
                [f32::INFINITY, f32::NEG_INFINITY],
                |[low, high], plane| {
                    let height = self
                        .heights
                        .get(*plane as usize)
                        .copied()
                        .unwrap_or(low);
                    [low.min(height), high.max(height)]
                },
            );
        }
        changed
    }
}

#[cfg(test)]
mod tests;
