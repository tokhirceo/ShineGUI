//! Tag rules.

use std::rc::Rc;

use crate::{
    database::Database,
    error::{AppError, Result},
    models::{Tag, TagWithCount},
    repositories::TagRepository,
    utils::validation::validate_tag_name,
};

pub struct TagService {
    repository: TagRepository,
}

impl TagService {
    pub fn new(db: Rc<Database>) -> Self {
        Self {
            repository: TagRepository::new(db),
        }
    }

    pub fn create(&self, name: &str) -> Result<Tag> {
        validate_tag_name(name)?;
        let id = self.repository.create(name)?;
        self.repository.get(id)?.ok_or(AppError::NotFound("Tag"))
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<Tag> {
        validate_tag_name(name)?;
        self.repository.rename(id, name)?;
        self.repository.get(id)?.ok_or(AppError::NotFound("Tag"))
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.repository.delete(id)
    }

    pub fn list_with_counts(&self) -> Result<Vec<TagWithCount>> {
        self.repository.list_with_counts()
    }
}
