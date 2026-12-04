//! Controller and service crate for xkdPlanner.
//!
//! Exposes handlers, persistence/services, and shared application state for the Tauri view.

// HINT: skeleton bodies are `todo!()`, so unused-parameter/dead-code warnings
// are expected. Remove this attribute once the implementation is complete.
#![allow(unused_variables, dead_code)]

pub mod controllers;
pub mod services;

pub use models::{
    DailyCollection, PtimerCollection, PtimerSession, SlogRecord, Task, TimelineCollection,
    TimelineEntry, User,
};
pub use services::authentication::Authentication;
pub use services::database::Database;

/// Shared application state, handed to Tauri commands through `tauri::State`.
#[derive(Clone)]
/// Shared application services managed by Tauri state.
pub struct AppServices {
    pub db: Database,
    pub auth: Authentication,
}

impl AppServices {
    // HINT: Database::connect(url), db.init(), then Authentication::new(db.clone()).
    /// Connects to the database (path from `misc/asset_list.json`), initializes
    /// the schema, and builds the services.
    pub async fn new() -> Result<Self, sqlx::Error> {
        let url = services::database::resolve_database_url();
        Self::new_with_url(&url).await
    }

    /// Same as `new`, but with an explicit database URL (used by tests).
    pub async fn new_with_url(url: &str) -> Result<Self, sqlx::Error> {
        let db = Database::connect(url).await?;
        db.init().await?;

        Ok(Self {
            auth: Authentication::new(db.clone()),
            db,
        })
    }

    /// Builds services from an existing database handle.
    pub fn from(db: Database) -> Self {
        Self {
            auth: Authentication::new(db.clone()),
            db,
        }
    }
}
