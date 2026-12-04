use std::time::Duration;

use crate::services::database::Database;
use models::Task;

// HINT: handlers stay thin — only delegate to the database service.
// The View layer should never call `Database` directly.

pub async fn list(db: &Database, user_id: &str) -> Result<Vec<Task>, sqlx::Error> {
    db.list_tasks(user_id).await
}

pub async fn create(
    db: &Database,
    user_id: &str,
    title: &str,
    description: &str,
    deadline: Duration,
) -> Result<Task, sqlx::Error> {
    // The database service builds the task, saves it, then returns it.
    db.create_task(user_id, title, description, deadline).await
}

pub async fn complete(db: &Database, id: &str) -> Result<Option<Task>, sqlx::Error> {
    db.complete_task(id).await
}

pub async fn remove(db: &Database, id: &str) -> Result<(), sqlx::Error> {
    todo!("delegate to db.delete_task(id)")
}
