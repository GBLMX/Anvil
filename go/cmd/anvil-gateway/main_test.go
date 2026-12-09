package main

import (
	"strings"
	"testing"
)

func TestParseTokenHashRejectsInvalidAndZero(t *testing.T) {
	for _, value := range []string{"", "zz", strings.Repeat("0", 64), strings.Repeat("0", 63)} {
		if _, err := parseTokenHash(value, "test-token"); err == nil {
			t.Fatalf("parseTokenHash(%q) succeeded", value)
		}
	}
}

func TestParseTokenHashAcceptsNonZeroHash(t *testing.T) {
	hash, err := parseTokenHash(strings.Repeat("01", 32), "test-token")
	if err != nil {
		t.Fatalf("parseTokenHash: %v", err)
	}
	if hash == ([32]byte{}) {
		t.Fatal("valid hash decoded as zero")
	}
}
