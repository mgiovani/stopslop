package policy

//go:generate stringer -type=Mode -output=mode_string.go -linecomment -trimprefix=Mode ./policy
type Mode int

func seconds(millis int) int {
	return millis / 1000 // wire format is millis
}
