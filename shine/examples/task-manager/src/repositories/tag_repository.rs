//! Persistence for tags and the task–tag links.

use std::rc::Rc;

use rusqlite::{Connection, params};

use crate::{
    database::Database,
    error::{AppError, Result},
    models::{Tag, TagWithCount},
};

pub struct TagRepository {
    db: Rc<Database>,
}

/// Replaces the tags of `task_id` with `names`, creating missing tags. Runs inside the
/// caller's transaction.
pub(super) fn replace_task_tags(conn: &Connection, task_id: i64, names: &[String]) -> Result<()> {
    conn.execute("DELETE FROM task_tags WHERE task_id = ?1", [task_id])?;
    for name in names {
        conn.execute(
            "INSERT OR IGNORE INTO tags (name) VALUES (?1)",
            [name.trim()],
        )?;
        let tag_id: i64 = conn.query_row(
            "SELECT id FROM tags WHERE name = ?1",
            [name.trim()],
            |row| row.get(0),
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO task_tags (task_id, tag_id) VALUES (?1, ?2)",
            params![task_id, tag_id],
        )?;
    }
    Ok(())
}

impl TagRepository {
    pub fn new(db: Rc<Database>) -> Self {
        Self { db }
    }

    pub fn create(&self, name: &str) -> Result<i64> {
        let conn = self.db.conn();
        conn.execute("INSERT INTO tags (name) VALUES (?1)", [name.trim()])?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<()> {
        let changed = self.db.conn().execute(
            "UPDATE tags SET name = ?1 WHERE id = ?2",
            params![name.trim(), id],
        )?;
        if changed == 0 {
            Err(AppError::NotFound("Tag"))
        } else {
            Ok(())
        }
    }

    /// Deletes a tag and its links; the tasks themselves are untouched.
    pub fn delete(&self, id: i64) -> Result<()> {
        let changed = self
            .db
            .conn()
            .execute("DELETE FROM tags WHERE id = ?1", [id])?;
        if changed == 0 {
            Err(AppError::NotFound("Tag"))
        } else {
            Ok(())
        }
    }

    pub fn get(&self, id: i64) -> Result<Option<Tag>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare("SELECT id, name FROM tags WHERE id = ?1")?;
        let mut rows = statement.query_map([id], |row| {
            Ok(Tag {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    pub fn list_with_counts(&self) -> Result<Vec<TagWithCount>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(
            "SELECT g.id, g.name, (SELECT COUNT(*) FROM task_tags tt WHERE tt.tag_id = g.id) \
             FROM tags g ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(TagWithCount {
                tag: Tag {
                    id: row.get(0)?,
                    name: row.get(1)?,
                },
                task_count: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
}
