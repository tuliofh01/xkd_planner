//! Task record: the in-memory shape of one to-do item.
//!
//! The `model` crate only describes data. It never touches the database,
//! because `Database` lives in the `controller` crate and `controller`
//! already depends on `models` (a reverse dependency would create a Cargo
//! cycle). SQL calls are also `async`, so persistence belongs in the service
//! layer. See `Database::create_task`.

use rand::random;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// A task starts pending and becomes completed when marked done.
pub const STATUS_PENDING: bool = false;
pub const STATUS_COMPLETED: bool = true;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// Task record for a user's daily plan.
pub struct Task {
    pub id: String,
    pub status: bool,
    pub user_id: String,
    pub title: String,
    pub description: String,
    /// Due time. Stored in SQLite as epoch-milliseconds (TEXT).
    pub deadline: Duration,
    /// Creation time. Stored in SQLite as epoch-milliseconds (TEXT).
    pub created_at: Duration,
}

impl Task {
    /// Builds a pending task in memory.
    ///
    /// This is a pure constructor: it only assigns fields and performs no
    /// I/O. The caller is responsible for minting `id` (use `generate_hash`)
    /// and stamping `created_at`, then persisting the task through the
    /// database service before returning it to the rest of the app.
    pub fn new(
        id: String,
        user_id: String,
        title: String,
        description: String,
        deadline: Duration,
        created_at: Duration,
    ) -> Self {
        Self {
            id,
            status: STATUS_PENDING,
            user_id,
            title,
            description,
            deadline,
            created_at,
        }
    }

    /// Generates a random, hash-based id.
    ///
    /// A random `u128` is hashed with SHA-256 so two tasks created close
    /// together still get different ids. The digest is rendered as 64 hex
    /// characters, which is safe to store as a TEXT primary key.
    pub fn generate_hash() -> String {
        let salt: u128 = random();
        let digest = Sha256::digest(salt.to_be_bytes());

        // Turn every byte into two hex characters, e.g. 255 -> "ff".
        let mut hex_id = String::new();
        for byte in digest {
            hex_id.push_str(&format!("{byte:02x}"));
        }

        hex_id
    }

    /// Returns true when the task is completed.
    pub fn is_completed(&self) -> bool {
        self.status == STATUS_COMPLETED
    }

    /// Marks the task as completed.
    pub fn complete(&mut self) {
        self.status = STATUS_COMPLETED;
    }
}
