//! Database layer: schema migrations, models, and read queries.
//! All writes happen in `app::update`; this module owns connection setup,
//! migrations, seeding, and read-side query helpers.

pub mod connection;
pub mod models;
pub mod queries;

pub use connection::{default_db_path, open};
pub use models::{Label, Priority, Project, Stats, Task};
