use crate::model::Identity;
mod links;
mod native;
mod records;
mod scan;
mod source;
pub use scan::{enumerate, enumerate_checked, inspect, root_entry};
#[cfg(test)]
mod tests;
pub use source::{drives, seek_penalty, volume};
#[derive(Default, Debug, Clone)]
pub struct Entry {
    pub name: Vec<u16>,
    pub attr: u32,
    pub modified: u64,
    pub logical: u64,
    pub allocated: Option<u64>,
    pub ads: Option<u64>,
    pub identity: Option<Identity>,
    pub links: Option<u32>,
    pub skip: bool,
    pub kind: String,
    pub issue: String,
}

#[derive(Default, Debug, Clone)]
pub struct Volume {
    pub root: String,
    pub label: String,
    pub fs: String,
    pub total: u64,
    pub free: u64,
    pub available: u64,
    pub serial: u64,
    pub remote: bool,
}

#[derive(Default, Debug, Clone)]
pub struct Drive {
    pub root: String,
    pub remote: bool,
}
