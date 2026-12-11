//! View culling of scene clusters: each frame, clusters whose bounds lie
//! outside the view frustum are skipped, and neighbouring visible clusters
//! of a batch are drawn as one range.

use std::ops::{AddAssign, Range};
use std::time::Duration;

use glam::{Mat4, Vec3, Vec4};

use crate::RenderError;

mod heights;
use crate::upload::{SceneBatch, SceneCluster};
use heights::ClusterHeights;

/// The side, top, bottom and near planes of a view, facing inwards.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frustum {
    planes: [Vec4; 5],
    view_projection: Mat4,
}

impl Frustum {
    /// Planes of a view-projection matrix whose clip depth is `0..=1`.
    pub(super) fn from_view_projection(matrix: Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|row| matrix.row(row));
        Self {
            planes: [w + x, w - x, w + y, w - y, z],
            view_projection: matrix,
        }
    }

    /// Whether any part of the box from `min` to `max` may be in view.
    pub(super) fn may_see(&self, min: Vec3, max: Vec3) -> bool {
        self.planes.iter().all(|plane| {
            // The box corner furthest along the plane's normal.
            let corner =
                Vec3::select(plane.truncate().cmpge(Vec3::ZERO), max, min);
            plane.truncate().dot(corner) + plane.w >= 0.0
        })
    }
}

/// Scene culling work summed over the frames drawn since the last report.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CullingStats {
    /// Frames that drew the scene.
    pub frames: u64,
    /// Clusters tested against the view.
    pub clusters_tested: u64,
    /// Clusters found possibly in view.
    pub clusters_drawn: u64,
    /// Indexed draw calls issued.
    pub draws: u64,
    /// Indices drawn.
    pub indices_drawn: u64,
    /// Indices of every batch considered, drawn or not.
    pub indices_total: u64,
    /// CPU time spent culling and recording scene draws.
    pub record_time: Duration,
    /// Frames whose clusters were culled on the GPU; their clusters count
    /// as tested, and which were drawn is not known to the CPU.
    pub gpu_frames: u64,
}

impl AddAssign for CullingStats {
    fn add_assign(&mut self, other: Self) {
        self.frames += other.frames;
        self.clusters_tested += other.clusters_tested;
        self.clusters_drawn += other.clusters_drawn;
        self.draws += other.draws;
        self.indices_drawn += other.indices_drawn;
        self.indices_total += other.indices_total;
        self.record_time += other.record_time;
        self.gpu_frames += other.gpu_frames;
    }
}

/// The clusters of every batch, with what view culling needs each frame.
#[derive(Debug, Default)]
pub(super) struct SceneCulling {
    clusters: Vec<SceneCluster>,
    /// Range of `clusters` belonging to each batch; empty for a batch
    /// drawn whole.
    batch_clusters: Vec<Range<usize>>,
    /// Live vertical extent of every cluster.
    heights: ClusterHeights,
    /// Current view; `None` draws everything.
    frustum: Option<Frustum>,
    /// Changes whenever some cluster's live bounds may have changed.
    bounds_revision: u64,
}

impl SceneCulling {
    /// Checks that `clusters` are grouped by batch in batch order and that
    /// the clusters of a batch follow each other in index order and cover
    /// it exactly. `cluster_planes` lists, per cluster, the plane-table
    /// entries its vertex heights follow, and `cluster_reach` how far its
    /// vertices may reach below and above those planes.
    pub(super) fn new(
        batches: &[SceneBatch],
        clusters: &[SceneCluster],
        plane_heights: &[f32],
        cluster_planes: &[Vec<u32>],
        cluster_reach: &[[f32; 2]],
    ) -> Result<Self, RenderError> {
        let mut batch_clusters = vec![0..0; batches.len()];
        let mut previous: Option<&SceneCluster> = None;
        for (index, cluster) in clusters.iter().enumerate() {
            let batch = batches
                .get(cluster.batch)
                .ok_or(RenderError::InvalidSceneCluster)?;
            let end = cluster
                .first_index
                .checked_add(cluster.index_count)
                .ok_or(RenderError::InvalidSceneCluster)?;
            let start = match previous {
                Some(previous) if previous.batch == cluster.batch => {
                    previous.first_index + previous.index_count
                }
                Some(previous) if previous.batch > cluster.batch => {
                    return Err(RenderError::InvalidSceneCluster);
                }
                _ => batch.first_index,
            };
            if cluster.first_index != start
                || end > batch.first_index + batch.index_count
                || !cluster.index_count.is_multiple_of(3)
            {
                return Err(RenderError::InvalidSceneCluster);
            }
            let range = batch_clusters
                .get_mut(cluster.batch)
                .ok_or(RenderError::InvalidSceneCluster)?;
            if range.start == range.end {
                *range = index..index;
            }
            range.end = index + 1;
            previous = Some(cluster);
        }
        for (batch, range) in batches.iter().zip(&batch_clusters) {
            let covered =
                match clusters.get(range.clone()).and_then(<[_]>::last) {
                    Some(last) => last.first_index + last.index_count,
                    None => continue,
                };
            if covered != batch.first_index + batch.index_count {
                return Err(RenderError::InvalidSceneCluster);
            }
        }
        Ok(Self {
            clusters: clusters.to_vec(),
            batch_clusters,
            heights: ClusterHeights::new(
                cluster_planes,
                cluster_reach,
                plane_heights,
            ),
            frustum: None,
            bounds_revision: 0,
        })
    }

    pub(super) fn set_plane_heights(&mut self, plane_heights: &[f32]) {
        if self.heights.update(plane_heights) {
            self.bounds_revision = self.bounds_revision.wrapping_add(1);
        }
    }

    pub(super) const fn bounds_revision(&self) -> u64 {
        self.bounds_revision
    }

    /// Every cluster with its lowest and highest live height.
    pub(super) fn cluster_boxes(
        &self,
    ) -> impl Iterator<Item = (&SceneCluster, [f32; 2])> {
        self.clusters
            .iter()
            .enumerate()
            .map(|(index, cluster)| (cluster, self.heights.bounds(index)))
    }

    /// The current view's planes, facing inwards.
    pub(super) fn frustum_planes(&self) -> Option<[Vec4; 5]> {
        self.frustum.map(|frustum| frustum.planes)
    }

    pub(super) fn view_projection(&self) -> Option<Mat4> {
        self.frustum.map(|frustum| frustum.view_projection)
    }

    /// The clusters of `batch`; empty for a batch drawn whole.
    pub(super) fn batch_cluster_range(&self, batch: usize) -> Range<usize> {
        self.batch_clusters.get(batch).cloned().unwrap_or(0..0)
    }

    pub(super) fn set_view_projection(&mut self, matrix: Mat4) {
        self.frustum = Some(Frustum::from_view_projection(matrix));
    }

    pub(super) const fn batch_count(&self) -> usize {
        self.batch_clusters.len()
    }

    pub(super) const fn cluster_count(&self) -> usize {
        self.clusters.len()
    }

    /// Whether any part of cluster `index` may be inside `frustum`.
    fn may_see(
        &self,
        frustum: &Frustum,
        index: usize,
        cluster: &SceneCluster,
    ) -> bool {
        let [low, high] = self.heights.bounds(index);
        frustum.may_see(
            Vec3::new(cluster.min[0], low, cluster.min[1]),
            Vec3::new(cluster.max[0], high, cluster.max[1]),
        )
    }

    /// Replaces `ranges` with the index range of every cluster that may be
    /// in view, unmerged; every cluster without a view.
    pub(super) fn frustum_visible_clusters(
        &self,
        ranges: &mut Vec<Range<u32>>,
    ) {
        ranges.clear();
        ranges.extend(
            self.clusters
                .iter()
                .enumerate()
                .filter(|(index, cluster)| {
                    self.frustum.is_none_or(|frustum| {
                        self.may_see(&frustum, *index, cluster)
                    })
                })
                .map(|(_, cluster)| {
                    cluster.first_index
                        ..cluster.first_index + cluster.index_count
                }),
        );
    }

    /// Calls `draw` with each index range of `batch` to draw: the whole
    /// batch when it has no clusters or no view is set, otherwise its
    /// visible clusters, neighbours merged. Adds the work to `stats`.
    pub(super) fn visible_ranges(
        &self,
        batch_index: usize,
        batch: &SceneBatch,
        stats: &mut CullingStats,
        mut draw: impl FnMut(Range<u32>),
    ) {
        stats.indices_total += u64::from(batch.index_count);
        let mut draw = |range: Range<u32>| {
            stats.draws += 1;
            stats.indices_drawn += u64::from(range.end - range.start);
            draw(range);
        };
        let first =
            self.batch_clusters.get(batch_index).map_or(0, |range| range.start);
        let clusters = self
            .batch_clusters
            .get(batch_index)
            .and_then(|range| self.clusters.get(range.clone()))
            .unwrap_or_default();
        let Some(frustum) = self.frustum.filter(|_| !clusters.is_empty())
        else {
            draw(batch.first_index..batch.first_index + batch.index_count);
            return;
        };
        let mut pending: Option<Range<u32>> = None;
        let mut tested = 0;
        let mut visible = 0;
        for (index, cluster) in (first..).zip(clusters) {
            tested += 1;
            if !self.may_see(&frustum, index, cluster) {
                continue;
            }
            visible += 1;
            let range =
                cluster.first_index..cluster.first_index + cluster.index_count;
            pending = match pending {
                Some(open) if open.end == range.start => {
                    Some(open.start..range.end)
                }
                Some(open) => {
                    draw(open);
                    Some(range)
                }
                None => Some(range),
            };
        }
        if let Some(open) = pending {
            draw(open);
        }
        stats.clusters_tested += tested;
        stats.clusters_drawn += visible;
    }
}

#[cfg(test)]
mod tests;
