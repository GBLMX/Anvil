package pkg

import (
	"crypto/ed25519"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"
)

// ErrUnknownSigningKey reports a signature whose key id is not in the
// published official key set.
var ErrUnknownSigningKey = errors.New("signing key is not in the official key set")

// OfficialKey is one key in the published official key set.
type OfficialKey struct {
	Name      string `json:"name"`
	KeyID     string `json:"key_id"`
	PublicKey string `json:"public_key"`
}

// OfficialKeySet is the published set of keys trusted for official packages.
type OfficialKeySet struct {
	Version int           `json:"version"`
	Keys    []OfficialKey `json:"keys"`
}

// LoadOfficialKeySet reads and validates an official.keys.json file.
func LoadOfficialKeySet(path string) (*OfficialKeySet, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("read official key set: %w", err)
	}
	var set OfficialKeySet
	if err := json.Unmarshal(data, &set); err != nil {
		return nil, fmt.Errorf("parse official key set: %w", err)
	}
	if set.Version != 1 {
		return nil, fmt.Errorf("unsupported official key set version %d", set.Version)
	}
	if len(set.Keys) == 0 {
		return nil, errors.New("official key set has no keys")
	}
	seenIDs := make(map[string]struct{}, len(set.Keys))
	seenKeys := make(map[string]struct{}, len(set.Keys))
	for index := range set.Keys {
		key := &set.Keys[index]
		raw, err := decodeHexKey(key.PublicKey)
		if err != nil {
			return nil, fmt.Errorf("official key %d: %w", index, err)
		}
		keyID := PublisherKeyID(ed25519.PublicKey(raw))
		if key.KeyID != keyID {
			return nil, fmt.Errorf("official key %q: key_id does not match public key", key.Name)
		}
		encoded := hex.EncodeToString(raw)
		if _, duplicate := seenIDs[keyID]; duplicate {
			return nil, fmt.Errorf("duplicate official key id %s", keyID)
		}
		if _, duplicate := seenKeys[encoded]; duplicate {
			return nil, fmt.Errorf("duplicate official public key %s", keyID)
		}
		seenIDs[keyID] = struct{}{}
		seenKeys[encoded] = struct{}{}
		key.PublicKey = encoded
		if strings.TrimSpace(key.Name) == "" {
			key.Name = keyID
		}
	}
	return &set, nil
}

// Key returns the key with the given id.
func (s *OfficialKeySet) Key(keyID string) (OfficialKey, error) {
	if s == nil {
		return OfficialKey{}, ErrUnknownSigningKey
	}
	for _, key := range s.Keys {
		if key.KeyID == keyID {
			return key, nil
		}
	}
	return OfficialKey{}, fmt.Errorf("%w: %s", ErrUnknownSigningKey, keyID)
}

// Ed25519 decodes the key's raw public key.
func (k OfficialKey) Ed25519() (ed25519.PublicKey, error) {
	raw, err := decodeHexKey(k.PublicKey)
	if err != nil {
		return nil, err
	}
	return ed25519.PublicKey(raw), nil
}

// ReadSigningKeyID reads the sha256 key id from a package sidecar.
func ReadSigningKeyID(path string) (string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", fmt.Errorf("read signing key id: %w", err)
	}
	value := strings.ToLower(strings.TrimSpace(string(data)))
	if !strings.HasPrefix(value, "sha256:") || len(value) != len("sha256:")+64 {
		return "", fmt.Errorf("invalid signing key id %q", value)
	}
	if _, err := hex.DecodeString(value[len("sha256:"):]); err != nil {
		return "", fmt.Errorf("invalid signing key id %q", value)
	}
	return value, nil
}

// InstallOfficialPackage verifies a package with the key named by its
// .sig.key sidecar and requires that key to be in the trust store.
func InstallOfficialPackage(
	store *Store,
	archivePath, signaturePath string,
	keySet *OfficialKeySet,
	trustPath, source string,
) (ManagedPlugin, error) {
	keyID, err := ReadSigningKeyID(signaturePath + ".key")
	if err != nil {
		return ManagedPlugin{}, err
	}
	key, err := keySet.Key(keyID)
	if err != nil {
		return ManagedPlugin{}, err
	}
	publicKey, err := key.Ed25519()
	if err != nil {
		return ManagedPlugin{}, err
	}
	return store.InstallPackage(archivePath, signaturePath, publicKey, "", trustPath, source)
}
