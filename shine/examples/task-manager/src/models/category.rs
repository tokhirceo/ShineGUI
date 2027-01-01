//! Category domain types.

/// A stored category.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub description: String,
    /// `#RRGGBB`.
    pub color: String,
    pub created_at: String,
}

/// The editable part of a category.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CategoryInput {
    pub name: String,
    pub description: String,
    pub color: String,
}

impl Default for CategoryInput {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            color: String::from("#3B82F6"),
        }
    }
}

impl From<&Category> for CategoryInput {
    fn from(category: &Category) -> Self {
        Self {
            name: category.name.clone(),
            description: category.description.clone(),
            color: category.color.clone(),
        }
    }
}

/// A category with the number of tasks that use it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CategoryWithCount {
    pub category: Category,
    pub task_count: i64,
}
