//! Input validation shared by services and forms.

use crate::{
    models::{CategoryInput, TaskInput},
    utils::date::Date,
};

pub const TITLE_MAX: usize = 120;
pub const DESCRIPTION_MAX: usize = 2000;
pub const CATEGORY_NAME_MAX: usize = 50;
pub const TAG_MAX: usize = 30;
pub const TAGS_MAX: usize = 10;

/// Field-level validation messages, keyed by form field name.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ValidationErrors {
    fields: Vec<(&'static str, String)>,
}

impl ValidationErrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, field: &'static str, message: impl Into<String>) {
        self.fields.push((field, message.into()));
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// The first message for `field`.
    pub fn get(&self, field: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(name, _)| *name == field)
            .map(|(_, message)| message.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.fields
            .iter()
            .map(|(field, message)| (*field, message.as_str()))
    }

    pub fn into_result(self) -> Result<(), Self> {
        if self.is_empty() { Ok(()) } else { Err(self) }
    }
}

/// Parses a comma-separated tag list: trims, drops empties and case-insensitive duplicates.
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for raw in text.split(',') {
        let tag = raw.trim();
        if !tag.is_empty()
            && !tags
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(tag))
        {
            tags.push(tag.to_owned());
        }
    }
    tags
}

/// `#RRGGBB` only.
pub fn is_valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Parses `#RRGGBB` into channels.
pub fn parse_color(color: &str) -> Option<(u8, u8, u8)> {
    is_valid_color(color).then(|| {
        let channel =
            |range: std::ops::Range<usize>| u8::from_str_radix(&color[range], 16).unwrap_or(0);
        (channel(1..3), channel(3..5), channel(5..7))
    })
}

fn check_date(
    errors: &mut ValidationErrors,
    field: &'static str,
    value: &Option<String>,
) -> Option<Date> {
    let text = value.as_deref()?;
    match Date::parse(text) {
        Some(date) => Some(date),
        None => {
            errors.add(field, "Use a real date as YYYY-MM-DD");
            None
        }
    }
}

pub fn validate_task_input(input: &TaskInput) -> Result<(), ValidationErrors> {
    let mut errors = ValidationErrors::new();
    let title = input.title.trim();
    if title.is_empty() {
        errors.add("title", "Title is required");
    } else if title.chars().count() > TITLE_MAX {
        errors.add(
            "title",
            format!("Title must be at most {TITLE_MAX} characters"),
        );
    }
    if input.description.chars().count() > DESCRIPTION_MAX {
        errors.add(
            "description",
            format!("Description must be at most {DESCRIPTION_MAX} characters"),
        );
    }
    let start = check_date(&mut errors, "start_date", &input.start_date);
    let due = check_date(&mut errors, "due_date", &input.due_date);
    if let (Some(start), Some(due)) = (start, due)
        && due < start
    {
        errors.add("due_date", "Due date cannot be before the start date");
    }
    if input.tags.len() > TAGS_MAX {
        errors.add("tags", format!("Use at most {TAGS_MAX} tags"));
    }
    if input.tags.iter().any(|tag| tag.chars().count() > TAG_MAX) {
        errors.add(
            "tags",
            format!("Each tag must be at most {TAG_MAX} characters"),
        );
    }
    errors.into_result()
}

pub fn validate_category_input(input: &CategoryInput) -> Result<(), ValidationErrors> {
    let mut errors = ValidationErrors::new();
    let name = input.name.trim();
    if name.is_empty() {
        errors.add("name", "Name is required");
    } else if name.chars().count() > CATEGORY_NAME_MAX {
        errors.add(
            "name",
            format!("Name must be at most {CATEGORY_NAME_MAX} characters"),
        );
    }
    if input.description.chars().count() > DESCRIPTION_MAX {
        errors.add(
            "description",
            format!("Description must be at most {DESCRIPTION_MAX} characters"),
        );
    }
    if !is_valid_color(&input.color) {
        errors.add("color", "Pick a color");
    }
    errors.into_result()
}

pub fn validate_tag_name(name: &str) -> Result<(), ValidationErrors> {
    let mut errors = ValidationErrors::new();
    let name = name.trim();
    if name.is_empty() {
        errors.add("name", "Tag name is required");
    } else if name.chars().count() > TAG_MAX {
        errors.add("name", format!("Tag must be at most {TAG_MAX} characters"));
    }
    errors.into_result()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_trimmed_and_deduplicated_case_insensitively() {
        assert_eq!(
            parse_tags(" work, Home ,work,, HOME ,x"),
            vec!["work", "Home", "x"]
        );
        assert!(parse_tags(" , ").is_empty());
    }

    #[test]
    fn colors_must_be_hex() {
        assert!(is_valid_color("#a1B2c3"));
        for bad in ["a1B2c3", "#12345", "#12345g", "#1234567", ""] {
            assert!(!is_valid_color(bad), "{bad}");
        }
        assert_eq!(parse_color("#FF8000"), Some((255, 128, 0)));
    }

    #[test]
    fn task_validation_reports_each_field() {
        let mut input = TaskInput {
            title: "  ".into(),
            ..TaskInput::default()
        };
        input.start_date = Some("2025-02-30".into());
        input.due_date = Some("2025-01-01".into());
        let errors = validate_task_input(&input).unwrap_err();
        assert_eq!(errors.get("title"), Some("Title is required"));
        assert!(errors.get("start_date").is_some());
        assert!(
            errors.get("due_date").is_none(),
            "an unparsable start date is reported once"
        );

        input.start_date = Some("2025-03-01".into());
        input.title = "ok".into();
        let errors = validate_task_input(&input).unwrap_err();
        assert!(errors.get("due_date").unwrap().contains("before"));
    }
}
