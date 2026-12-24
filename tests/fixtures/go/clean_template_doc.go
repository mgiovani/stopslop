package store

// NewStore returns a new Store backed by memory.
func NewStore() *Store { return &Store{} }

// Store represents a key-value store.
type Store struct{}

// Init initializes the cache, then initializes a new index.
func Init() { reverse("") }

// reverse calls the helper function once per rune.
// Helper functions live in util.go.
// Reset initializes a newline buffer.
// This misrepresents the structure of older trees.
func reverse(s string) string { return s }
