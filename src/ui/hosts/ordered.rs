//! The ordered registry behind every host: items sorted by canonical order,
//! then by insertion, with unique ids.

use super::{HostError, Owner};

/// An item a host can hold.
pub(in crate::ui) trait Keyed {
    /// The id, unique inside one host (or menu section).
    fn id(&self) -> &'static str;
    /// Who registered the item.
    fn owner(&self) -> Owner;
    /// The canonical order; lower comes first.
    fn order(&self) -> u32;
}

/// Items kept sorted by `(order, insertion sequence)`.
///
/// Equal orders keep the order of insertion, so an unranked item (order
/// `UNRANKED`) lands after every ranked one and after earlier unranked ones.
pub(in crate::ui) struct Ordered<T: Keyed> {
    items: Vec<T>,
}

impl<T: Keyed> Default for Ordered<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Keyed> Ordered<T> {
    /// An empty registry.
    pub(in crate::ui) fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Inserts `item` after every item whose order is not greater than its own.
    /// Returns the position it took.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId(id)` when an item with that id is present,
    /// whatever its owner; the registry is left unchanged.
    pub(in crate::ui) fn insert(&mut self, item: T) -> Result<usize, HostError> {
        let id = item.id();
        if self.items.iter().any(|present| present.id() == id) {
            return Err(HostError::DuplicateId(id));
        }
        let position = self
            .items
            .partition_point(|present| present.order() <= item.order());
        self.items.insert(position, item);
        Ok(position)
    }

    /// Removes every item of `owner` and returns them in their former order.
    pub(in crate::ui) fn remove_owner(&mut self, owner: Owner) -> Vec<T> {
        let (removed, kept) = std::mem::take(&mut self.items)
            .into_iter()
            .partition(|item| item.owner() == owner);
        self.items = kept;
        removed
    }

    /// The items in canonical order.
    pub(in crate::ui) fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    /// The items in canonical order, to change what is not their id, owner or order.
    pub(in crate::ui) fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.items.iter_mut()
    }

    /// How many items are registered.
    pub(in crate::ui) fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether no item is registered.
    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{HostError, Keyed, Ordered, Owner};

    #[derive(Debug, PartialEq, Eq)]
    struct Item {
        id: &'static str,
        owner: Owner,
        order: u32,
    }

    impl Keyed for Item {
        fn id(&self) -> &'static str {
            self.id
        }
        fn owner(&self) -> Owner {
            self.owner
        }
        fn order(&self) -> u32 {
            self.order
        }
    }

    fn item(id: &'static str, owner: Owner, order: u32) -> Item {
        Item { id, owner, order }
    }

    fn ids(list: &Ordered<Item>) -> Vec<&'static str> {
        list.iter().map(|present| present.id).collect()
    }

    #[test]
    fn equal_orders_keep_insertion_order_and_report_positions() {
        let mut list = Ordered::new();
        assert_eq!(list.insert(item("a", Owner::Shell, 20)), Ok(0));
        assert_eq!(list.insert(item("b", Owner::Shell, 10)), Ok(0));
        assert_eq!(list.insert(item("c", Owner::Shell, 10)), Ok(1));
        assert_eq!(ids(&list), ["b", "c", "a"]);
    }

    #[test]
    fn duplicate_id_is_refused_whatever_the_owner_and_changes_nothing() {
        let mut list = Ordered::new();
        list.insert(item("a", Owner::Shell, 10)).unwrap();
        assert_eq!(
            list.insert(item("a", Owner::Shell, 5)),
            Err(HostError::DuplicateId("a"))
        );
        assert_eq!(
            list.insert(item("a", Owner::Feature("fixture"), 5)),
            Err(HostError::DuplicateId("a"))
        );
        assert_eq!(list.len(), 1);
        assert_eq!(ids(&list), ["a"]);
    }

    #[test]
    fn remove_owner_returns_exactly_that_owners_items_in_former_order() {
        let feature = Owner::Feature("fixture");
        let mut list = Ordered::new();
        list.insert(item("s1", Owner::Shell, 10)).unwrap();
        list.insert(item("f1", feature, 20)).unwrap();
        list.insert(item("s2", Owner::Shell, 30)).unwrap();
        list.insert(item("f2", feature, 40)).unwrap();
        let removed: Vec<_> = list.remove_owner(feature).iter().map(|i| i.id).collect();
        assert_eq!(removed, ["f1", "f2"]);
        assert_eq!(ids(&list), ["s1", "s2"]);
        assert!(list.remove_owner(feature).is_empty());
        assert_eq!(ids(&list), ["s1", "s2"]);
    }

    #[test]
    fn remove_owner_on_an_empty_list_returns_nothing() {
        let mut list: Ordered<Item> = Ordered::new();
        assert!(list.remove_owner(Owner::Shell).is_empty());
    }

    #[test]
    fn unranked_items_sort_after_ranked_ones_in_insertion_order() {
        let mut list = Ordered::new();
        list.insert(item("u1", Owner::Shell, u32::MAX)).unwrap();
        list.insert(item("r", Owner::Shell, 100)).unwrap();
        list.insert(item("u2", Owner::Shell, u32::MAX)).unwrap();
        assert_eq!(ids(&list), ["r", "u1", "u2"]);
    }

    #[test]
    fn is_empty_only_before_the_first_insert_and_after_the_last_removal() {
        let mut list = Ordered::new();
        assert!(list.is_empty());
        list.insert(item("a", Owner::Shell, 1)).unwrap();
        assert!(!list.is_empty());
        list.remove_owner(Owner::Shell);
        assert!(list.is_empty());
    }
}
