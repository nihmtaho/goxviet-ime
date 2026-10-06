//! Raw Input Buffer - Fixed-size buffer for keystroke history
//!
//! This module implements a memory-efficient fixed-size buffer to store raw keystroke
//! history for ESC restore functionality. It replaces the previous Vec<(u16, bool)>
//! implementation to provide:
//! - Bounded memory usage (no heap reallocation)
//! - Better cache locality (array-backed storage)
//! - Reduced memory fragmentation
//! - O(1) push/pop/clear operations
//!
//! Based on reference implementation architecture principles
//!
//! # Memory Layout
//! - Fixed array: 64 * (u16 + bool + bool + padding) ≈ 256 bytes
//! - Total struct size with len: ~264 bytes
//! - Stack-allocated, no heap usage
//!
//! # Performance Characteristics
//! - Push: O(1) when not full, O(n) when full (shift required)
//! - Pop: O(1)
//! - Clear: O(1)
//! - Iteration: O(n) with zero allocation

/// Maximum capacity for raw input buffer
///
/// This limits the maximum word length that can be restored via ESC.
/// 64 keystrokes is sufficient for:
/// - Most Vietnamese words (typically 3-10 characters)
/// - Compound words (up to 20-30 characters)
/// - Edge cases with extended typing before word boundary
const RAW_INPUT_CAPACITY: usize = 64;

/// Fixed-size bounded buffer for raw keystroke history
///
/// Stores (key, caps, shift) triples representing the original keystrokes before
/// Vietnamese transformation. Used for ESC restore functionality.
///
/// When buffer reaches capacity, oldest elements are shifted out to make room.
/// This is appropriate for Vietnamese IME since:
/// - Words are typically short (< 20 characters)
/// - Buffer is cleared on word boundaries (space, punctuation, Enter)
/// - Capacity overflow is rare in normal typing
///
/// # Thread Safety
/// Not thread-safe. Should be owned by a single IME engine instance.
#[derive(Debug, Clone)]
pub struct RawInputBuffer {
    /// Fixed-size array for keystroke data
    /// Each entry stores (key: u16, caps: bool, shift: bool)
    /// Data is stored contiguously from index 0 to len-1
    data: [(u16, bool, bool); RAW_INPUT_CAPACITY],
    /// Current number of elements in buffer
    /// Always <= RAW_INPUT_CAPACITY
    len: usize,
}

impl Default for RawInputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl RawInputBuffer {
    /// Create a new empty buffer
    ///
    /// # Performance
    /// This is a cheap O(1) operation - the array is zero-initialized by Rust.
    #[inline]
    pub fn new() -> Self {
        Self {
            data: [(0, false, false); RAW_INPUT_CAPACITY],
            len: 0,
        }
    }

    /// Push a new keystroke to the buffer
    ///
    /// If buffer is at capacity, oldest elements are shifted out to make room.
    /// This ensures we always keep the most recent keystrokes.
    ///
    /// # Arguments
    /// * `key` - Key code (e.g., 'a' = 97, 's' = 115, 'f' = 102)
    /// * `caps` - Whether Caps Lock was active
    /// * `shift` - Whether Shift was active (preserves symbol identity for restore)
    ///
    /// # Performance
    /// - O(1) when buffer not full (simple array write)
    /// - O(n) when buffer full (requires shift, but capacity is small at 64)
    /// - In practice, shifting 64 elements is ~100-200 CPU cycles on modern hardware
    #[inline]
    pub fn push(&mut self, key: u16, caps: bool, shift: bool) {
        if self.len < RAW_INPUT_CAPACITY {
            // Buffer not full - fast path
            unsafe {
                // SAFETY: self.len < RAW_INPUT_CAPACITY is checked above
                *self.data.get_unchecked_mut(self.len) = (key, caps, shift);
            }
            self.len += 1;
        } else {
            // Buffer full - shift left and append at end
            // This discards the oldest element
            // copy_within is optimized by LLVM to use memcpy/memmove
            self.data.copy_within(1..RAW_INPUT_CAPACITY, 0);
            self.data[RAW_INPUT_CAPACITY - 1] = (key, caps, shift);
            // len stays at capacity
        }
    }

    /// Remove the last keystroke from the buffer
    ///
    /// Returns the removed (key, caps, shift) triple, or None if buffer is empty.
    ///
    /// # Performance
    /// O(1) - simple array access and counter decrement
    #[inline]
    pub fn pop(&mut self) -> Option<(u16, bool, bool)> {
        if self.len == 0 {
            return None;
        }

        self.len -= 1;
        Some(self.data[self.len])
    }

    /// Get the current length of the buffer
    ///
    /// Returns number of keystrokes currently stored (0 to RAW_INPUT_CAPACITY).
    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Check if the buffer is empty
    ///
    /// Returns true if no keystrokes are stored.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Clear all elements from the buffer
    ///
    /// This is O(1) - we don't need to zero memory, just reset the length counter.
    /// The old data remains in the array but is logically inaccessible.
    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Get a Vec copy of the current buffer contents
    ///
    /// This creates a temporary Vec for compatibility with existing code.
    /// Prefer using `iter()` for zero-allocation access.
    ///
    /// # Performance Note
    /// This allocates a Vec on the heap, so avoid calling in hot paths like
    /// keystroke processing. Use `iter()` instead for zero-allocation iteration.
    ///
    /// # Example
    /// ```ignore
    /// let buf = RawInputBuffer::new();
    /// // ... add some keystrokes ...
    /// let snapshot = buf.as_slice(); // Heap allocation here
    /// ```
    #[inline]
    pub fn as_slice(&self) -> Vec<(u16, bool, bool)> {
        // Early return for empty buffer - avoid allocation
        if self.len == 0 {
            return Vec::new();
        }

        // Use exact capacity to avoid over-allocation
        let mut result = Vec::with_capacity(self.len);
        result.extend_from_slice(&self.data[..self.len]);
        result
    }

    /// Borrow the live entries directly for crate-internal, allocation-free access.
    #[inline]
    pub(crate) fn as_slice_ref(&self) -> &[(u16, bool, bool)] {
        &self.data[..self.len]
    }

    /// Iterate over buffer contents in order (oldest to newest)
    ///
    /// Zero-allocation iterator for read-only access.
    /// This is the preferred way to access buffer contents in performance-critical code.
    ///
    /// # Example
    /// ```ignore
    /// for (key, caps, shift) in buf.iter() {
    ///     // Process each keystroke without allocation
    /// }
    /// ```
    #[inline]
    pub fn iter(&self) -> RawInputIterator<'_> {
        RawInputIterator {
            buffer: self,
            index: 0,
        }
    }

    /// Get capacity of the buffer
    ///
    /// Always returns RAW_INPUT_CAPACITY (64).
    #[inline]
    pub fn capacity(&self) -> usize {
        RAW_INPUT_CAPACITY
    }
}

/// Iterator over RawInputBuffer contents
///
/// Provides zero-allocation iteration over buffer elements.
/// Implements ExactSizeIterator for optimized collect() and size hints.
pub struct RawInputIterator<'a> {
    buffer: &'a RawInputBuffer,
    index: usize,
}

impl<'a> Iterator for RawInputIterator<'a> {
    type Item = (u16, bool, bool);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.buffer.len {
            return None;
        }

        // SAFETY: index < buffer.len is checked above
        let result = unsafe { *self.buffer.data.get_unchecked(self.index) };
        self.index += 1;
        Some(result)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.buffer.len - self.index;
        (remaining, Some(remaining))
    }
}

impl<'a> ExactSizeIterator for RawInputIterator<'a> {
    #[inline]
    fn len(&self) -> usize {
        self.buffer.len - self.index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::keys;

    #[test]
    fn test_new_buffer_is_empty() {
        let buf = RawInputBuffer::new();
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_push_and_pop() {
        let mut buf = RawInputBuffer::new();

        buf.push(b'a' as u16, false, false);
        buf.push(b's' as u16, false, false);
        buf.push(b'A' as u16, true, true);

        assert_eq!(buf.len(), 3);
        assert_eq!(buf.pop(), Some((b'A' as u16, true, true)));
        assert_eq!(buf.pop(), Some((b's' as u16, false, false)));
        assert_eq!(buf.pop(), Some((b'a' as u16, false, false)));
        assert_eq!(buf.pop(), None);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_clear() {
        let mut buf = RawInputBuffer::new();
        buf.push(b'a' as u16, false, false);
        buf.push(b's' as u16, false, false);

        buf.clear();
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_capacity_overflow() {
        let mut buf = RawInputBuffer::new();

        // Fill beyond capacity
        for i in 0..100 {
            buf.push(i as u16, false, false);
        }

        // Should only keep last 64 elements
        assert_eq!(buf.len(), RAW_INPUT_CAPACITY);

        // Check that we keep the most recent elements
        // Last element should be 99
        let last = buf.pop();
        assert_eq!(last, Some((99, false, false)));

        // Second to last should be 98
        let second_last = buf.pop();
        assert_eq!(second_last, Some((98, false, false)));

        // After popping 2, we should have 62 elements left
        assert_eq!(buf.len(), RAW_INPUT_CAPACITY - 2);
    }

    #[test]
    fn test_as_slice() {
        let mut buf = RawInputBuffer::new();
        buf.push(b'v' as u16, false, false);
        buf.push(b'i' as u16, false, false);
        buf.push(b'e' as u16, false, false);

        let slice = buf.as_slice();
        assert_eq!(slice.len(), 3);
        assert_eq!(slice[0], (b'v' as u16, false, false));
        assert_eq!(slice[1], (b'i' as u16, false, false));
        assert_eq!(slice[2], (b'e' as u16, false, false));
    }

    #[test]
    fn test_iterator() {
        let mut buf = RawInputBuffer::new();
        buf.push(b't' as u16, false, false);
        buf.push(b'o' as u16, false, false);
        buf.push(b'n' as u16, false, false);

        let collected: Vec<_> = buf.iter().collect();
        assert_eq!(collected.len(), 3);
        assert_eq!(collected[0], (b't' as u16, false, false));
        assert_eq!(collected[1], (b'o' as u16, false, false));
        assert_eq!(collected[2], (b'n' as u16, false, false));
    }

    #[test]
    fn test_iterator_exact_size() {
        let mut buf = RawInputBuffer::new();
        buf.push(b'a' as u16, false, false);
        buf.push(b'b' as u16, false, false);

        let mut iter = buf.iter();
        assert_eq!(iter.len(), 2);
        iter.next();
        assert_eq!(iter.len(), 1);
        iter.next();
        assert_eq!(iter.len(), 0);
    }

    #[test]
    fn test_capacity_overflow_iteration() {
        let mut buf = RawInputBuffer::new();

        // Fill to capacity
        for i in 0..RAW_INPUT_CAPACITY {
            buf.push(i as u16, false, false);
        }

        // Push beyond capacity - should shift out oldest elements
        buf.push(100, false, false);
        buf.push(101, false, false);
        buf.push(102, false, false);

        // Should still have exactly CAPACITY elements
        assert_eq!(buf.len(), RAW_INPUT_CAPACITY);

        // First element should be shifted out, so first is now element 3
        let first = buf.iter().next();
        assert_eq!(first, Some((3, false, false))); // Elements 0,1,2 were shifted out

        // Last element should be 102
        let collected: Vec<_> = buf.iter().collect();
        assert_eq!(collected.last(), Some(&(102, false, false)));
    }

    #[test]
    fn test_push_performance_characteristics() {
        let mut buf = RawInputBuffer::new();

        // Test that push is fast when not full (should be O(1))
        for i in 0..RAW_INPUT_CAPACITY {
            buf.push(i as u16, false, false);
        }

        // Verify all elements are there
        assert_eq!(buf.len(), RAW_INPUT_CAPACITY);

        // Test that push still works when full (O(n) but acceptable)
        buf.push(999, false, false);
        assert_eq!(buf.len(), RAW_INPUT_CAPACITY);

        // Verify oldest was shifted out
        assert_eq!(buf.iter().next(), Some((1, false, false)));
        assert_eq!(buf.iter().last(), Some((999, false, false)));
    }

    #[test]
    fn test_iter_collect_optimization() {
        let mut buf = RawInputBuffer::new();

        // ExactSizeIterator should optimize collect()
        for i in 0..10 {
            buf.push(i as u16, i % 2 == 0, false);
        }

        let collected: Vec<_> = buf.iter().collect();
        assert_eq!(collected.len(), 10);

        // Verify contents
        for (i, &(key, caps, shift)) in collected.iter().enumerate() {
            assert_eq!(key, i as u16);
            assert_eq!(caps, i % 2 == 0);
            assert!(!shift);
        }
    }

    #[test]
    fn test_memory_layout_assumptions() {
        use std::mem;

        // Verify size assumptions for documentation
        let buf = RawInputBuffer::new();

        // Buffer should be stack-allocated and reasonably sized
        let size = mem::size_of_val(&buf);

        // Should be roughly 64 * size_of((u16, bool, bool)) + overhead
        // (u16, bool, bool) is typically 4 bytes due to padding
        assert!(size <= 512, "Buffer size {} exceeds 512 bytes", size);

        // Verify it's not heap-allocated (would be much larger)
        assert!(size >= 64, "Buffer size {} is suspiciously small", size);
    }

    #[test]
    fn test_shift_bit_preserved() {
        let mut buf = RawInputBuffer::new();
        // Shift+2 (the key code for '2') should remember shift=true.
        buf.push(keys::N2, false, true);
        assert_eq!(buf.pop(), Some((keys::N2, false, true)));

        // Normal 'a' has shift=false.
        buf.push(keys::A, false, false);
        let collected: Vec<_> = buf.iter().collect();
        assert_eq!(collected, vec![(keys::A, false, false)]);
    }
}
