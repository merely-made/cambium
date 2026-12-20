use alloc::vec::{Drain, Vec};

use crate::ViewElement;

pub trait ElementSplice<Element: ViewElement> {
    fn with_scratch<R>(&mut self, f: impl FnOnce(&mut AppendVec<Element>) -> R) -> R;
    fn insert(&mut self, element: Element);
    fn mutate<R>(&mut self, f: impl FnOnce(Element::Mut<'_>) -> R) -> R;
    fn skip(&mut self, n: usize);
    fn index(&self) -> usize;
    fn delete<R>(&mut self, f: impl FnOnce(Element::Mut<'_>) -> R) -> R;
    fn hoist_pending(&mut self, n: usize) -> bool {
        let _ = n;
        false
    }
    fn extract_pending(&mut self) -> Option<Element> {
        None
    }
    fn adopt_pending(&mut self, element: Element) -> Result<(), Element> {
        Err(element)
    }
}

#[derive(Debug)]
pub struct AppendVec<T> {
    inner: Vec<T>,
}

impl<T> AppendVec<T> {
    #[must_use]
    pub fn into_inner(self) -> Vec<T> {
        self.inner
    }
    pub fn push(&mut self, item: T) {
        self.inner.push(item);
    }
    pub fn drain(&mut self) -> Drain<'_, T> {
        self.inner.drain(..)
    }
    pub fn index(&self) -> usize {
        self.inner.len()
    }
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl<T> From<Vec<T>> for AppendVec<T> {
    fn from(inner: Vec<T>) -> Self {
        Self { inner }
    }
}

impl<T> Default for AppendVec<T> {
    fn default() -> Self {
        Self {
            inner: Vec::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AppendVec, ElementSplice};
    use crate::ViewElement;

    #[derive(Debug, PartialEq)]
    struct TestElement(u8);

    impl ViewElement for TestElement {
        type Mut<'a> = &'a mut Self;
    }

    struct MinimalSplice;

    impl ElementSplice<TestElement> for MinimalSplice {
        fn with_scratch<R>(&mut self, f: impl FnOnce(&mut AppendVec<TestElement>) -> R) -> R {
            f(&mut AppendVec::default())
        }

        fn insert(&mut self, _element: TestElement) {}

        fn mutate<R>(&mut self, _f: impl FnOnce(&mut TestElement) -> R) -> R {
            unreachable!()
        }

        fn skip(&mut self, _n: usize) {}

        fn index(&self) -> usize {
            0
        }

        fn delete<R>(&mut self, _f: impl FnOnce(&mut TestElement) -> R) -> R {
            unreachable!()
        }
    }

    #[test]
    fn move_extensions_default_to_unsupported_without_consuming_elements() {
        let mut splice = MinimalSplice;

        assert!(!splice.hoist_pending(1));
        assert_eq!(splice.extract_pending(), None);
        assert_eq!(splice.adopt_pending(TestElement(7)), Err(TestElement(7)));
    }
}
