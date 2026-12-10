//! The columns of the screen melt, stepped on the 35 Hz tic. Source:
//! `wipe_initMelt`, `wipe_doMelt`.

/// Classic rows a column falls before the new screen shows in full.
const SCREEN_ROWS: i32 = 200;
/// Tics the first column may start late.
const FIRST_DELAY: u32 = 16;
/// The latest any column starts, in tics.
const LATEST_START: i32 = -15;
/// Rows a column falls in each tic once it has fallen this many.
const STEADY_FALL: i32 = 8;
const TIC_SECONDS: f32 = 1.0 / 35.0;
/// Classic columns, two pixels wide, per screen height: the 160 columns of
/// a 320-pixel 4:3 screen span 4/3 of its 120.
const COLUMNS_PER_HEIGHT: f32 = 120.0;

/// A screen melt in progress.
pub(crate) struct Melt {
    /// Rows each column has fallen; below zero, tics before it starts.
    columns: Vec<i32>,
    /// Rows each column has fallen, as the renderer takes them.
    distances: Vec<f32>,
    tic_seconds: f32,
}

impl Melt {
    /// Starts the columns across a surface of `size` device pixels: the
    /// first up to 15 tics late, and each next one a tic sooner, later or
    /// with it.
    pub(crate) fn new(size: (u32, u32), random: &mut fastrand::Rng) -> Self {
        let (width, height) = size;
        let count = (COLUMNS_PER_HEIGHT * width as f32 / height.max(1) as f32)
            .ceil()
            .max(1.0) as usize;
        let mut start = -(random.u32(..FIRST_DELAY) as i32);
        let columns = (0..count)
            .map(|_| {
                let column = start;
                start = (start + random.i32(-1..=1)).clamp(LATEST_START, 0);
                column
            })
            .collect();
        let mut melt =
            Self { columns, distances: Vec::new(), tic_seconds: 0.0 };
        melt.update_distances();
        melt
    }

    /// Steps the melt by `elapsed` seconds. Returns whether the new screen
    /// now shows in full.
    pub(crate) fn advance(&mut self, elapsed: f32) -> bool {
        self.tic_seconds += elapsed.max(0.0);
        while self.tic_seconds >= TIC_SECONDS {
            self.tic_seconds -= TIC_SECONDS;
            for column in &mut self.columns {
                *column = fall(*column);
            }
        }
        self.update_distances();
        self.finished()
    }

    pub(crate) fn finished(&self) -> bool {
        self.columns.iter().all(|&column| column >= SCREEN_ROWS)
    }

    /// Classic rows each column has fallen.
    pub(crate) fn distances(&self) -> &[f32] {
        &self.distances
    }

    fn update_distances(&mut self) {
        self.distances.clear();
        self.distances
            .extend(self.columns.iter().map(|&column| column.max(0) as f32));
    }
}

/// One tic of a column: a late column waits, then falls one row more each
/// tic until it falls steadily.
const fn fall(column: i32) -> i32 {
    if column < 0 {
        column + 1
    } else if column < SCREEN_ROWS {
        let step = if column < 16 { column + 1 } else { STEADY_FALL };
        let fallen = column + step;
        if fallen < SCREEN_ROWS { fallen } else { SCREEN_ROWS }
    } else {
        column
    }
}

#[cfg(test)]
mod tests;
