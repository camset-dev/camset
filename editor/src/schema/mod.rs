//! What each record means, written from the mapping work by `kit/definition_update.py` (via `kit/tools/build_docs.py`).

mod camera;
mod load;
mod setting;
#[cfg(test)]
mod tests;

pub use camera::*;
pub use load::*;
pub use setting::*;
