use crate::solr::{SchemaInfo, TopTerm};
use crate::ui::components::TextInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaCategory {
    Fields,
    DynamicFields,
    FieldTypes,
    CopyFields,
}

impl SchemaCategory {
    pub fn next(self) -> Self {
        match self {
            SchemaCategory::Fields => SchemaCategory::DynamicFields,
            SchemaCategory::DynamicFields => SchemaCategory::FieldTypes,
            SchemaCategory::FieldTypes => SchemaCategory::CopyFields,
            SchemaCategory::CopyFields => SchemaCategory::Fields,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SchemaCategory::Fields => "Fields",
            SchemaCategory::DynamicFields => "Dynamic Fields",
            SchemaCategory::FieldTypes => "Field Types",
            SchemaCategory::CopyFields => "Copy Fields",
        }
    }
}

#[derive(Debug, Clone)]
pub enum SchemaListItem {
    Field(usize),
    DynamicField(usize),
    FieldType(usize),
    CopyField(usize),
}

#[derive(Debug, Clone)]
pub struct SchemaState {
    pub schema: Option<SchemaInfo>,
    pub category: SchemaCategory,
    pub filter: TextInput,
    pub filtering: bool,
    pub selected_idx: usize,
    pub detail_scroll: u16,
    pub top_terms: Vec<TopTerm>,
    pub top_terms_field: Option<String>,
    pub loading_terms: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for SchemaState {
    fn default() -> Self {
        Self {
            schema: None,
            category: SchemaCategory::Fields,
            filter: TextInput::new(""),
            filtering: false,
            selected_idx: 0,
            detail_scroll: 0,
            top_terms: Vec::new(),
            top_terms_field: None,
            loading_terms: false,
            loading: false,
            error: None,
        }
    }
}

impl SchemaState {
    pub fn filtered_items(&self) -> Vec<(SchemaListItem, String, String)> {
        let Some(schema) = &self.schema else {
            return Vec::new();
        };
        let q = self.filter.value.trim().to_lowercase();
        let mut out = Vec::new();
        match self.category {
            SchemaCategory::Fields => {
                for (i, f) in schema.fields.iter().enumerate() {
                    if q.is_empty()
                        || f.name.to_lowercase().contains(&q)
                        || f.field_type.to_lowercase().contains(&q)
                    {
                        out.push((SchemaListItem::Field(i), f.name.clone(), f.field_type.clone()));
                    }
                }
            }
            SchemaCategory::DynamicFields => {
                for (i, f) in schema.dynamic_fields.iter().enumerate() {
                    if q.is_empty()
                        || f.name.to_lowercase().contains(&q)
                        || f.field_type.to_lowercase().contains(&q)
                    {
                        out.push((
                            SchemaListItem::DynamicField(i),
                            f.name.clone(),
                            f.field_type.clone(),
                        ));
                    }
                }
            }
            SchemaCategory::FieldTypes => {
                for (i, ft) in schema.field_types.iter().enumerate() {
                    if q.is_empty()
                        || ft.name.to_lowercase().contains(&q)
                        || ft.class_name.to_lowercase().contains(&q)
                    {
                        let short = ft
                            .class_name
                            .rsplit('.')
                            .next()
                            .unwrap_or(&ft.class_name)
                            .to_string();
                        out.push((SchemaListItem::FieldType(i), ft.name.clone(), short));
                    }
                }
            }
            SchemaCategory::CopyFields => {
                for (i, cf) in schema.copy_fields.iter().enumerate() {
                    let label = format!("{} -> {}", cf.source, cf.dest);
                    if q.is_empty() || label.to_lowercase().contains(&q) {
                        out.push((SchemaListItem::CopyField(i), label, String::new()));
                    }
                }
            }
        }
        out
    }

    pub fn selected_field_name(&self) -> Option<String> {
        let items = self.filtered_items();
        let (item, _, _) = items.get(self.selected_idx)?;
        let schema = self.schema.as_ref()?;
        match item {
            SchemaListItem::Field(i) => schema.fields.get(*i).map(|f| f.name.clone()),
            _ => None,
        }
    }
}
