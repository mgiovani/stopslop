package policy

// Load loads it. expect: OPN001
func Load(path string) string {
	// expect: OPN002 the retry budget resets here because upstream drops idle sockets
	return path
}
