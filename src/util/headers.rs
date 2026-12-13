use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

/// A set of HTTP headers.
///
/// # Names
/// - Names ignore letter case, like in HTTP. Each keeps the case it was added with.
/// - A set holds one header per name. Adding a name again replaces the header and its case.
/// - Names and values are not checked. S3 may reject an invalid one when the file is written.
///
/// # S3
/// - The object's own headers are `Content-Type`, `Cache-Control` and `Content-Encoding`.
/// - `Content-Disposition` and `Content-Language` are the object's own headers too.
/// - Any other header is stored as custom metadata. S3 receives it as `x-amz-meta-{name}`.
///
/// # Example
/// ```
/// use file_storage::Headers;
///
/// let headers = Headers::new()
///     .with_header("Content-Type", "text/plain")
///     .with_header("X-Custom", "value");
/// assert_eq!(headers.get("content-type"), Some("text/plain"));
/// assert!(headers.contains("x-custom"));
/// ```
#[must_use]
#[derive(Clone, Debug, Default)]
pub struct Headers {
    /// The headers sorted by name. Names are compared ignoring case and appear once.
    entries: Vec<(String, String)>,
}

impl Headers {
    //! Names

    /// Compares the header names, ignoring letter case.
    fn cmp_names(a: &str, b: &str) -> Ordering {
        let a = a.bytes().map(|byte| byte.to_ascii_lowercase());
        let b = b.bytes().map(|byte| byte.to_ascii_lowercase());
        a.cmp(b)
    }
}

impl Headers {
    //! Construction

    /// Creates an empty set of headers.
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl Ord for Headers {
    fn cmp(&self, other: &Self) -> Ordering {
        for ((a, x), (b, y)) in self.iter().zip(other.iter()) {
            let order: Ordering = Self::cmp_names(a, b).then_with(|| x.cmp(y));
            if order.is_ne() {
                return order;
            }
        }
        self.len().cmp(&other.len())
    }
}

impl PartialOrd for Headers {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for Headers {}

impl PartialEq for Headers {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .zip(other.iter())
                .all(|((a, x), (b, y))| a.eq_ignore_ascii_case(b) && x == y)
    }
}

impl Hash for Headers {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.len().hash(state);
        for (name, value) in self.iter() {
            name.len().hash(state);
            for byte in name.bytes() {
                byte.to_ascii_lowercase().hash(state);
            }
            value.hash(state);
        }
    }
}

impl Headers {
    //! Properties

    /// Checks if there are no headers.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Gets the number of headers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Checks if a header with the `name` is present. (case-insensitive)
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.entries
            .binary_search_by(|(n, _)| Self::cmp_names(n, name))
            .is_ok()
    }

    /// Gets the value of the header with the `name`. (case-insensitive)
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .binary_search_by(|(n, _)| Self::cmp_names(n, name))
            .ok()
            .map(|index| self.entries[index].1.as_str())
    }

    /// Iterates over the headers in order of their names.
    pub fn iter(&self) -> HeadersIter<'_> {
        HeadersIter {
            inner: self.entries.iter(),
        }
    }
}

/// An iterator over the headers in a [Headers] set.
#[must_use]
#[derive(Clone, Debug)]
pub struct HeadersIter<'a> {
    inner: std::slice::Iter<'a, (String, String)>,
}

impl<'a> Iterator for HeadersIter<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|(n, v)| (n.as_str(), v.as_str()))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl DoubleEndedIterator for HeadersIter<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner
            .next_back()
            .map(|(n, v)| (n.as_str(), v.as_str()))
    }
}

impl ExactSizeIterator for HeadersIter<'_> {}

impl std::iter::FusedIterator for HeadersIter<'_> {}

impl IntoIterator for Headers {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<(String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<'a> IntoIterator for &'a Headers {
    type Item = (&'a str, &'a str);
    type IntoIter = HeadersIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<N, V> FromIterator<(N, V)> for Headers
where
    N: Into<String>,
    V: Into<String>,
{
    fn from_iter<T: IntoIterator<Item = (N, V)>>(iter: T) -> Self {
        let mut headers: Self = Self::new();
        headers.extend(iter);
        headers
    }
}

impl<N, V> Extend<(N, V)> for Headers
where
    N: Into<String>,
    V: Into<String>,
{
    fn extend<T: IntoIterator<Item = (N, V)>>(&mut self, iter: T) {
        for (name, value) in iter {
            self.set_header(name, value);
        }
    }
}

impl Headers {
    //! Set

    /// Sets the header.
    ///
    /// # Note
    /// - A header with the same name, in any letter case, is replaced.
    pub fn set_header<N, V>(&mut self, name: N, value: V)
    where
        N: Into<String>,
        V: Into<String>,
    {
        let name: String = name.into();
        let value: String = value.into();
        match self
            .entries
            .binary_search_by(|(n, _)| Self::cmp_names(n, &name))
        {
            Ok(index) => self.entries[index] = (name, value),
            Err(index) => self.entries.insert(index, (name, value)),
        }
    }

    /// Sets the header.
    ///
    /// # Note
    /// - A header with the same name, in any letter case, is replaced.
    pub fn with_header<N, V>(mut self, name: N, value: V) -> Self
    where
        N: Into<String>,
        V: Into<String>,
    {
        self.set_header(name, value);
        self
    }

    /// Removes the header with the `name` and returns its value. (case-insensitive)
    pub fn remove_header(&mut self, name: &str) -> Option<String> {
        self.entries
            .binary_search_by(|(n, _)| Self::cmp_names(n, name))
            .ok()
            .map(|index| self.entries.remove(index).1)
    }

    /// Removes all headers.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use crate::Headers;

    fn hash_of(headers: &Headers) -> u64 {
        let mut hasher: DefaultHasher = DefaultHasher::new();
        headers.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn empty() {
        let headers: Headers = Headers::new();
        assert!(headers.is_empty());
        assert_eq!(headers.len(), 0);
        assert_eq!(headers.get("Content-Type"), None);
    }

    #[test]
    fn get_ignores_case() {
        let headers: Headers = Headers::new().with_header("Content-Type", "text/plain");
        assert_eq!(headers.get("content-type"), Some("text/plain"));
        assert_eq!(headers.get("CONTENT-TYPE"), Some("text/plain"));
    }

    #[test]
    fn adding_a_name_again_replaces_it() {
        let headers: Headers = Headers::new().with_header("A", "1").with_header("a", "2");
        let entries: Vec<(&str, &str)> = headers.iter().collect();
        assert_eq!(entries, vec![("a", "2")]);
    }

    #[test]
    fn iter_keeps_case_and_sorts_ignoring_case() {
        let mut headers: Headers = Headers::new();
        headers.set_header("B", "2");
        headers.set_header("a", "1");
        let entries: Vec<(&str, &str)> = headers.iter().collect();
        assert_eq!(entries, vec![("a", "1"), ("B", "2")]);
    }

    #[test]
    fn eq_ord_and_hash_ignore_case_and_order() {
        let first: Headers = Headers::new().with_header("A", "1").with_header("b", "2");
        let second: Headers = Headers::new().with_header("B", "2").with_header("a", "1");
        assert_eq!(first, second);
        assert_eq!(first.cmp(&second), Ordering::Equal);
        assert_eq!(hash_of(&first), hash_of(&second));
    }

    #[test]
    fn eq_compares_values_exactly() {
        let first: Headers = Headers::new().with_header("A", "x");
        let second: Headers = Headers::new().with_header("A", "X");
        assert_ne!(first, second);
    }

    #[test]
    fn ord_compares_names_ignoring_case_then_values_then_length() {
        let a1: Headers = Headers::new().with_header("a", "1");
        let a2: Headers = Headers::new().with_header("A", "2");
        let b1: Headers = Headers::new().with_header("B", "1");
        let a1_b1: Headers = a1.clone().with_header("b", "1");

        assert!(a1 < b1);
        assert!(a1 < a2);
        assert!(a1 < a1_b1);
        assert!(a1_b1 < a2);
        assert!(Headers::new() < a1);
    }

    #[test]
    fn contains_remove_clear_and_collections() {
        let mut headers: Headers = [("B", "2"), ("a", "1"), ("A", "3")].into_iter().collect();
        assert!(headers.contains("a"));
        assert!(headers.contains("b"));
        assert!(!headers.contains("c"));
        assert_eq!(headers.get("a"), Some("3"));

        let borrowed: Vec<(&str, &str)> = (&headers).into_iter().collect();
        assert_eq!(borrowed, [("A", "3"), ("B", "2")]);
        assert_eq!(
            headers.iter().rev().collect::<Vec<_>>(),
            [("B", "2"), ("A", "3")]
        );

        headers.extend([("c", "4")]);
        assert_eq!(headers.remove_header("C"), Some("4".to_string()));
        assert_eq!(headers.remove_header("missing"), None);

        let owned: Vec<(String, String)> = headers.clone().into_iter().collect();
        assert_eq!(
            owned,
            [
                ("A".to_string(), "3".to_string()),
                ("B".to_string(), "2".to_string())
            ]
        );

        headers.clear();
        assert!(headers.is_empty());
    }
}
