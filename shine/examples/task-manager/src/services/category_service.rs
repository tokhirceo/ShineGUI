//! Category rules.

use std::rc::Rc;

use super::Clock;
use crate::{
    database::Database,
    error::{AppError, Result},
    models::{Category, CategoryInput, CategoryWithCount},
    repositories::CategoryRepository,
    utils::validation::validate_category_input,
};

pub struct CategoryService {
    repository: CategoryRepository,
    clock: Clock,
}

impl CategoryService {
    pub fn new(db: Rc<Database>, clock: Clock) -> Self {
        Self {
            repository: CategoryRepository::new(db),
            clock,
        }
    }

    pub fn create(&self, input: &CategoryInput) -> Result<Category> {
        validate_category_input(input)?;
        let id = self.repository.create(input, &self.clock.now())?;
        self.get(id)
    }

    pub fn update(&self, id: i64, input: &CategoryInput) -> Result<Category> {
        validate_category_input(input)?;
        self.repository.update(id, input)?;
        self.get(id)
    }

    /// Deletes the category; tasks that used it stay, uncategorized.
    pub fn delete(&self, id: i64) -> Result<()> {
        self.repository.delete(id)
    }

    pub fn get(&self, id: i64) -> Result<Category> {
        self.repository
            .get(id)?
            .ok_or(AppError::NotFound("Category"))
    }

    pub fn list(&self) -> Result<Vec<Category>> {
        self.repository.list()
    }

    pub fn list_with_counts(&self) -> Result<Vec<CategoryWithCount>> {
        self.repository.list_with_counts()
    }
}
