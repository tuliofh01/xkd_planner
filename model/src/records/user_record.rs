use serde::{Deserialize, Serialize};

use super::task_record::Task;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// User account record.
/// `password` should contain a hash, never a plaintext password.
pub struct User {
    pub id: u128,
    pub username: String,
    pub password: String,
    pub status: bool,
    pub tasks: Vec<Task>,
}

impl User {
    /// Creates a new active user with an empty task list.
    pub fn new(id: u128, username: String, password: String) -> Self {
        User {
            id,
            username,
            password,
            status: false,
            tasks: Vec::new(),
        }
    }

    /// Returns tasks that are not completed.
    pub fn active_tasks(&self) -> Vec<&Task> {
        let mut active = Vec::new();

        for task in &self.tasks {
            if !task.is_completed() {
                active.push(task);
            }
        }

        active
    }

    /// Returns completed tasks.
    pub fn completed_tasks(&self) -> Vec<&Task> {
        todo!("return tasks whose status is STATUS_COMPLETED")
    }

    /// Returns a copy safe to expose to the UI (password removed).
    pub fn redacted(&self) -> Self {
        todo!("return a clone with an empty password")
    }
}
