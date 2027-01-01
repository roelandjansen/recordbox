//! Keep a kit's supplied grid with the sample until a collection import.
//! Waveform and key analysis can then run without re-detecting this grid.
use crate::db::Db;
use crate::model::Track;

/// A sample may have been modified or its grid edited since import.
#[cfg(test)]
pub(crate) fn for_analysis(db: &Db, id: i64, path: &str) -> Option<crate::model::BeatGrid> {
    let supplied = db.pack_grid(path).ok()??;
    let current = db.grid(id)?;
    crate::app::grids_match(&supplied, &current).then_some(current)
}

/// Only for new collection entries. A re-import must never replace the
/// owner's grid. Commit both rows before auto-analysis can start.
pub(crate) fn insert_imported(db: &Db, mut t: Track) -> anyhow::Result<i64> {
    let Some(grid) = db.pack_grid(&t.path)? else {
        return db.insert_track(&t);
    };
    t.bpm = grid.first_bpm();
    db.together(|| {
        let id = db.insert_track(&t)?;
        db.save_grid(id, &grid)?;
        Ok(id)
    })
}
