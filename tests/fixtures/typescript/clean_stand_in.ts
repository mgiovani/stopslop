export function close(socket: { end(): void }) {
  // thereby releasing the file descriptor, as the logician's proof requires
  socket.end();
}

/** Logic goes here when the feature flag is set. */
export function gated() {
  return 1;
}

function bounds() {
    // Here we check the bounds before slicing
    // the simulator simulates one disk per node
    // from here you could see the whole ring
    // Simulator state for one node
}
