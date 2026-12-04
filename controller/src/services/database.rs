use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use models::{PtimerSession, SlogRecord, Task, TimelineEntry, User};
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions, SqliteRow};

/// Thin wrapper around a `SqlitePool`. All persistence lives here.
#[derive(Debug, Clone)]
pub struct Database {
    pub pool: SqlitePool,
}

/// Resolves the SQLite URL from `misc/asset_list.json`.
///
/// `CARGO_MANIFEST_DIR` points at this crate (`controller/`), so its parent is
/// the workspace root. This keeps the path stable no matter which directory the
/// app is launched from.
pub fn resolve_database_url() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("controller crate must live inside the workspace");

    let raw = std::fs::read_to_string(root.join("misc/asset_list.json"))
        .expect("misc/asset_list.json is missing");

    let config: serde_json::Value =
        serde_json::from_str(&raw).expect("misc/asset_list.json is not valid JSON");

    let rel = config["db_path"]
        .as_str()
        .expect("misc/asset_list.json must contain a string `db_path`");

    let file = root.join(rel.trim_start_matches('/'));

    // SQLite can create the file, but not missing parent directories.
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).expect("could not create the database folder");
    }

    // `sqlite://` + absolute path -> `sqlite:///abs/path`, which sqlx accepts.
    format!("sqlite://{}", file.display())
}

impl Database {
    /// Open a SQLite connection pool.
    pub async fn connect(url: &str) -> Result<Self, sqlx::Error> {
        let db_handler: SqliteConnectOptions =
            SqliteConnectOptions::from_str(&url)?.create_if_missing(true);
        let pool = SqlitePool::connect_with(db_handler).await?;
        Ok(Self { pool })
    }

    /// Open a single-connection in-memory pool for tests.
    pub async fn in_memory() -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        Ok(Self { pool })
    }

    /// Create the application schema.
    pub async fn init(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                status INTEGER NOT NULL DEFAULT 1
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL,
                due_at TEXT,
                status TEXT NOT NULL,
                created_at TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS slog_records (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                task_id TEXT,
                message TEXT NOT NULL,
                created_at TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS ptimer_sessions (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                task_id TEXT NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS timeline_entries (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                task_id TEXT NOT NULL,
                starts_at TEXT NOT NULL,
                ends_at TEXT
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn create_user(&self, user: &User) -> Result<User, sqlx::Error> {
        todo!("INSERT INTO users, storing user.password as password_hash")
    }

    pub async fn get_user_by_username(&self, username: &str) -> Result<Option<User>, sqlx::Error> {
        todo!("SELECT ... WHERE username = ? then map_user")
    }

    pub async fn list_users(&self) -> Result<Vec<User>, sqlx::Error> {
        todo!("SELECT all users then map_user")
    }

    /// Persists a task to SQLite and returns the saved object.
    ///
    /// This is the DB-access step for task creation:
    /// 1. read config / connect happens at service startup (`resolve_database_url` + `connect`)
    /// 2. build the in-memory `Task`
    /// 3. insert, or update if the same id already exists (atomic upsert)
    /// 4. return the task
    pub async fn create_task(
        &self,
        user_id: &str,
        title: &str,
        description: &str,
        deadline: Duration,
    ) -> Result<Task, sqlx::Error> {
        let created_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();

        let task = Task::new(
            Task::generate_hash(),
            user_id.to_string(),
            title.to_string(),
            description.to_string(),
            deadline,
            created_at,
        );

        self.upsert_task(&task).await?;
        Ok(task)
    }

    /// Inserts or updates a task row. Shared by create and future setters.
    async fn upsert_task(&self, task: &Task) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO tasks (id, user_id, title, description, due_at, status, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                user_id     = excluded.user_id,
                title       = excluded.title,
                description = excluded.description,
                due_at      = excluded.due_at,
                status      = excluded.status,
                created_at  = excluded.created_at
            "#,
        )
        .bind(&task.id)
        .bind(&task.user_id)
        .bind(&task.title)
        .bind(&task.description)
        // Store durations as epoch-milliseconds TEXT to match the schema.
        .bind((task.deadline.as_millis() as u64).to_string())
        .bind(if task.status { "completed" } else { "pending" })
        .bind((task.created_at.as_millis() as u64).to_string())
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Saves the current state of an existing task object.
    pub async fn save_task(&self, task: &Task) -> Result<(), sqlx::Error> {
        self.upsert_task(task).await
    }

    /// Reads one task by id. Returns `None` when no row matches.
    pub async fn get_task(&self, id: &str) -> Result<Option<Task>, sqlx::Error> {
        let row = sqlx::query("SELECT * FROM tasks WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(row) => Ok(Some(map_task(&row)?)),
            None => Ok(None),
        }
    }

    /// Reads every task of one user, oldest first.
    pub async fn list_tasks(&self, user_id: &str) -> Result<Vec<Task>, sqlx::Error> {
        let rows = sqlx::query("SELECT * FROM tasks WHERE user_id = ? ORDER BY created_at")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

        let mut tasks = Vec::new();
        for row in &rows {
            tasks.push(map_task(row)?);
        }

        Ok(tasks)
    }

    /// Marks a task as completed in the database, then returns the updated row.
    pub async fn complete_task(&self, id: &str) -> Result<Option<Task>, sqlx::Error> {
        sqlx::query("UPDATE tasks SET status = 'completed' WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        self.get_task(id).await
    }

    pub async fn delete_task(&self, id: &str) -> Result<(), sqlx::Error> {
        todo!("DELETE FROM tasks WHERE id = ?")
    }

    pub async fn create_log(
        &self,
        user_id: &str,
        task_id: Option<&str>,
        message: &str,
    ) -> Result<SlogRecord, sqlx::Error> {
        todo!("generate an id + timestamp, INSERT, return the SlogRecord")
    }

    pub async fn list_logs(&self, user_id: &str) -> Result<Vec<SlogRecord>, sqlx::Error> {
        todo!("SELECT logs for user_id then map_log")
    }

    pub async fn start_timer(
        &self,
        user_id: &str,
        task_id: &str,
    ) -> Result<PtimerSession, sqlx::Error> {
        todo!("INSERT a session with ended_at = NULL")
    }

    pub async fn stop_timer(&self, id: &str) -> Result<Option<PtimerSession>, sqlx::Error> {
        todo!("SET ended_at to now, then get_timer")
    }

    pub async fn get_timer(&self, id: &str) -> Result<Option<PtimerSession>, sqlx::Error> {
        todo!("SELECT one session then map_timer")
    }

    pub async fn list_timers(&self, user_id: &str) -> Result<Vec<PtimerSession>, sqlx::Error> {
        todo!("SELECT sessions for user_id")
    }

    pub async fn add_timeline_entry(
        &self,
        user_id: &str,
        task_id: &str,
        starts_at: &str,
        ends_at: Option<&str>,
    ) -> Result<TimelineEntry, sqlx::Error> {
        todo!("INSERT a timeline entry, return it")
    }

    pub async fn list_timeline(&self, user_id: &str) -> Result<Vec<TimelineEntry>, sqlx::Error> {
        todo!("SELECT entries for user_id")
    }
}

// HINT: each mapper reads columns via `row.try_get("column_name")?`.
fn map_user(row: &SqliteRow) -> Result<User, sqlx::Error> {
    todo!("password <- 'password_hash'; status <- integer != 0; tasks <- Vec::new()")
}

/// Converts one database row back into a `Task`.
///
/// The table stores times as TEXT (epoch milliseconds) and status as TEXT,
/// so this function converts them back to the Rust types used by `Task`.
fn map_task(row: &SqliteRow) -> Result<Task, sqlx::Error> {
    let id: String = row.try_get("id")?;
    let user_id: String = row.try_get("user_id")?;
    let title: String = row.try_get("title")?;
    let description: String = row.try_get("description")?;
    let due_at: Option<String> = row.try_get("due_at")?;
    let status: String = row.try_get("status")?;
    let created_at: String = row.try_get("created_at")?;

    let deadline_millis: u64 = match due_at {
        Some(text) => text.parse().unwrap_or(0),
        None => 0,
    };

    let created_millis: u64 = created_at.parse().unwrap_or(0);

    return Ok(Task {
        id,
        status: status == "completed",
        user_id,
        title,
        description,
        deadline: Duration::from_millis(deadline_millis),
        created_at: Duration::from_millis(created_millis),
    });
}

fn map_log(row: &SqliteRow) -> Result<SlogRecord, sqlx::Error> {
    todo!("read all five log columns")
}

fn map_timer(row: &SqliteRow) -> Result<PtimerSession, sqlx::Error> {
    todo!("read all five session columns")
}

fn map_entry(row: &SqliteRow) -> Result<TimelineEntry, sqlx::Error> {
    todo!("read all five timeline columns")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The task writes live in this service, so the tests live here too.
    #[tokio::test]
    async fn create_task_inserts_and_save_task_updates() {
        let db = Database::in_memory().await.expect("connect to test database");
        db.init().await.expect("create schema");

        // 1. Creating a task writes a row and returns the saved object.
        let task = db
            .create_task(
                "user-1",
                "first title",
                "a description",
                Duration::from_secs(60),
            )
            .await
            .expect("create task");

        assert!(!task.is_completed());

        // 2. Saving a changed copy updates the existing row (upsert).
        let mut changed = task.clone();
        changed.title = String::from("renamed title");
        db.save_task(&changed).await.expect("save task");

        // 3. Reading it back shows the update.
        let stored = db
            .get_task(&task.id)
            .await
            .expect("read task back")
            .expect("task should exist");

        assert_eq!(stored.title, String::from("renamed title"));
        // Times are stored as whole milliseconds, so compare at millisecond precision.
        assert_eq!(stored.created_at.as_millis(), task.created_at.as_millis());
        assert_eq!(stored.deadline.as_millis(), task.deadline.as_millis());
    }
}
