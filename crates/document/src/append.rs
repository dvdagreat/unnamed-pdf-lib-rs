/// Adds an item without spare room for more, because most lists have only one item.
///
/// `Vec::push` alone makes room for four, which adds up in large tables.
pub(crate) fn append<T>(list: &mut Vec<T>, item: T) {
    if list.is_empty() {
        list.reserve_exact(1);
    }
    list.push(item);
}
