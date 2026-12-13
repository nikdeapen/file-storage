use std::ops::{Bound, RangeBounds};

/// A range of bytes in a file.
#[must_use]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub(crate) struct ByteRange {
    start: u64,
    end: Option<u64>,
}

impl ByteRange {
    //! Construction

    /// Creates the [ByteRange] from the `range`.
    pub(crate) fn from_bounds<R>(range: &R) -> Self
    where
        R: RangeBounds<u64>,
    {
        let start: u64 = match range.start_bound() {
            Bound::Included(start) => *start,
            Bound::Excluded(&u64::MAX) => {
                return Self {
                    start: u64::MAX,
                    end: Some(0),
                };
            }
            Bound::Excluded(start) => start + 1,
            Bound::Unbounded => 0,
        };
        let end: Option<u64> = match range.end_bound() {
            Bound::Included(&u64::MAX) => None,
            Bound::Included(end) => Some(end + 1),
            Bound::Excluded(end) => Some(*end),
            Bound::Unbounded => None,
        };
        Self { start, end }
    }
}

impl ByteRange {
    //! Properties

    /// Gets the first byte.
    pub(crate) fn start(&self) -> u64 {
        self.start
    }

    /// Gets the number of bytes.
    ///
    /// # Note
    /// - It is `None` for a range to the end of the file.
    pub(crate) fn len(&self) -> Option<u64> {
        self.end.map(|end| end.saturating_sub(self.start))
    }
}

#[cfg(test)]
mod tests {
    use super::ByteRange;
    use std::ops::Bound;

    /// A range as its start and end bounds.
    type Bounds = (Bound<u64>, Bound<u64>);

    /// Creates the [ByteRange] from the `start` and `end`.
    fn range(start: u64, end: Option<u64>) -> ByteRange {
        ByteRange { start, end }
    }

    #[test]
    fn from_bounds() {
        let test_cases: [(Bounds, ByteRange); 7] = [
            ((Bound::Unbounded, Bound::Unbounded), range(0, None)),
            ((Bound::Included(2), Bound::Excluded(5)), range(2, Some(5))),
            ((Bound::Excluded(2), Bound::Included(5)), range(3, Some(6))),
            ((Bound::Included(2), Bound::Unbounded), range(2, None)),
            (
                (Bound::Unbounded, Bound::Included(u64::MAX)),
                range(0, None),
            ),
            (
                (Bound::Included(u64::MAX), Bound::Included(u64::MAX)),
                range(u64::MAX, None),
            ),
            (
                (Bound::Excluded(u64::MAX), Bound::Unbounded),
                range(u64::MAX, Some(0)),
            ),
        ];
        for (bounds, expected) in test_cases {
            assert_eq!(ByteRange::from_bounds(&bounds), expected, "{bounds:?}");
        }
    }

    #[test]
    fn len() {
        let test_cases: [(Bounds, Option<u64>); 6] = [
            ((Bound::Included(2), Bound::Excluded(5)), Some(3)),
            ((Bound::Included(5), Bound::Excluded(5)), Some(0)),
            ((Bound::Included(5), Bound::Excluded(2)), Some(0)),
            ((Bound::Included(2), Bound::Unbounded), None),
            ((Bound::Unbounded, Bound::Included(u64::MAX)), None),
            ((Bound::Excluded(u64::MAX), Bound::Unbounded), Some(0)),
        ];
        for (bounds, expected) in test_cases {
            assert_eq!(
                ByteRange::from_bounds(&bounds).len(),
                expected,
                "{bounds:?}"
            );
        }
    }
}
