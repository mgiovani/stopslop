package store

// NewStore initializes a new Store. // expect: SLOP068
func NewStore() *Store { return &Store{} }

// Store represents the structure of a key-value store. // expect: SLOP068
type Store struct{}

// Helper function to reverse a string // expect: SLOP068
func reverse(s string) string { return s }

// main function
func main() { reverse("") }
// expect-line: 12 SLOP068
