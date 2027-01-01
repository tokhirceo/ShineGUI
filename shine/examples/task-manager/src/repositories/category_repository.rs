//! Persistence for categories.

use std::rc::Rc;

use rusqlite::{Row, params};

use crate::{
    database::Database,
    error::{AppError, Result},
    models::{Category, CategoryInput, CategoryWithCount},
};

pub struct CategoryRepository {
    db: Rc<Database>,
}

fn map_category(row: &Row<'_>) -> rusqlite::Result<Category> {
    Ok(Category {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        color: row.get(3)?,
        created_at: row.get(4)?,
    })
}

impl CategoryRepository {
    pub fn new(db: Rc<Database>) -> Self {
        Self { db }
    }

    pub fn create(&self, input: &CategoryInput, now: &str) -> Result<i64> {
        let conn = self.db.conn();
        conn.execute(
            "INSERT INTO categories (name, description, color, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![input.name.trim(), input.description, input.color, now],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update(&self, id: i64, input: &CategoryInput) -> Result<()> {
        let changed = self.db.conn().execute(
            "UPDATE categories SET name = ?1, description = ?2, color = ?3 WHERE id = ?4",
            params![input.name.trim(), input.description, input.color, id],
        )?;
        if changed == 0 {
            Err(AppError::NotFound("Category"))
        } else {
            Ok(())
        }
    }

    /// Deletes a category; its tasks stay, without a category (`ON DELETE SET NULL`).
    pub fn delete(&self, id: i64) -> Result<()> {
        let changed = self
            .db
            .conn()
            .execute("DELETE FROM categories WHERE id = ?1", [id])?;
        if changed == 0 {
            Err(AppError::NotFound("Category"))
        } else {
            Ok(())
        }
    }

    pub fn get(&self, id: i64) -> Result<Option<Category>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(
            "SELECT id, name, description, color, created_at FROM categories WHERE id = ?1",
        )?;
        Ok(statement
            .query_map([id], map_category)?
            .next()
            .transpose()?)
    }

    pub fn list(&self) -> Result<Vec<Category>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(
            "SELECT id, name, description, color, created_at FROM categories ORDER BY name COLLATE NOCASE",
        )?;
        Ok(statement
            .query_map([], map_category)?
            .collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn list_with_counts(&self) -> Result<Vec<CategoryWithCount>> {
        let conn = self.db.conn();
        let mut statement = conn.prepare(
            "SELECT c.id, c.name, c.description, c.color, c.created_at, \
             (SELECT COUNT(*) FROM tasks t WHERE t.category_id = c.id) \
             FROM categories c ORDER BY c.name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(CategoryWithCount {
                category: map_category(row)?,
                task_count: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }
}
