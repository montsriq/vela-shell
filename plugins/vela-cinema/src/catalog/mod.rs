use crate::sites::SERVICES;
use serde::{Deserialize, Serialize};
mod net;
mod feeds;
mod zona;
mod model;
mod load;
pub use model::*;
use load::{Event,Loader};
mod library;
pub use library::{Library,Status};
#[cfg(test)]
mod tests;

pub fn dir() -> std::path::PathBuf {
    crate::preference().with_file_name("Cinema").join("Library")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub site: usize,
    pub url: String,
    pub title: String,
    pub poster: String,
    pub banner: String,
    pub summary: String,
    pub year: u16,
    pub genres: Vec<String>,
    pub series: Option<bool>,
    pub kp: Option<f32>,
    pub imdb: Option<f32>,
    pub kp_id: String,
    pub country: String,
}
