use crate::engine::{StyleId, StyleRule};
use std::collections::HashMap;

/// Ordering strategy for style buckets inside [`ClassStyleIndex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassStyleOrder {
    /// Sorts base rules before `@media` rules, breaking ties by ascending [`StyleId`].
    MediaThenId,
    /// Sorts strictly by ascending [`StyleId`].
    IdOnly,
}

/// Pre-sorted `class_name -> Vec<StyleId>` index for O(1) bucket lookup and O(k) iteration.
#[derive(Debug, Clone)]
pub struct ClassStyleIndex {
    order: ClassStyleOrder,
    buckets: HashMap<String, Vec<StyleId>>,
}

impl ClassStyleIndex {
    #[must_use]
    pub fn new(order: ClassStyleOrder) -> Self {
        Self {
            order,
            buckets: HashMap::new(),
        }
    }

    /// Returns the pre-sorted [`StyleId`] slice registered for `class_name`.
    #[must_use]
    pub fn ids_for_class(&self, class_name: &str) -> &[StyleId] {
        self.buckets.get(class_name).map_or(&[], Vec::as_slice)
    }

    /// Incrementally updates the index after inserting or overwriting `style_id` in `styles`.
    pub fn upsert(
        &mut self,
        style_id: StyleId,
        previous_class: Option<&str>,
        new_class: &str,
        styles: &HashMap<StyleId, StyleRule>,
    ) {
        let class_changed = previous_class != Some(new_class);
        if class_changed && let Some(old_class) = previous_class {
            self.remove_from_bucket(old_class, style_id);
        }

        let bucket = self.buckets.entry(new_class.to_owned()).or_default();
        let inserted = if bucket.contains(&style_id) {
            false
        } else {
            bucket.push(style_id);
            true
        };

        if inserted || self.order == ClassStyleOrder::MediaThenId {
            Self::sort_bucket(bucket, self.order, styles);
        }
    }

    fn remove_from_bucket(&mut self, class_name: &str, style_id: StyleId) {
        if let Some(bucket) = self.buckets.get_mut(class_name) {
            bucket.retain(|&id| id != style_id);
            if bucket.is_empty() {
                self.buckets.remove(class_name);
            }
        }
    }

    fn sort_bucket(
        bucket: &mut [StyleId],
        order: ClassStyleOrder,
        styles: &HashMap<StyleId, StyleRule>,
    ) {
        match order {
            ClassStyleOrder::MediaThenId => {
                bucket.sort_unstable_by_key(|id| {
                    let has_media = styles.get(id).is_some_and(rule_has_media);
                    (u8::from(has_media), id.0)
                });
            }
            ClassStyleOrder::IdOnly => {
                bucket.sort_unstable_by_key(|id| id.0);
            }
        }
    }
}

const fn rule_has_media(rule: &StyleRule) -> bool {
    rule.media_theme.is_some() || rule.media_min_width.is_some() || rule.media_max_width.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rule(class_name: &str, media_theme: Option<&str>) -> StyleRule {
        StyleRule {
            class_name: String::from(class_name),
            media_theme: media_theme.map(String::from),
            ..StyleRule::default()
        }
    }

    fn upsert_rule(
        styles: &mut HashMap<StyleId, StyleRule>,
        index: &mut ClassStyleIndex,
        id: StyleId,
        rule: StyleRule,
    ) {
        let new_class = rule.class_name.clone();
        let prev_class = styles.insert(id, rule).map(|prev| prev.class_name);
        index.upsert(id, prev_class.as_deref(), &new_class, styles);
    }

    #[test]
    fn sorts_media_then_id_and_id_only_deterministically() {
        let mut styles = HashMap::new();
        let mut media_index = ClassStyleIndex::new(ClassStyleOrder::MediaThenId);
        let mut id_index = ClassStyleIndex::new(ClassStyleOrder::IdOnly);

        let entries = [
            (StyleId(10), make_rule("card", Some("dark"))),
            (StyleId(30), make_rule("card", None)),
            (StyleId(5), make_rule("card", Some("light"))),
            (StyleId(20), make_rule("card", None)),
        ];
        for (id, rule) in entries {
            let new_class = rule.class_name.clone();
            let prev_class = styles.insert(id, rule).map(|prev| prev.class_name);
            media_index.upsert(id, prev_class.as_deref(), &new_class, &styles);
            id_index.upsert(id, prev_class.as_deref(), &new_class, &styles);
        }

        assert_eq!(
            media_index.ids_for_class("card"),
            &[StyleId(20), StyleId(30), StyleId(5), StyleId(10)]
        );
        assert_eq!(
            id_index.ids_for_class("card"),
            &[StyleId(5), StyleId(10), StyleId(20), StyleId(30)]
        );
        assert_eq!(media_index.ids_for_class("missing"), &[]);
    }

    #[test]
    fn handles_overwrite_with_class_change_and_media_flag_toggle() {
        let mut styles = HashMap::new();
        let mut index = ClassStyleIndex::new(ClassStyleOrder::MediaThenId);

        upsert_rule(&mut styles, &mut index, StyleId(1), make_rule("old", None));
        upsert_rule(
            &mut styles,
            &mut index,
            StyleId(2),
            make_rule("target", Some("dark")),
        );
        upsert_rule(
            &mut styles,
            &mut index,
            StyleId(3),
            make_rule("target", None),
        );
        assert_eq!(index.ids_for_class("old"), &[StyleId(1)]);
        assert_eq!(index.ids_for_class("target"), &[StyleId(3), StyleId(2)]);

        // Overwrite StyleId(1) from "old" -> "target" (base rule)
        upsert_rule(
            &mut styles,
            &mut index,
            StyleId(1),
            make_rule("target", None),
        );
        assert_eq!(index.ids_for_class("old"), &[]);
        assert_eq!(
            index.ids_for_class("target"),
            &[StyleId(1), StyleId(3), StyleId(2)]
        );

        // Overwrite StyleId(1) in-place to become a @media rule -> must re-sort after StyleId(3)
        upsert_rule(
            &mut styles,
            &mut index,
            StyleId(1),
            make_rule("target", Some("light")),
        );
        assert_eq!(
            index.ids_for_class("target"),
            &[StyleId(3), StyleId(1), StyleId(2)]
        );
    }
}
