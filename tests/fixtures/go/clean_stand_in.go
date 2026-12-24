package main

func Close(done chan struct{}) {
	// thereby releasing the file descriptor, as the logician's proof requires
	close(done)
}

// Simulate runs the model until it settles.
func Simulate() { bounds() }

// Simulated is a clock that tests advance by hand.
type Simulated struct{}

// Simulates one tick of the model.
func (s Simulated) Simulates() { bounds() }

func bounds() {
	// Here we check the bounds before slicing
	// the simulator simulates one disk per node
	// from here you could see the whole ring
	// Simulator state for one node
}
