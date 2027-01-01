//! Tag domain types.

/// A stored tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

/// A tag with the number of tasks that use it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TagWithCount {
    pub tag: Tag,
    pub task_count: i64,
}
