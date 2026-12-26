use crate::domain::error::SweepError;
use crate::domain::history::CleanHistoryEntry;
use crate::infra::history_store;
use crate::infra::platform::current_adapter;

pub fn load_history() -> Vec<CleanHistoryEntry> {
    let adapter = current_adapter();
    history_store::load(&adapter.data_dir())
}

pub fn clear_history() -> Result<(), SweepError> {
    let adapter = current_adapter();
    history_store::clear(&adapter.data_dir())
}
